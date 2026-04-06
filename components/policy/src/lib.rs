use serde::{Deserialize, Serialize};
use wasmcloud_component::http::{self, StatusCode};

use meshlite_config::{DEFAULT_API_KEY, DEFAULT_PROTECTED_PREFIXES};
use meshlite_observability::{
    json_response, kv_get_json, kv_set_json, log_event, parse_json_request, post_json,
    text_response,
};
use meshlite_types::{
    PolicyCheckRequest, PolicyCheckResponse, PolicyConfigRequest, TelemetryEvent,
};

struct Policy;

const TELEMETRY_URL: &str = "http://127.0.0.1:9090/event";
const KV_BUCKET: &str = "default";
const POLICY_STATE_KEY: &str = "meshlite:policy:state";
const BENCHMARK_HEADER: &str = "x-meshlite-benchmark";

#[derive(Clone, Serialize, Deserialize)]
struct PolicyState {
    api_key: String,
    protected_prefixes: Vec<String>,
}

http::export!(Policy);

impl http::Server for Policy {
    fn handle(
        mut request: http::IncomingRequest,
    ) -> http::Result<http::Response<impl http::OutgoingBody>> {
        match (request.method(), request.uri().path()) {
            (&http::Method::POST, "/check") => {
                let payload: PolicyCheckRequest = parse_json_request(&mut request)?;
                let state = load_state().map_err(internal_error)?;
                let is_protected = state
                    .protected_prefixes
                    .iter()
                    .any(|prefix| payload.path.starts_with(prefix));

                let decision = if !is_protected {
                    PolicyCheckResponse {
                        allowed: true,
                        reason: "route_unprotected".into(),
                    }
                } else {
                    let supplied = payload
                        .headers
                        .iter()
                        .find(|header| header.name.eq_ignore_ascii_case("x-api-key"))
                        .map(|header| header.value.clone());
                    match supplied {
                        Some(value) if value == state.api_key => PolicyCheckResponse {
                            allowed: true,
                            reason: "api_key_valid".into(),
                        },
                        _ => PolicyCheckResponse {
                            allowed: false,
                            reason: "missing_or_invalid_api_key".into(),
                        },
                    }
                };

                if !has_header(&payload.headers, BENCHMARK_HEADER, "true") {
                    let _ = post_json(
                        TELEMETRY_URL,
                        &TelemetryEvent {
                            component: "policy".into(),
                            event_type: "policy_check".into(),
                            route: payload.path.clone(),
                            method: Some(payload.method.clone()),
                            status: Some(if decision.allowed { 200 } else { 401 }),
                            backend: None,
                            retry_count: None,
                            latency_ms: None,
                            error_kind: None,
                            policy_decision: Some(decision.reason.clone()),
                            circuit_state: None,
                        },
                        1_000,
                    );
                }

                log_event(
                    "policy",
                    "info",
                    serde_json::json!({
                        "request_id": payload.request_id,
                        "route": payload.path,
                        "policy_decision": decision.reason,
                        "allowed": decision.allowed,
                    }),
                );

                json_response(StatusCode::OK, &decision)
            }
            (&http::Method::POST, "/internal/policy") => {
                let payload: PolicyConfigRequest = parse_json_request(&mut request)?;
                let mut state = load_state().map_err(internal_error)?;
                state.api_key = payload.api_key;
                save_state(&state).map_err(internal_error)?;
                json_response(StatusCode::OK, &serde_json::json!({"status":"updated"}))
            }
            (&http::Method::GET, "/health") => text_response(StatusCode::OK, "ok"),
            _ => text_response(StatusCode::NOT_FOUND, "not found"),
        }
    }
}

fn load_state() -> anyhow::Result<PolicyState> {
    if let Some(state) = kv_get_json(KV_BUCKET, POLICY_STATE_KEY)? {
        Ok(state)
    } else {
        let state = PolicyState {
            api_key: DEFAULT_API_KEY.to_string(),
            protected_prefixes: DEFAULT_PROTECTED_PREFIXES
                .split(',')
                .map(str::to_string)
                .collect(),
        };
        save_state(&state)?;
        Ok(state)
    }
}

fn save_state(state: &PolicyState) -> anyhow::Result<()> {
    kv_set_json(KV_BUCKET, POLICY_STATE_KEY, state)
}

fn internal_error(err: anyhow::Error) -> wasmcloud_component::wasi::http::types::ErrorCode {
    wasmcloud_component::wasi::http::types::ErrorCode::InternalError(Some(err.to_string()))
}

fn has_header(headers: &[meshlite_types::HeaderEntry], name: &str, value: &str) -> bool {
    headers.iter().any(|header| {
        header.name.eq_ignore_ascii_case(name) && header.value.eq_ignore_ascii_case(value)
    })
}
