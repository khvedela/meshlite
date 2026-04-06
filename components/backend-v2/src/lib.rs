use serde::{Deserialize, Serialize};
use wasmcloud_component::http::{self, StatusCode};

use meshlite_observability::{
    json_response, kv_get_json, kv_increment, kv_set_json, parse_json_request, post_json,
};
use meshlite_types::{FailureModeRequest, TelemetryEvent};

struct BackendV2;

const TELEMETRY_URL: &str = "http://127.0.0.1:9090/event";
const KV_BUCKET: &str = "default";
const FAILURE_MODE_KEY: &str = "meshlite:backend-v2:failure-mode";
const REQUEST_COUNT_KEY: &str = "meshlite:backend-v2:request-count";
const BENCHMARK_HEADER: &str = "x-meshlite-benchmark";

#[derive(Clone, Serialize, Deserialize)]
struct BackendV2State {
    mode: String,
}

http::export!(BackendV2);

impl http::Server for BackendV2 {
    fn handle(
        mut request: http::IncomingRequest,
    ) -> http::Result<http::Response<impl http::OutgoingBody>> {
        let path = request.uri().path().to_string();

        match (request.method(), path.as_str()) {
            (&http::Method::POST, "/internal/failure-mode") => {
                let payload: FailureModeRequest = parse_json_request(&mut request)?;
                save_state(&BackendV2State {
                    mode: payload.mode.clone(),
                })
                .map_err(internal_error)?;
                json_response(
                    StatusCode::OK,
                    &serde_json::json!({"status":"updated","mode":payload.mode}),
                )
            }
            (&http::Method::GET, "/health") => {
                let mode = load_state().map_err(internal_error)?.mode;
                json_response(
                    StatusCode::OK,
                    &serde_json::json!({"status":"ok","mode":mode}),
                )
            }
            _ => {
                let mode = load_state().map_err(internal_error)?.mode;
                let count = kv_increment(KV_BUCKET, REQUEST_COUNT_KEY, 1).unwrap_or(1);
                let should_fail = match mode.as_str() {
                    "always_fail" => true,
                    "flaky" => count % 2 == 1,
                    _ => false,
                };

                let status = if should_fail { 503 } else { 200 };
                if !has_header(&request, BENCHMARK_HEADER, "true") {
                    let _ = post_json(
                        TELEMETRY_URL,
                        &TelemetryEvent {
                            component: "backend-v2".into(),
                            event_type: "backend_request".into(),
                            route: path.clone(),
                            method: Some(request.method().as_str().to_string()),
                            status: Some(status),
                            backend: Some("backend-v2".into()),
                            retry_count: None,
                            latency_ms: None,
                            error_kind: if should_fail {
                                Some("simulated_failure".into())
                            } else {
                                None
                            },
                            policy_decision: None,
                            circuit_state: None,
                        },
                        1_000,
                    );
                }

                if should_fail {
                    return json_response(
                        StatusCode::SERVICE_UNAVAILABLE,
                        &serde_json::json!({
                            "backend": "backend-v2",
                            "version": "v2",
                            "path": path,
                            "error": "simulated_failure",
                            "mode": mode,
                        }),
                    );
                }

                json_response(
                    StatusCode::OK,
                    &serde_json::json!({
                        "backend": "backend-v2",
                        "version": "v2",
                        "path": path,
                        "message": "canary backend response",
                        "mode": mode,
                    }),
                )
            }
        }
    }
}

fn load_state() -> anyhow::Result<BackendV2State> {
    if let Some(state) = kv_get_json(KV_BUCKET, FAILURE_MODE_KEY)? {
        Ok(state)
    } else {
        let state = BackendV2State { mode: "off".into() };
        save_state(&state)?;
        Ok(state)
    }
}

fn save_state(state: &BackendV2State) -> anyhow::Result<()> {
    kv_set_json(KV_BUCKET, FAILURE_MODE_KEY, state)
}

fn internal_error(err: anyhow::Error) -> wasmcloud_component::wasi::http::types::ErrorCode {
    wasmcloud_component::wasi::http::types::ErrorCode::InternalError(Some(err.to_string()))
}

fn has_header(request: &http::IncomingRequest, name: &str, value: &str) -> bool {
    request
        .headers()
        .get(name)
        .and_then(|header| header.to_str().ok())
        .map(|header| header.eq_ignore_ascii_case(value))
        .unwrap_or(false)
}
