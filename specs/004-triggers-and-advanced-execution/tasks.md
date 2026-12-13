# Tasks — SPEC-004: M4 Triggers & Advanced Execution

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-401 | Enable `hmac` & `cronexpr` (already in Cargo.lock), add migration `000009` & models | `FR-401`–`FR-404` | DONE | `Cargo.toml`, `database/migrations/0001_01_01_000009_create_triggers_and_approvals_tables.rs`, `src/models/trigger.rs` |
| T-402 | Implement trigger actions (HMAC/replay/idempotency webhooks, `FOR UPDATE SKIP LOCKED` schedules, domain events, approvals) | `FR-401`–`FR-403`, `SEC-401` | DONE | `src/actions/triggers.rs` |
| T-403 | Implement M4 trigger & flow control nodes + durable `flow.wait`, `flow.human_approval`, `flow.merge`, `flow.loop`, `flow.sub_workflow` in `ExecuteAutomation` | `FR-404`, `SEC-402` | DONE | `src/automation/runtime/flow_nodes.rs`, `src/workflows/execute_automation.rs` |
| T-404 | Wire webhook ingestion API, trigger management handlers, approval decision handler, and scheduler command | `FR-401`–`FR-404` | DONE | `src/http/handlers/{webhooks,workflow_triggers,human_approvals}.rs`, `src/console/dispatch_schedules.rs`, `src/routes/` |
| T-405 | Write & pass `tests/triggers_and_advanced_execution.rs` + full quality gates + update `verification.md` & commit M4 | `AC-401`–`AC-405` | DONE | `tests/triggers_and_advanced_execution.rs` (5/5 passed; 39/39 total) |
