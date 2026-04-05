# Architecture Rationale

MeshLite uses multiple wasmCloud HTTP components instead of colocated sidecar proxies. Each responsibility is isolated into a component boundary: ingress/frontend, policy, routing/resilience, versioned backends, telemetry aggregation, and admin control.

The internal data path stays simple on purpose. Components communicate over HTTP inside the lattice and use a telemetry collector component for Prometheus exposition. This keeps the prototype transparent and demo-friendly while still exercising wasmCloud deployment, composition, and provider linking.

The router component owns mesh-style runtime state: weighted routing configuration, retry settings, backend-v2 circuit state, and a rolling log of recent routing decisions. Admin operations mutate that runtime state explicitly over a control API rather than by mutating deployment manifests.

