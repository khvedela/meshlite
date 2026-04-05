# Limitations And Non-Goals

MeshLite intentionally does not implement:

- mTLS or identity-based workload authentication
- generalized service discovery beyond the fixed demo topology
- distributed or durable circuit-breaker state across multiple hosts
- Kubernetes integration
- traffic mirroring, fault injection beyond the backend-v2 demo switch, or advanced policy languages
- production hardening for concurrency, persistence, rolling upgrades, or multi-tenant isolation

The prototype also keeps all runtime control state in-process for the router and policy components. That keeps the demo local and deterministic, but it means admin changes are scoped to the live component instance rather than replicated across a fleet.

