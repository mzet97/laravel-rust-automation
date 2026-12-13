# Tasks — SPEC-008: M8 Advanced Ecosystem

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-801 | Write ADR-007 for WASM sandbox architecture & isolation boundaries | `FR-802`, `SEC-801` | DONE | `docs/decisions/adr-007-wasm-sandbox-and-isolation.md` |
| T-802 | Implement 16 hardened data transformation nodes (incl. XXE-safe XML & linear-time Regex) | `FR-801`, `SEC-801` | DONE | `src/automation/runtime/data_nodes.rs` |
| T-803 | Implement pure-Rust fuel-metered, capability-denied WASM v1 MVP sandbox & `code.wasm_sandbox` node | `FR-802`, `SEC-801`, `AC-802` | DONE | `src/automation/sandbox/wasm.rs` |
| T-804 | Implement MIT-original n8n workflow JSON importer + `POST /workflows/import/n8n` | `FR-803`, `AC-803` | DONE | `src/automation/importers/n8n.rs`, `src/http/handlers/n8n_imports.rs` |
| T-805 | Write & pass `tests/advanced_ecosystem.rs` + full quality gates + commit M8 | `AC-801`–`AC-803` | DONE | `tests/advanced_ecosystem.rs` (3/3 passed) |
