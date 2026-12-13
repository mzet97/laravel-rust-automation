# Technical Plan — SPEC-003: M3 Automation Studio

## 1. Backend Additions (Resource-Oriented)
- `src/actions/workflows.rs`: add `export_workflow`, `import_workflow` (256 KiB cap, strips/nulls foreign `credential_id`, validates structure, creates `draft`), and `builtin_templates` + `install_template`.
- `src/http/handlers/workflow_validations.rs`: `POST /workflows/{workflow_id}/validations` -> returns JSON `{ valid: bool, issues: Vec<ValidationIssue> }`.
- `src/http/handlers/workflow_exports.rs`: `GET /workflows/{workflow_id}/export` -> returns secret-free JSON attachment (`application/json`).
- `src/http/handlers/workflow_imports.rs`: `POST /workflows/import` -> validates and creates draft workflow, redirects to `/workflows/{id}`.
- `src/http/handlers/templates.rs`: `GET /templates` (Inertia `Templates/Index`), `POST /templates/{slug}/install` (creates draft workflow).
- Update `src/http/handlers/workflows.rs::show` to pass organization `credentials` summaries (metadata only, zero secrets!) and latest `latestExecution` + `latestNodeExecutions` into the Studio page!

## 2. Frontend Studio Architecture (`resources/js/automation/`)
- `types.ts`: TypeScript types matching `WorkflowDefinition`, `NodeDescriptor`, `ValidationIssue`, `ExecutionDetail`, `NodeExecutionRow`, `CredentialSummary`.
- `graphMapper.ts`: Bidirectional pure mapper between `WorkflowDefinition` (`v1`) and React Flow `Node[]` / `Edge[]` + deterministic DAG auto-layout (layered topological layout!).
- `AutomationNodeCard.tsx`: Custom React Flow node component displaying category badge, node label, type, execution status pill (`completed`/`failed`/`skipped`/`running`), and named handles (`input`, `output`, `true`, `false`).
- `NodeConfigPanel.tsx`: Schema-driven configuration form + expression quick-insert chips + credential dropdown + retry/timeout inputs + latest node input/output inspector.
- `WorkflowStudio.tsx`: Complete Studio component (Top bar with Save/Validate/Publish/Execute/Undo/Redo/Auto-Layout/Export/Import/Versions, Node Catalog sidebar with search & category filter, `@xyflow/react` Canvas with Background/Controls/MiniMap, Right Config/Execution inspector drawer).
- Update `resources/js/pages/Workflows/Show.tsx` to mount `WorkflowStudio` (with optional raw JSON toggle for power users) and add `resources/js/pages/Templates/Index.tsx`.

## 3. Verification Strategy
- `tests/automation_studio.rs`: Rust integration tests for validation, secret-free export, draft-only import (valid + invalid/cyclic/cross-tenant-cred stripped), templates, and RBAC/cross-tenant `404`.
- `playwright.config.ts` + `e2e/mvp-studio.spec.ts`: Full browser E2E test executing against live `laravel-rust-automation` server + PostgreSQL 17!
