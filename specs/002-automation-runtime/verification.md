# Verification Evidence — SPEC-002: M2 Automation Runtime

- **Verified Date:** 2026-12-12
- **Framework:** `laravel-rust 0.3.0` (`edition = "2024"`, `rustc 1.100.1`, PostgreSQL 17)

## Gate Results

| Gate | Command | Exit Code | Result |
|---|---|---|---|
| Rust format | `cargo fmt --check` | `0` | Pass |
| Rust clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | `0` | Pass (0 warnings) |
| Migrations | `cargo run --locked --offline -- migrate --force` | `0` | Pass (9/9 total migrations `000000`–`000008` on PostgreSQL 17) |
| Rust tests | `cargo test --workspace --locked --offline` | `0` | **32 passed, 0 failed** (9 unit + 23 integration/security/runtime/workflow/package) |
| Vulnerability audit | `cargo audit --no-fetch` | `0` | Pass (0 vulnerabilities / 422 dependencies — zero new external crates added) |
| License / ban / source audit | `cargo deny --offline --target x86_64-pc-windows-msvc check licenses bans sources` | `0` | `bans ok, licenses ok, sources ok` |
| Frontend checks & build | `npm run types:check && npm run check && npm run build` | `0` | Pass (23 TS/TSX files, 0 warnings/errors, built in 474ms) |

## Traceability Matrix

| Requirement / AC | Test Case | Evidence |
|---|---|---|
| `FR-202`, `NFR-201`, `SEC-202`, `SEC-203` / `AC-201` | `tests/automation_runtime.rs::dag_validator_rejects_cycles_unknown_nodes_bad_ports_expressions_and_foreign_credentials` + unit tests in `src/automation/expressions/mod.rs` | Pass (cycles, invalid ports, disallowed `credentials.*` expr, AST depth limit, cross-tenant cred ref rejected) |
| `FR-203`–`FR-205`, `SEC-204` / `AC-202`, `AC-203`, `AC-204` | `tests/automation_runtime.rs::end_to_end_http_retry_idempotency_branching_and_postgres_recovery` | Pass (PostgreSQL `WORKFLOW_STORE=database` checkpoint & replay, `trigger_1` `tries == 1`, `http_1` `tries == 2` with identical `Idempotency-Key`, vaulted `Authorization` injected without leakage, `branch_yes` completed, `branch_no` skipped) |
| `SEC-201` / `AC-205` | `tests/automation_runtime.rs::ssrf_and_redirects_fail_fatally_without_retrying` + unit tests in `src/automation/security/ssrf.rs` | Pass (`.no_proxy()`, DNS pinning, redirects disabled; `169.254.169.254`, `[::ffff:127.0.0.1]`, `302 -> metadata` fail fatally on attempt 1) |
| `FR-201`, `FR-206`, `SEC-202` / `AC-206` | `tests/automation_runtime.rs::cross_tenant_workflows_and_executions_return_404_and_rbac_is_enforced` | Pass (cross-tenant `404` across workflows/publish/execute/delete/executions/cancel; `Operator` RBAC verified; `/api/v1/nodes` returns 5 nodes) |
