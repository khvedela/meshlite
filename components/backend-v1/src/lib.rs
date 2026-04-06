use wasmcloud_component::http::{self, StatusCode};

use meshlite_observability::{json_response, post_json, text_response};
use meshlite_types::TelemetryEvent;

struct BackendV1;

const TELEMETRY_URL: &str = "http://127.0.0.1:9090/event";
const BENCHMARK_HEADER: &str = "x-meshlite-benchmark";

http::export!(BackendV1);

impl http::Server for BackendV1 {
    fn handle(
        request: http::IncomingRequest,
    ) -> http::Result<http::Response<impl http::OutgoingBody>> {
        let path = request.uri().path().to_string();

        if path == "/health" {
            return text_response(StatusCode::OK, "ok");
        }

        if !has_header(&request, BENCHMARK_HEADER, "true") {
            let _ = post_json(
                TELEMETRY_URL,
                &TelemetryEvent {
                    component: "backend-v1".into(),
                    event_type: "backend_request".into(),
                    route: path.clone(),
                    method: Some(request.method().as_str().to_string()),
                    status: Some(200),
                    backend: Some("backend-v1".into()),
                    retry_count: None,
                    latency_ms: None,
                    error_kind: None,
                    policy_decision: None,
                    circuit_state: None,
                },
                1_000,
            );
        }

        json_response(
            StatusCode::OK,
            &serde_json::json!({
                "backend": "backend-v1",
                "version": "v1",
                "path": path,
                "message": "stable backend response",
            }),
        )
    }
}

fn has_header(request: &http::IncomingRequest, name: &str, value: &str) -> bool {
    request
        .headers()
        .get(name)
        .and_then(|header| header.to_str().ok())
        .map(|header| header.eq_ignore_ascii_case(value))
        .unwrap_or(false)
}
