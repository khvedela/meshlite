use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Mutex;

use once_cell::sync::Lazy;
use wasmcloud_component::http::{self, HeaderName, HeaderValue, StatusCode};

use meshlite_observability::{json_response, parse_json_request, text_response};
use meshlite_types::TelemetryEvent;

struct Telemetry;

#[derive(Default)]
struct TelemetryState {
    requests_total: BTreeMap<String, u64>,
    errors_total: BTreeMap<String, u64>,
    retries_total: BTreeMap<String, u64>,
    policy_total: BTreeMap<String, u64>,
    circuit_total: BTreeMap<String, u64>,
    durations: BTreeMap<String, Vec<u64>>,
}

static STATE: Lazy<Mutex<TelemetryState>> = Lazy::new(|| Mutex::new(TelemetryState::default()));
const BUCKETS: [u64; 10] = [5, 10, 25, 50, 100, 250, 500, 1_000, 2_500, 5_000];

http::export!(Telemetry);

impl http::Server for Telemetry {
    fn handle(
        mut request: http::IncomingRequest,
    ) -> http::Result<http::Response<impl http::OutgoingBody>> {
        match (request.method(), request.uri().path()) {
            (&http::Method::POST, "/event") => {
                let event: TelemetryEvent = parse_json_request(&mut request)?;
                record_event(event);
                json_response(StatusCode::OK, &serde_json::json!({"status":"recorded"}))
            }
            (&http::Method::GET, "/metrics") => {
                let mut response = http::Response::new(render_metrics().into_bytes());
                *response.status_mut() = StatusCode::OK;
                response.headers_mut().insert(
                    HeaderName::from_static("content-type"),
                    HeaderValue::from_static("text/plain; version=0.0.4"),
                );
                Ok(response)
            }
            (&http::Method::GET, "/health") => text_response(StatusCode::OK, "ok"),
            _ => text_response(StatusCode::NOT_FOUND, "not found"),
        }
    }
}

fn record_event(event: TelemetryEvent) {
    let mut state = STATE.lock().expect("telemetry state poisoned");
    let request_key = format!(
        "component=\"{}\",route=\"{}\",backend=\"{}\",status=\"{}\"",
        event.component,
        event.route,
        event.backend.clone().unwrap_or_else(|| "none".into()),
        event.status.unwrap_or_default(),
    );
    *state.requests_total.entry(request_key).or_default() += 1;

    if let Some(kind) = event.error_kind {
        let key = format!(
            "component=\"{}\",route=\"{}\",backend=\"{}\",kind=\"{}\"",
            event.component,
            event.route,
            event.backend.clone().unwrap_or_else(|| "none".into()),
            kind,
        );
        *state.errors_total.entry(key).or_default() += 1;
    }

    if let Some(retries) = event.retry_count {
        let key = format!(
            "component=\"{}\",route=\"{}\"",
            event.component, event.route
        );
        *state.retries_total.entry(key).or_default() += retries as u64;
    }

    if let Some(decision) = event.policy_decision {
        let key = format!(
            "component=\"{}\",route=\"{}\",decision=\"{}\"",
            event.component, event.route, decision
        );
        *state.policy_total.entry(key).or_default() += 1;
    }

    if let Some(circuit_state) = event.circuit_state {
        let key = format!(
            "component=\"{}\",route=\"{}\",state=\"{}\"",
            event.component, event.route, circuit_state
        );
        *state.circuit_total.entry(key).or_default() += 1;
    }

    if let Some(latency_ms) = event.latency_ms {
        let key = format!(
            "component=\"{}\",route=\"{}\",backend=\"{}\"",
            event.component,
            event.route,
            event.backend.unwrap_or_else(|| "none".into()),
        );
        state.durations.entry(key).or_default().push(latency_ms);
    }
}

fn render_metrics() -> String {
    let state = STATE.lock().expect("telemetry state poisoned");
    let mut output = String::new();
    writeln!(output, "# HELP meshlite_requests_total Total request count").ok();
    writeln!(output, "# TYPE meshlite_requests_total counter").ok();
    for (labels, value) in &state.requests_total {
        writeln!(output, "meshlite_requests_total{{{labels}}} {value}").ok();
    }

    writeln!(output, "# HELP meshlite_errors_total Total errors").ok();
    writeln!(output, "# TYPE meshlite_errors_total counter").ok();
    for (labels, value) in &state.errors_total {
        writeln!(output, "meshlite_errors_total{{{labels}}} {value}").ok();
    }

    writeln!(output, "# HELP meshlite_retries_total Total retries").ok();
    writeln!(output, "# TYPE meshlite_retries_total counter").ok();
    for (labels, value) in &state.retries_total {
        writeln!(output, "meshlite_retries_total{{{labels}}} {value}").ok();
    }

    writeln!(output, "# HELP meshlite_policy_total Policy decisions").ok();
    writeln!(output, "# TYPE meshlite_policy_total counter").ok();
    for (labels, value) in &state.policy_total {
        writeln!(output, "meshlite_policy_total{{{labels}}} {value}").ok();
    }

    writeln!(
        output,
        "# HELP meshlite_circuit_state_total Circuit breaker transitions"
    )
    .ok();
    writeln!(output, "# TYPE meshlite_circuit_state_total counter").ok();
    for (labels, value) in &state.circuit_total {
        writeln!(output, "meshlite_circuit_state_total{{{labels}}} {value}").ok();
    }

    writeln!(
        output,
        "# HELP meshlite_request_duration_ms Request latency histogram"
    )
    .ok();
    writeln!(output, "# TYPE meshlite_request_duration_ms histogram").ok();
    for (labels, values) in &state.durations {
        let count = values.len() as u64;
        let sum: u64 = values.iter().sum();
        for bucket in BUCKETS {
            let bucket_count = values.iter().filter(|value| **value <= bucket).count();
            writeln!(
                output,
                "meshlite_request_duration_ms_bucket{{{labels},le=\"{bucket}\"}} {bucket_count}"
            )
            .ok();
        }
        writeln!(
            output,
            "meshlite_request_duration_ms_bucket{{{labels},le=\"+Inf\"}} {count}"
        )
        .ok();
        writeln!(output, "meshlite_request_duration_ms_sum{{{labels}}} {sum}").ok();
        writeln!(
            output,
            "meshlite_request_duration_ms_count{{{labels}}} {count}"
        )
        .ok();
    }
    output
}
