# ADR-007: WebAssembly Sandbox and Untrusted Code Isolation

- **Status:** Accepted
- **Date:** 2026-12-13
- **Milestone:** M8

## Context
Users occasionally need custom deterministic data transformations beyond declarative expressions. Executing arbitrary native Rust, JavaScript `eval`, or shell scripts in the main server/worker process violates Constitution Principle IV (Secure by Default).

## Decision
1. **Pure-Rust Fuel-Metered, Capability-Denied WASM v1 MVP Sandbox (`src/automation/sandbox/wasm.rs`)**:
   - Validates standard WebAssembly binary modules (`\0asm\x01\0\0\0`).
   - **Denies ALL host imports fail-closed** (no filesystem, no network, no environment variables, no credentials, no arbitrary host calls).
   - Enforces explicit **CPU fuel metering** (`max_fuel`, default 10,000, hard cap 100,000) to deterministically halt infinite loops.
   - Enforces bounded **linear memory** (default 1 page = 64 KiB, hard cap 4 pages = 256 KiB) with strict bounds checks on every load/store.
   - Enforces bounded operand/call stack depth (256 frames/values) and zero `unsafe` code.
   - Zero additional external crate dependencies — compiles and verifies 100% offline with MIT-clean supply chain.
2. **Honest Security Boundary for Hostile Multi-Tenancy**:
   - In-process WebAssembly sandboxing is **not** treated as an absolute security boundary against Spectre/side-channel attacks in hostile multi-tenant deployments.
   - Operators running untrusted multi-tenant code in hostile environments SHOULD combine WASM execution with OS-level process/container isolation (e.g., dedicated worker replicas with seccomp/cgroups or optional Wasmtime Component Model worker isolation in future releases).

## Consequences
- Untrusted user `.wasm` transforms run safely with deterministic resource limits and zero access to host filesystem, network, or vaulted credentials.
