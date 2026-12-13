# Tasks — SPEC-003: M3 Automation Studio

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-301 | Install `@xyflow/react` and `@playwright/test` | `AC-301`, `AC-303` | DONE | `package.json`, `package-lock.json` |
| T-302 | Implement backend export, draft-only import, validation endpoint, templates & Studio props | `FR-303`–`FR-305`, `SEC-301`, `SEC-302` | DONE | `src/actions/workflows.rs`, `src/http/handlers/` |
| T-303 | Build `@xyflow/react` Automation Studio (`graphMapper`, `AutomationNodeCard`, `NodeConfigPanel`, `WorkflowStudio`) & `Templates/Index` | `FR-301`, `FR-302`, `FR-304` | DONE | `resources/js/automation/`, `resources/js/pages/` |
| T-304 | Write Rust Studio integration tests (`tests/automation_studio.rs`) | `AC-302`, `SEC-301`, `SEC-302` | DONE | `tests/automation_studio.rs` (2/2 passed) |
| T-305 | Write & run Playwright E2E test (`e2e/mvp-studio.spec.ts`) covering the Mandatory MVP Scenario | `AC-303` | DONE | `e2e/mvp-studio.spec.ts` (1/1 passed in 2.9s) |
| T-306 | Run full M3 quality gates, update `verification.md`, `ROADMAP.md`, and commit M3 | All M3 ACs | DONE | `specs/003-automation-studio/verification.md` |
