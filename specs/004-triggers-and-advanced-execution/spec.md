# SPEC-004: M4 — Triggers & Advanced Execution

- **Status:** APPROVED (Execution Started)
- **Milestone:** M4
- **Updated:** 2026-12-12

## 1. Objective & Scope
Extend the M2/M3 runtime with production-grade event-driven and scheduled triggers (Webhook with HMAC/replay/idempotency, Cron Schedule with overlap protection, Domain Event subscriptions) and advanced durable flow control (`flow.switch`, `flow.filter`, `flow.merge`, `flow.split`, durable `flow.wait`, durable `flow.human_approval`, bounded `flow.loop`, tenant-scoped `flow.sub_workflow`, `flow.stop_error`).

## 2. Requirements
- `FR-401`: Organizations can create webhook endpoints (`test`/`production`) bound to published workflows; incoming requests validate HMAC-SHA256 signature (`X-Automation-Timestamp` + `X-Automation-Signature`), enforce a ±300s replay window, and deduplicate via `Idempotency-Key`.
- `FR-402`: Organizations can configure cron schedules (`cronexpr` validated, timezone-aware, `allow`/`skip` overlap policy) dispatched via Laravel's native scheduler (`workflow:dispatch-schedules` every minute, backed by PostgreSQL `FOR UPDATE SKIP LOCKED`).
- `FR-403`: Domain events (`dispatch_domain_event`) trigger all active subscribed workflows strictly within the emitting `organization_id`.
- `FR-404`: `ExecuteAutomation` natively supports durable sleeps (`flow.wait` via `run.sleep`), durable human approvals (`flow.human_approval` via `run.wait_for` + `POST /approvals/{id}/decisions`), fan-out/fan-in (`flow.split` + `flow.merge`), multi-branch `flow.switch`, `flow.filter`, bounded `flow.loop` (max 100 iterations), tenant-scoped `flow.sub_workflow` (max depth 5), and `flow.stop_error`.
- `SEC-401`: Webhook HMAC verification uses constant-time comparison (`subtle::ConstantTimeEq`); secrets stored encrypted via `laravel::crypt`; invalid or replayed webhooks return `401`.
- `SEC-402`: Human approvals and sub-workflows enforce strict `organization_id` isolation (`404` cross-tenant) and RBAC (`workflows.execute` / `executions.cancel`).

## 3. Acceptance Criteria
- `AC-401`: Valid signed webhook starts 1 execution; invalid signature/expired timestamp returns `401`; duplicate `Idempotency-Key` returns existing execution without duplicating side effects.
- `AC-402`: Due cron schedule dispatches execution, advances `next_run_at`, and honors `overlap_policy = "skip"`.
- `AC-403`: Domain event triggers Org A workflow and never triggers Org B workflow.
- `AC-404`: `flow.wait` suspends via `run.sleep` and resumes after clock travel; `flow.human_approval` suspends via `run.wait_for`, blocks cross-tenant approval (`404`), and resumes cleanly on authorized approval decision.
- `AC-405`: `flow.switch`, `flow.filter`, `flow.merge`, `flow.loop` (enforcing iteration cap), `flow.sub_workflow` (blocking cross-tenant target), and `flow.stop_error` execute deterministically and pass all tests.
