# Benchmarking

The `benchmarks/k6` directory contains three scenarios:

- `baseline.js` measures direct access to `backend-v1`
- `routed.js` measures the routed mesh-style path through frontend, policy, router, and telemetry
- `failure-recovery.js` exercises failure injection, circuit opening, and recovery

The primary metrics to compare are average latency, p95 latency, request failure rate, and observed backend split. Traffic split accuracy is validated by the routed responses themselves and by the Prometheus counters exported from the telemetry component.

The routed and failure-recovery benchmarks send `x-meshlite-benchmark: true` on each request. That header explicitly tells components to skip synchronous telemetry event POSTs for benchmark traffic so the measurement focuses on mesh-path coordination rather than telemetry fan-out cost. Manual traffic and scripted functional tests continue to exercise telemetry normally.
