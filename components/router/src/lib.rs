use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use wasmcloud_component::http::{self, StatusCode};

use meshlite_config::{
    DEFAULT_CB_FAILURE_THRESHOLD, DEFAULT_CB_OPEN_MS, DEFAULT_RETRY_BACKOFF_MS, DEFAULT_RETRY_MAX,
    DEFAULT_TIMEOUT_MS, DEFAULT_WEIGHT_V1, DEFAULT_WEIGHT_V2,
};
use meshlite_observability::{
    json_response, kv_get_json, kv_increment, kv_set_json, now_millis, parse_json_request,
    post_json, request as send_request,
};
use meshlite_types::{
    BackendHealth, DecisionLog, ForwardRequest, ForwardResponse, RouterHealth, RoutingWeights,
    TelemetryEvent,
};

struct Router;

const TELEMETRY_URL: &str = "http://127.0.0.1:9090/event";
const BACKEND_V1_URL: &str = "http://127.0.0.1:7003";
const BACKEND_V2_URL: &str = "http://127.0.0.1:7004";
const KV_BUCKET: &str = "default";
const ROUTER_STATE_KEY: &str = "meshlite:router:state";
const ROUTER_COUNTER_KEY: &str = "meshlite:router:counter";
const BENCHMARK_HEADER: &str = "x-meshlite-benchmark";

#[derive(Clone, Serialize, Deserialize)]
struct RouterState {
    weights: RoutingWeights,
    retry_max: u32,
    retry_backoff_ms: u64,
    timeout_ms: u64,
    cb_failure_threshold: u32,
    cb_open_ms: u64,
    backend_v1_failures: u32,
    backend_v1_last_failure_ms: Option<u64>,
    backend_v2_failures: u32,
    backend_v2_last_failure_ms: Option<u64>,
    backend_v2_open_until_ms: Option<u64>,
    recent_decisions: Vec<DecisionLog>,
}

impl Default for RouterState {
    fn default() -> Self {
        Self {
            weights: RoutingWeights {
                weight_v1: DEFAULT_WEIGHT_V1,
                weight_v2: DEFAULT_WEIGHT_V2,
            },
            retry_max: DEFAULT_RETRY_MAX,
            retry_backoff_ms: DEFAULT_RETRY_BACKOFF_MS,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            cb_failure_threshold: DEFAULT_CB_FAILURE_THRESHOLD,
            cb_open_ms: DEFAULT_CB_OPEN_MS,
            backend_v1_failures: 0,
            backend_v1_last_failure_ms: None,
            backend_v2_failures: 0,
            backend_v2_last_failure_ms: None,
            backend_v2_open_until_ms: None,
            recent_decisions: Vec::new(),
        }
    }
}

http::export!(Router);

impl http::Server for Router {
    fn handle(
        mut request: http::IncomingRequest,
    ) -> http::Result<http::Response<impl http::OutgoingBody>> {
        match (request.method(), request.uri().path()) {
            (&http::Method::POST, "/dispatch") => {
                let payload: ForwardRequest = parse_json_request(&mut request)?;
                let started = now_millis();
                let state_snapshot = load_state().map_err(internal_error)?;
                let request_counter = kv_increment(KV_BUCKET, ROUTER_COUNTER_KEY, 1).unwrap_or(1);
                let primary = choose_backend(&state_snapshot, request_counter);
                let fallback = if primary == "backend-v2" {
                    "backend-v1".to_string()
                } else {
                    "backend-v2".to_string()
                };

                let mut retries = 0;
                let mut final_backend = primary.clone();
                let mut last_status = StatusCode::SERVICE_UNAVAILABLE.as_u16();
                let mut last_body = serde_json::json!({
                    "error": "no_backend_response",
                })
                .to_string()
                .into_bytes();
                let mut circuit_state = current_circuit_state(&state_snapshot);
                let backends = [primary.clone(), fallback.clone()];
                let benchmark_request = has_header(&payload.headers, BENCHMARK_HEADER, "true");

                'outer: for backend in backends {
                    let max_attempts = if backend == primary {
                        state_snapshot.retry_max + 1
                    } else {
                        1
                    };

                    for attempt in 0..max_attempts {
                        let mut headers = vec![("content-type", "application/json")];
                        if benchmark_request {
                            headers.push((BENCHMARK_HEADER, "true"));
                        }
                        let response = send_request(
                            &payload.method,
                            &format!("{}{path}", backend_url(&backend), path = payload.path),
                            &headers,
                            &payload.body,
                            state_snapshot.timeout_ms,
                        );

                        match response {
                            Ok(response) if response.status < 500 => {
                                record_success(&backend).map_err(internal_error)?;
                                last_status = response.status;
                                last_body = response.body;
                                final_backend = backend.clone();
                                break 'outer;
                            }
                            Ok(response) => {
                                record_failure(&backend).map_err(internal_error)?;
                                last_status = response.status;
                                last_body = response.body;
                            }
                            Err(err) => {
                                record_failure(&backend).map_err(internal_error)?;
                                last_body = serde_json::json!({
                                    "error": "backend_request_failed",
                                    "detail": err.to_string(),
                                })
                                .to_string()
                                .into_bytes();
                            }
                        }

                        if attempt + 1 < max_attempts {
                            retries += 1;
                            thread::sleep(Duration::from_millis(state_snapshot.retry_backoff_ms));
                        } else if backend == primary && fallback != primary {
                            retries += 1;
                        }
                    }

                    let latest = load_state().map_err(internal_error)?;
                    circuit_state = current_circuit_state(&latest);
                    final_backend = fallback.clone();
                }

                let latency_ms = now_millis().saturating_sub(started);
                let body_json: serde_json::Value = serde_json::from_slice(&last_body)
                    .unwrap_or_else(
                        |_| serde_json::json!({"raw_body": String::from_utf8_lossy(&last_body)}),
                    );

                let response = ForwardResponse {
                    status: last_status,
                    headers: vec![],
                    body: serde_json::to_vec(&serde_json::json!({
                        "request_id": payload.request_id,
                        "backend": final_backend,
                        "retries": retries,
                        "circuit_state": circuit_state,
                        "upstream": body_json,
                    }))
                    .unwrap_or_default(),
                    backend: Some(final_backend.clone()),
                    retries,
                    circuit_state: Some(circuit_state.clone()),
                };

                remember_decision(DecisionLog {
                    request_id: payload.request_id.clone(),
                    selected_backend: primary,
                    final_backend: final_backend.clone(),
                    retries,
                    outcome: if last_status < 500 {
                        "success"
                    } else {
                        "failure"
                    }
                    .into(),
                })
                .map_err(internal_error)?;

                if !benchmark_request {
                    let _ = post_json(
                        TELEMETRY_URL,
                        &TelemetryEvent {
                            component: "router".into(),
                            event_type: "route".into(),
                            route: payload.path,
                            method: Some(payload.method),
                            status: Some(last_status),
                            backend: Some(final_backend),
                            retry_count: Some(retries),
                            latency_ms: Some(latency_ms),
                            error_kind: if last_status >= 500 {
                                Some("upstream_error".into())
                            } else {
                                None
                            },
                            policy_decision: None,
                            circuit_state: Some(circuit_state),
                        },
                        1_000,
                    );
                }

                json_response(
                    StatusCode::from_u16(last_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                    &response,
                )
            }
            (&http::Method::GET, "/internal/health") => {
                let state = load_state().map_err(internal_error)?;
                json_response(StatusCode::OK, &health_snapshot(&state))
            }
            (&http::Method::POST, "/internal/weights") => {
                let payload: RoutingWeights = parse_json_request(&mut request)?;
                let mut state = load_state().map_err(internal_error)?;
                state.weights = payload.clone();
                save_state(&state).map_err(internal_error)?;
                json_response(StatusCode::OK, &payload)
            }
            (&http::Method::POST, "/internal/circuit-breaker/reset") => {
                let mut state = load_state().map_err(internal_error)?;
                state.backend_v1_failures = 0;
                state.backend_v1_last_failure_ms = None;
                state.backend_v2_failures = 0;
                state.backend_v2_last_failure_ms = None;
                state.backend_v2_open_until_ms = None;
                save_state(&state).map_err(internal_error)?;
                json_response(StatusCode::OK, &serde_json::json!({"status":"reset"}))
            }
            _ => json_response(
                StatusCode::NOT_FOUND,
                &serde_json::json!({"error":"not_found"}),
            ),
        }
    }
}

fn choose_backend(state: &RouterState, request_counter: u64) -> String {
    if is_v2_open(state) {
        return "backend-v1".into();
    }
    let total = (state.weights.weight_v1 + state.weights.weight_v2).max(1) as u64;
    let slot = request_counter.saturating_sub(1) % total;
    if slot < state.weights.weight_v2 as u64 {
        "backend-v2".into()
    } else {
        "backend-v1".into()
    }
}

fn backend_url(name: &str) -> &'static str {
    match name {
        "backend-v2" => BACKEND_V2_URL,
        _ => BACKEND_V1_URL,
    }
}

fn record_success(backend: &str) -> anyhow::Result<()> {
    let mut state = load_state()?;
    match backend {
        "backend-v2" => {
            state.backend_v2_failures = 0;
            state.backend_v2_last_failure_ms = None;
            state.backend_v2_open_until_ms = None;
        }
        _ => {
            state.backend_v1_failures = 0;
            state.backend_v1_last_failure_ms = None;
        }
    }
    save_state(&state)
}

fn record_failure(backend: &str) -> anyhow::Result<()> {
    let mut state = load_state()?;
    let now = now_millis();
    match backend {
        "backend-v2" => {
            state.backend_v2_failures += 1;
            state.backend_v2_last_failure_ms = Some(now);
            if state.backend_v2_failures >= state.cb_failure_threshold {
                state.backend_v2_open_until_ms = Some(now + state.cb_open_ms);
            }
        }
        _ => {
            state.backend_v1_failures += 1;
            state.backend_v1_last_failure_ms = Some(now);
        }
    }
    save_state(&state)
}

fn is_v2_open(state: &RouterState) -> bool {
    state
        .backend_v2_open_until_ms
        .map(|until| until > now_millis())
        .unwrap_or(false)
}

fn current_circuit_state(state: &RouterState) -> String {
    if is_v2_open(state) {
        "open".into()
    } else {
        "closed".into()
    }
}

fn health_snapshot(state: &RouterState) -> RouterHealth {
    RouterHealth {
        active_backend: if is_v2_open(state) || state.weights.weight_v1 >= state.weights.weight_v2 {
            "backend-v1".into()
        } else {
            "backend-v2".into()
        },
        circuit_state: current_circuit_state(state),
        weights: state.weights.clone(),
        retry_max: state.retry_max,
        timeout_ms: state.timeout_ms,
        health: vec![
            BackendHealth {
                backend: "backend-v1".into(),
                consecutive_failures: state.backend_v1_failures,
                last_failure_ms: state.backend_v1_last_failure_ms,
                healthy: state.backend_v1_failures == 0,
            },
            BackendHealth {
                backend: "backend-v2".into(),
                consecutive_failures: state.backend_v2_failures,
                last_failure_ms: state.backend_v2_last_failure_ms,
                healthy: !is_v2_open(state),
            },
        ],
        recent_decisions: state.recent_decisions.clone(),
    }
}

fn remember_decision(decision: DecisionLog) -> anyhow::Result<()> {
    let mut state = load_state()?;
    state.recent_decisions.push(decision);
    if state.recent_decisions.len() > 20 {
        let drain = state.recent_decisions.len() - 20;
        state.recent_decisions.drain(0..drain);
    }
    save_state(&state)
}

fn load_state() -> anyhow::Result<RouterState> {
    if let Some(state) = kv_get_json(KV_BUCKET, ROUTER_STATE_KEY)? {
        Ok(state)
    } else {
        let state = RouterState::default();
        save_state(&state)?;
        Ok(state)
    }
}

fn save_state(state: &RouterState) -> anyhow::Result<()> {
    kv_set_json(KV_BUCKET, ROUTER_STATE_KEY, state)
}

fn internal_error(err: anyhow::Error) -> wasmcloud_component::wasi::http::types::ErrorCode {
    wasmcloud_component::wasi::http::types::ErrorCode::InternalError(Some(err.to_string()))
}

fn has_header(headers: &[meshlite_types::HeaderEntry], name: &str, value: &str) -> bool {
    headers.iter().any(|header| {
        header.name.eq_ignore_ascii_case(name) && header.value.eq_ignore_ascii_case(value)
    })
}
