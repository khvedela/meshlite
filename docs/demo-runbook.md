# Demo Runbook

1. Start the stack with `make up`.
2. Confirm the public path with `make smoke`.
3. Set weights to `90/10` with `./scripts/set-weights.sh 90 10`.
4. Run `make test-routing` or `make benchmark-mesh` to observe the canary split.
5. Force backend-v2 failure with `./scripts/toggle-backend-v2-failure.sh always_fail`.
6. Run `make test-resilience` and inspect `GET http://127.0.0.1:8001/admin/health`.
7. Open Grafana at `http://127.0.0.1:3000` and inspect request, error, and circuit-state panels.
8. Restore backend-v2 with `./scripts/toggle-backend-v2-failure.sh off` and `./scripts/reset-circuit.sh`.
9. Run `make test-recovery`.

