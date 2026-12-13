# Plan — SPEC-008: M8 Advanced Ecosystem

1. Author ADR-007 documenting the pure-Rust WASM v1 MVP sandbox and defense-in-depth recommendations (Wasmtime Component Model + OS process isolation for hostile multi-tenancy).
2. Implement `src/automation/runtime/data_nodes.rs` (16 hardened data pipeline nodes).
3. Implement `src/automation/sandbox/wasm.rs` + `code.wasm_sandbox` node.
4. Implement `src/automation/importers/n8n.rs` + `POST /workflows/import/n8n` handler (`src/http/handlers/n8n_imports.rs`).
5. Register all M8 nodes in `NodeRegistry::with_builtin_nodes()`, wire route in `src/routes/web.rs`, and verify `AC-801`–`AC-803` in `tests/advanced_ecosystem.rs`.
