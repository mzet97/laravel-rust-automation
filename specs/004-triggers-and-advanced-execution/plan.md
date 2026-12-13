# Technical Plan — SPEC-004: M4 Triggers & Advanced Execution

- Add `hmac = "0.13"` and `cronexpr = "1.7"` to `Cargo.toml` (both already locked in `Cargo.lock` — zero new external crates).
- Migration `0001_01_01_000009_create_triggers_and_approvals_tables.rs` creating `webhook_endpoints`, `webhook_events`, `workflow_schedules`, `domain_event_subscriptions`, `human_approvals`.
- Models in `src/models/trigger.rs`.
- Actions in `src/actions/triggers.rs` (webhook creation/HMAC verification/ingestion, schedule creation/due dispatch with `FOR UPDATE SKIP LOCKED`, domain event subscription & dispatch, human approval creation & decision resumption).
- Extend `src/automation/runtime/nodes.rs` and `NodeRegistry` with M4 trigger & flow nodes (`trigger.webhook`, `trigger.schedule`, `trigger.domain_event`, `flow.switch`, `flow.filter`, `flow.merge`, `flow.split`, `flow.wait`, `flow.human_approval`, `flow.loop`, `flow.sub_workflow`, `flow.stop_error`).
- Extend `src/workflows/execute_automation.rs` to handle native `flow.wait` (`run.sleep`), `flow.human_approval` (`run.wait_for` + `human_approvals` row), `flow.merge` (multi-edge fan-in input aggregation), and `flow.sub_workflow` (in-process bounded sub-graph execution with depth cap 5).
- Handlers & routes: `POST /api/webhooks/{path_token}`, `POST /workflows/{id}/webhooks`, `POST /workflows/{id}/schedules`, `POST /workflows/{id}/event-subscriptions`, `POST /approvals/{approval_id}/decisions`.
- Register `automation:dispatch-schedules` command in `src/console/` scheduled every minute.
- Automated verification in `tests/triggers_and_advanced_execution.rs`.
