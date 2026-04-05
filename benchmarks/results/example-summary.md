# Example Result Summary

This file documents the intended analysis shape for local benchmark runs.

## Baseline Direct Backend

Direct access to `backend-v1` establishes the lower-bound latency for the Wasm business-logic path without policy, routing, retries, or telemetry fan-out. The expected result is the best average latency and the narrowest p95 spread.

## Routed Mesh-Style Path

The routed path adds frontend, policy, router, and telemetry work. The expected behavior is moderately higher average latency, a wider p95, and near-target weighted distribution when `backend-v2` is healthy.

## Failure And Recovery

Under `backend-v2` failure injection, the observable goals are:

- transient retry activity
- a short-lived increase in latency and error counters
- circuit breaker transition to open
- rapid convergence of routed traffic to `backend-v1`
- successful reintroduction of `backend-v2` after reset or recovery

