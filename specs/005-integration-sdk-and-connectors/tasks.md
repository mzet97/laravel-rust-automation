# Tasks — SPEC-005: M5 Integration SDK, Connectors & CLI

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-501 | Expose `base64`, `redis`, `regex`, `tokio-postgres` in `Cargo.toml` | `FR-503`–`FR-506` | DONE | `Cargo.toml` |
| T-502 | Implement `src/automation/sdk.rs` + `AutomationExtension` hook + `examples/custom_node.rs` | `FR-501`, `AC-501` | DONE | `src/automation/sdk.rs`, `examples/custom_node.rs` |
| T-503 | Add `OAuth2TokenBundle` + SSRF-safe refresh to `src/support/vault.rs` | `FR-506`, `AC-505` | DONE | `src/support/vault.rs` |
| T-504 | Implement `src/automation/integrations/mod.rs` (Email, PostgreSQL, Redis, GitHub, Slack, Google Sheets) | `FR-502`–`FR-505`, `SEC-501` | DONE | `src/automation/integrations/mod.rs` |
| T-505 | Implement `automation:*` console commands in `src/console/automation_cli.rs` | `FR-507`, `AC-506` | DONE | `src/console/automation_cli.rs` |
| T-506 | Write & pass `tests/sdk_connectors_and_cli.rs` + full quality gates + commit M5 | `AC-501`–`AC-506` | DONE | `tests/sdk_connectors_and_cli.rs` (6/6 passed; 45/45 total) |
