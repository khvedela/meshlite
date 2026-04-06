# MeshLite

MeshLite is a lightweight mesh-style prototype built with wasmCloud. It explores whether selected service-mesh responsibilities such as request routing, retries, circuit breaking, explicit policy checks, and Prometheus-visible telemetry can be implemented through wasmCloud-native composition instead of a sidecar-proxy architecture.

This is not an Istio replacement and does not claim production readiness. The repo is intentionally scoped as a serious research prototype for wasm-native distributed services.

## Why This Exists

Traditional service meshes centralize traffic management in a proxy layer. MeshLite asks a different question: if the service graph itself is composed from WebAssembly components running on wasmCloud, how much mesh-style behavior can be expressed directly in that application substrate?

The prototype focuses on:

- weighted request routing between `backend-v1` and `backend-v2`
- retries, timeout budgets, and circuit-breaker failover in the router
- explicit API-key policy checks
- structured logs plus Prometheus metrics and Grafana dashboards
- a demo-oriented admin API for weight changes, failure injection, and recovery

## Architecture

```mermaid
flowchart LR
    Client --> Frontend
    Client --> Admin
    Frontend --> Policy
    Frontend --> Router
    Router --> BackendV1
    Router --> BackendV2
    Frontend --> Telemetry
    Policy --> Telemetry
    Router --> Telemetry
    BackendV1 --> Telemetry
    BackendV2 --> Telemetry
    Admin --> Router
    Admin --> BackendV2
    Admin --> Policy
    Telemetry --> Prometheus
    Prometheus --> Grafana
```

See [architecture/meshlite.mmd](/Users/david/Desktop/wasmcloudMesh/architecture/meshlite.mmd) and [docs/architecture.md](/Users/david/Desktop/wasmcloudMesh/docs/architecture.md).

## Repository Layout

- `components/`: frontend, policy, router, versioned backends, admin, telemetry
- `crates/`: shared types, config defaults, observability helpers, test support
- `deploy/wadm/`: wadm application manifest
- `prometheus/` and `grafana/`: observability stack and dashboard provisioning
- `benchmarks/k6/`: direct and routed load tests
- `scripts/`: build, deploy, smoke, admin, and test helpers

## Local Setup

Prerequisites:

- Rust with `wasm32-wasip2`
- `wash 0.42.0`
- Docker Desktop or another working Docker daemon

Exact commands:

```bash
cp .env.example .env
make build
make up
make smoke
```

Useful endpoints after startup:

- policy listener: `http://127.0.0.1:7001`
- router listener: `http://127.0.0.1:7002`
- backend-v1 direct listener: `http://127.0.0.1:7003`
- backend-v2 direct listener: `http://127.0.0.1:7004`
- public ingress: `http://127.0.0.1:8000`
- admin API: `http://127.0.0.1:8001/admin/health`
- telemetry metrics: `http://127.0.0.1:9090/metrics`
- Prometheus: `http://127.0.0.1:9091`
- Grafana: `http://127.0.0.1:3000`
- Redis state store: `127.0.0.1:6379`

## Demo Scenario

```bash
./scripts/set-weights.sh 90 10
make test-routing
./scripts/toggle-backend-v2-failure.sh always_fail
make test-resilience
./scripts/toggle-backend-v2-failure.sh off
./scripts/reset-circuit.sh
make test-recovery
```

The expected behavior is:

- responses initially approximate the configured split
- backend-v2 failures trigger retries and then circuit-open failover
- router health reports switch traffic pressure to `backend-v1`
- telemetry counters and logs capture retry activity, errors, and circuit transitions
- resetting the breaker restores v2 participation under configured weights

## Benchmarking

```bash
make benchmark-baseline
make benchmark-mesh
./scripts/run-k6.sh benchmarks/k6/failure-recovery.js
```

`make benchmark-baseline` hits backend-v1 directly at `http://127.0.0.1:7003/api/direct`, so those internal listener ports must be published from the `wasmcloud` container.

The routed benchmarks set a per-request timeout and disable connection reuse so a saturated public listener fails fast instead of leaving long-lived stuck requests behind on `:8000`.

The benchmark launcher also waits for the target listener to become reachable before starting k6, which avoids early `connection refused` samples during host/provider startup.

Benchmark traffic also sends `x-meshlite-benchmark: true`. Components treat that as an explicit opt-in to skip synchronous telemetry POST fan-out on the hot path, so the routed benchmark isolates routing, policy, retries, and circuit-breaking overhead without the telemetry collector becoming the bottleneck. Normal demo traffic still records telemetry events.

See [docs/benchmarking.md](/Users/david/Desktop/wasmcloudMesh/docs/benchmarking.md) and [benchmarks/results/example-summary.md](/Users/david/Desktop/wasmcloudMesh/benchmarks/results/example-summary.md).

## Measured Results

Fresh verification run on `2026-04-06`:

- functional checks: `./scripts/test-policy.sh`, `./scripts/test-routing.sh`, `./scripts/test-resilience.sh`, and `./scripts/test-recovery.sh` all completed successfully
- observed weighted routing: `90/10` produced `v1=180` and `v2=20`; `50/50` produced `v1=100` and `v2=100`
- resilience check: failure injection opened the `backend-v2` circuit after three consecutive failures and failover converged to `backend-v1`; recovery restored a closed circuit and healthy `backend-v2`

Benchmark snapshot from the same clean run:

| Scenario | Requests | Throughput | Avg Latency | P95 Latency | Failure Rate |
| --- | ---: | ---: | ---: | ---: | ---: |
| direct baseline (`backend-v1`) | 14,685 | 733.86 req/s | 13.51 ms | 20.39 ms | 0.00% |
| routed mesh path | 3,860 | 128.10 req/s | 155.60 ms | 187.91 ms | 0.00% |

Interpretation:

- the routed path is materially slower than direct backend access because each request traverses explicit frontend, policy, and router hops
- after benchmark-mode telemetry isolation, the routed path remains stable at `20` VUs with no observed request failures in the verification run
- the numbers support the project claim that mesh-style coordination is feasible in wasmCloud-native composition, while also making the cost of extra coordination explicit

For the full write-up, see the IEEE-style paper at [meshlite_ieee.pdf](/Users/david/Desktop/wasmcloudMesh/docs/paper/meshlite_ieee.pdf) and the generated run summary at [latest-verification.md](/Users/david/Desktop/wasmcloudMesh/benchmarks/results/generated/latest-verification.md).

## Implemented Responsibilities

- Request routing through a dedicated router component
- Weighted split between `backend-v1` and `backend-v2`
- Retries with configurable retry count and backoff defaults
- Timeout budgets on internal calls
- Circuit-breaker style backend-v2 isolation and explicit reset
- Health inspection and recent decision logs
- Explicit policy decisions and policy metrics
- Structured component logs
- Prometheus-compatible metrics and Grafana dashboard provisioning

## Limitations

MeshLite persists demo control state through the Redis-backed wasmCloud keyvalue provider, but it does not implement a full distributed control plane, service identity, mTLS, or general-purpose mesh capabilities. See [docs/limitations.md](/Users/david/Desktop/wasmcloudMesh/docs/limitations.md) for the full list.

## License

This repository is licensed under [Apache-2.0](/Users/david/Desktop/wasmcloudMesh/LICENSE).

## Current Verification Status

The codebase has been validated with:

- `cargo check`
- `wash build` for all seven components
- `wash app validate deploy/wadm/meshlite.yaml`
- `./scripts/bootstrap.sh`
- `./scripts/test-policy.sh`
- `./scripts/test-routing.sh`
- `./scripts/test-resilience.sh`
- `./scripts/test-recovery.sh`
