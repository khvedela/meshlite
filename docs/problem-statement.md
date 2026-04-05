# Problem Statement

MeshLite explores whether a narrow slice of service-mesh responsibilities can be expressed as wasmCloud-native application composition rather than as a sidecar-proxy data plane. The prototype focuses on request routing, resilience, explicit policy checks, and observability for Wasm-oriented distributed services.

The intent is not to replace Istio or to reproduce a general-purpose service mesh. Instead, the prototype asks a research-oriented question: which mesh behaviors are practical when the application itself is composed from WebAssembly components communicating through wasmCloud and NATS?

