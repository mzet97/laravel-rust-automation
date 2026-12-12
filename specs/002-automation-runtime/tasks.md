# Tasks — SPEC-002: M2 Automation Runtime

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-201 | Enable `tokio` `net`/`time` (zero new crates) & add migration `000008` + workflow models | `FR-201`–`FR-206` | DONE | `Cargo.toml`, `database/migrations/000008`, `src/models/workflow.rs` |
| T-202 | Implement declarative `WorkflowDefinition` schema (`v1`) & strict DAG validator (Kahn's topo sort, cycle rejection, limits) | `FR-202`, `NFR-201`, `AC-201` | DONE | `src/automation/graph/` |
| T-203 | Implement safe bounded `ExpressionEngine` (`{{ ... }}`, AST depth/ops/size limits, zero eval) | `SEC-203`, `NFR-201`, `AC-201` | DONE | `src/automation/expressions/mod.rs` (2/2 unit tests) |
| T-204 | Implement DNS-pinned + `.no_proxy()` SSRF guard (`src/automation/security/ssrf.rs`) + unit tests | `SEC-201`, `AC-205` | DONE | `src/automation/security/ssrf.rs` (2/2 unit + runtime tests) |
| T-205 | Implement `AutomationNode`, `NodeRegistry`, and M2 built-in nodes (`trigger.manual`, `data.set_fields`, `data.json_transform`, `logic.if`, `network.http_request`) | `FR-204`, `FR-205`, `NFR-202` | DONE | `src/automation/runtime/` |
| T-206 | Implement native durable workflow `ExecuteAutomation` + workflow actions (`publish`, `execute`, `cancel`) | `FR-202`–`FR-206`, `SEC-204`, `AC-202`–`AC-204` | DONE | `src/workflows/execute_automation.rs`, `src/actions/workflows.rs` |
| T-207 | Wire M2 Web/API handlers, routes & Workflows/Executions Inertia views | `FR-201`, `FR-206`, `SEC-202` | DONE | `src/http/handlers/`, `resources/js/pages/{Workflows,Executions}/` |
| T-208 | Write & pass M2 tests (DAG, expressions, SSRF, HTTP retry/idempotency, PostgreSQL crash recovery, cross-tenant `404`) + full quality gates | `AC-201`–`AC-206` | DONE | `tests/automation_runtime.rs` (4/4), `verification.md` |
