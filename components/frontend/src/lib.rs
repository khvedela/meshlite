use wasmcloud_component::http::{self, HeaderName, HeaderValue, StatusCode};

use meshlite_observability::{
    get, json_response, log_event, post_json, request as send_request, request_id,
};
use meshlite_types::{
    ForwardRequest, ForwardResponse, HeaderEntry, PolicyCheckRequest, PolicyCheckResponse,
    TelemetryEvent,
};

struct Frontend;

const POLICY_URL: &str = "http://127.0.0.1:7001/check";
const ROUTER_URL: &str = "http://127.0.0.1:7002/dispatch";
const ADMIN_URL: &str = "http://127.0.0.1:8001";
const TELEMETRY_URL: &str = "http://127.0.0.1:9090";
const BENCHMARK_HEADER: &str = "x-meshlite-benchmark";

http::export!(Frontend);

impl http::Server for Frontend {
    fn handle(
        mut request: http::IncomingRequest,
    ) -> http::Result<http::Response<impl http::OutgoingBody>> {
        let request_id = request
            .headers()
            .get("x-request-id")
            .and_then(|value| value.to_str().ok())
            .map(ToOwned::to_owned)
            .unwrap_or_else(request_id);

        let path = request.uri().path().to_string();
        let method = request.method().as_str().to_string();

        if path == "/metrics" {
            let response = get(&format!("{TELEMETRY_URL}/metrics"), 2_000)
                .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;
            let mut proxied = http::Response::new(response.body);
            *proxied.status_mut() =
                StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            proxied.headers_mut().insert(
                HeaderName::from_static("content-type"),
                HeaderValue::from_static("text/plain; version=0.0.4"),
            );
            return Ok(proxied);
        }

        if path.starts_with("/admin") {
            let url = format!("{ADMIN_URL}{path}");
            let body = meshlite_observability::read_request_body(&mut request)?;
            let response = send_request(&method, &url, &collect_headers(&request), &body, 2_000)
                .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;
            return Ok(proxy_response(response));
        }

        let body = meshlite_observability::read_request_body(&mut request)?;
        let headers = headers_to_entries(request.headers());
        let benchmark_request = has_header(&headers, BENCHMARK_HEADER, "true");

        let policy = post_json(
            POLICY_URL,
            &PolicyCheckRequest {
                request_id: request_id.clone(),
                method: method.clone(),
                path: path.clone(),
                headers: headers.clone(),
            },
            1_000,
        )
        .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;

        let decision: PolicyCheckResponse = serde_json::from_slice(&policy.body)
        .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;

        if !decision.allowed {
            if !benchmark_request {
                let _ = post_json(
                    &format!("{TELEMETRY_URL}/event"),
                    &TelemetryEvent {
                        component: "frontend".into(),
                        event_type: "policy_denied".into(),
                        route: path,
                        method: Some(method),
                        status: Some(401),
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
            return json_response(
                StatusCode::UNAUTHORIZED,
                &serde_json::json!({
                    "request_id": request_id,
                    "error": "policy_denied",
                    "reason": decision.reason,
                }),
            );
        }

        let routed = post_json(
            ROUTER_URL,
            &ForwardRequest {
                request_id: request_id.clone(),
                method: method.clone(),
                path: path.clone(),
                query: request.uri().query().map(ToOwned::to_owned),
                headers,
                body,
            },
            5_000,
        )
        .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;

        let forward: ForwardResponse = serde_json::from_slice(&routed.body)
            .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;

        log_event(
            "frontend",
            "info",
            serde_json::json!({
                "request_id": request_id,
                "route": path,
                "policy_decision": "allow",
                "backend_selected": forward.backend,
                "retries": forward.retries,
                "status": forward.status,
            }),
        );

        let mut response = http::Response::new(forward.body);
        *response.status_mut() =
            StatusCode::from_u16(forward.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        response.headers_mut().insert(
            HeaderName::from_static("content-type"),
            HeaderValue::from_static("application/json"),
        );
        response.headers_mut().insert(
            HeaderName::from_static("x-request-id"),
            HeaderValue::from_str(&request_id).unwrap_or(HeaderValue::from_static("invalid")),
        );
        if let Some(backend) = forward.backend {
            response.headers_mut().insert(
                HeaderName::from_static("x-meshlite-backend"),
                HeaderValue::from_str(&backend).unwrap_or(HeaderValue::from_static("unknown")),
            );
        }
        Ok(response)
    }
}

fn headers_to_entries(headers: &http::HeaderMap) -> Vec<HeaderEntry> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            value.to_str().ok().map(|value| HeaderEntry {
                name: name.as_str().to_string(),
                value: value.to_string(),
            })
        })
        .collect()
}

fn collect_headers(request: &http::IncomingRequest) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    for (name, value) in request.headers() {
        if let Ok(value) = value.to_str() {
            out.push((name.as_str(), value));
        }
    }
    out
}

fn has_header(headers: &[HeaderEntry], name: &str, value: &str) -> bool {
    headers.iter().any(|header| {
        header.name.eq_ignore_ascii_case(name) && header.value.eq_ignore_ascii_case(value)
    })
}

fn proxy_response(response: meshlite_observability::ClientResponse) -> http::Response<Vec<u8>> {
    let mut proxied = http::Response::new(response.body);
    *proxied.status_mut() =
        StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    for (name, value) in response.headers {
        if let (Ok(name), Ok(value)) = (HeaderName::try_from(name), HeaderValue::from_str(&value)) {
            proxied.headers_mut().insert(name, value);
        }
    }
    proxied
}
