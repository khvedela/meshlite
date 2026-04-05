use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderEntry {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForwardRequest {
    pub request_id: String,
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    pub headers: Vec<HeaderEntry>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForwardResponse {
    pub status: u16,
    pub headers: Vec<HeaderEntry>,
    pub body: Vec<u8>,
    pub backend: Option<String>,
    pub retries: u32,
    pub circuit_state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyCheckRequest {
    pub request_id: String,
    pub method: String,
    pub path: String,
    pub headers: Vec<HeaderEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyCheckResponse {
    pub allowed: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingWeights {
    pub weight_v1: u32,
    pub weight_v2: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailureModeRequest {
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyConfigRequest {
    pub api_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackendHealth {
    pub backend: String,
    pub consecutive_failures: u32,
    pub last_failure_ms: Option<u64>,
    pub healthy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouterHealth {
    pub active_backend: String,
    pub circuit_state: String,
    pub weights: RoutingWeights,
    pub retry_max: u32,
    pub timeout_ms: u64,
    pub health: Vec<BackendHealth>,
    pub recent_decisions: Vec<DecisionLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionLog {
    pub request_id: String,
    pub selected_backend: String,
    pub final_backend: String,
    pub retries: u32,
    pub outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryEvent {
    pub component: String,
    pub event_type: String,
    pub route: String,
    pub method: Option<String>,
    pub status: Option<u16>,
    pub backend: Option<String>,
    pub retry_count: Option<u32>,
    pub latency_ms: Option<u64>,
    pub error_kind: Option<String>,
    pub policy_decision: Option<String>,
    pub circuit_state: Option<String>,
}
