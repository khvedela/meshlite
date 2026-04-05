use wasmcloud_component::http::{self, HeaderName, HeaderValue, StatusCode};

use meshlite_observability::{get, json_response, parse_json_request, post_empty, post_json};
use meshlite_types::{FailureModeRequest, PolicyConfigRequest, RoutingWeights};

struct Admin;

const ROUTER_URL: &str = "http://127.0.0.1:7002/internal";
const BACKEND_V2_URL: &str = "http://127.0.0.1:7004/internal/failure-mode";
const POLICY_URL: &str = "http://127.0.0.1:7001/internal/policy";

http::export!(Admin);

impl http::Server for Admin {
    fn handle(
        mut request: http::IncomingRequest,
    ) -> http::Result<http::Response<impl http::OutgoingBody>> {
        match (request.method(), request.uri().path()) {
            (&http::Method::GET, "/admin/health") => {
                let health = get(&format!("{ROUTER_URL}/health"), 2_000)
                    .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;
                Ok(proxy_response(health))
            }
            (&http::Method::POST, "/admin/weights") => {
                let payload: RoutingWeights = parse_json_request(&mut request)?;
                let health = post_json(&format!("{ROUTER_URL}/weights"), &payload, 2_000)
                    .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;
                Ok(proxy_response(health))
            }
            (&http::Method::POST, "/admin/failure-mode") => {
                let payload: FailureModeRequest = parse_json_request(&mut request)?;
                let status = post_json(BACKEND_V2_URL, &payload, 2_000)
                    .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;
                Ok(proxy_response(status))
            }
            (&http::Method::POST, "/admin/circuit-breaker/reset") => {
                let status = post_empty(&format!("{ROUTER_URL}/circuit-breaker/reset"), 2_000)
                    .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;
                Ok(proxy_response(status))
            }
            (&http::Method::POST, "/admin/policy") => {
                let payload: PolicyConfigRequest = parse_json_request(&mut request)?;
                let status = post_json(POLICY_URL, &payload, 2_000)
                    .map_err(|err| http::ErrorCode::InternalError(Some(err.to_string())))?;
                Ok(proxy_response(status))
            }
            _ => json_response(
                StatusCode::NOT_FOUND,
                &serde_json::json!({"error":"not_found"}),
            ),
        }
    }
}

fn proxy_response(response: meshlite_observability::ClientResponse) -> http::Response<Vec<u8>> {
    let mut proxied = http::Response::new(response.body);
    *proxied.status_mut() =
        StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    proxied.headers_mut().insert(
        HeaderName::from_static("content-type"),
        HeaderValue::from_static("application/json"),
    );
    proxied
}
