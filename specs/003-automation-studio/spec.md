# SPEC-003: M3 — Automation Studio

- **Status:** VERIFIED
- **Milestone:** M3
- **Updated:** 2026-12-12

## 1. Objective & Scope

Deliver the visual **Automation Studio** built with React Flow (`@xyflow/react`), Inertia, React, TypeScript (strict), and Tailwind CSS so users can design, configure, validate, publish, execute, inspect, export, and import workflows visually in the browser without editing raw JSON or code.

### In Scope
- **Visual Studio Canvas (`@xyflow/react`)**:
  - Top bar: editable workflow name, Save Draft, Validate, Publish, Execute, Undo, Redo, Auto-Layout, Version History drawer, Validation status badge, Export JSON, Import JSON.
  - Node Catalog sidebar: search, category filter (`trigger`, `flow`, `data`, `network`), drag-and-drop or click-to-add onto canvas.
  - Canvas: custom typed Automation nodes showing icon/category/status/ports (`input`, `output`, `true`/`false`), custom edges, minimap, zoom/pan controls, multi-selection, keyboard shortcuts (`Ctrl+Z` / `Ctrl+Y` / `Delete`), visual execution path status overlays.
  - Node Configuration panel: schema-driven form generated from `NodeDescriptor.config_schema`, organization credential selector (metadata only — never secrets), expression helper chips (`{{ input.* }}`, `{{ nodes.<id>.output.* }}`), retry & timeout controls, and live node input/output inspection from the latest execution.
  - Execution panel: latest execution timeline, per-node status, attempt count, output port, input/output JSON inspection, error display, and Cancel action.
- **Workflow Export & Import (Section 26)**:
  - `GET /workflows/{id}/export`: exports versioned JSON (`format_version: 1`, workflow name, description, DAG definition) with `credential_id` stripped/mapped to portable `credential_ref` placeholders — NEVER exporting decrypted or encrypted secrets.
  - `POST /workflows/import`: validates schema, size limit (256 KiB), node types, expressions, and DAG structure; remaps/strips unknown credential references; ALWAYS imports as `draft` (never auto-published or auto-activated).
- **Starter Workflow Templates (`GET /templates`, `POST /templates/{slug}/install`)**:
  - Built-in curated starter templates (e.g., *HTTP Order Triage*, *Data Normalization Pipeline*, *Conditional Alert Router*) installable into the active organization as a `draft` workflow.
- **Validation endpoint (`POST /workflows/{id}/validations`)**:
  - Runs backend DAG + expression + credential validation on draft JSON and returns structured `ValidationIssue[]` for instant Studio feedback.
- **Playwright E2E + Rust Integration Tests**:
  - Rust tests verifying export secret-stripping, import validation/draft-only guarantee, template install, validation API, and cross-tenant `404`.
  - Automated Playwright E2E test executing the **Mandatory MVP Scenario** in a real browser against the live Rust server + PostgreSQL 17!

### Out of Scope
- Webhook/Schedule/Domain Event trigger runtimes and parallel/loop/human-approval execution nodes (M4).
- AI Workflow Builder natural-language generation (M7).

## 2. Requirements
- `FR-301`: Visual Studio canvas renders and edits `WorkflowDefinition` (`v1`) graphs using `@xyflow/react`, preserving node positions, edges, ports (`true`/`false`/`output`), and configs on Save.
- `FR-302`: Schema-driven configuration panel supports editing all M2 node types, selecting organization credentials, configuring retries/timeouts, and testing/inspecting execution outputs.
- `FR-303`: Export produces a versioned, secret-free JSON bundle; Import validates structure/size/expressions and creates a `draft` workflow only.
- `FR-304`: Starter templates can be browsed and installed into the active organization as drafts.
- `FR-305`: Backend `POST /workflows/{id}/validations` validates draft graphs without publishing.
- `SEC-301`: Exported JSON NEVER includes plaintext or encrypted credentials; imported workflows NEVER auto-activate or inherit cross-tenant `credential_id`s.
- `SEC-302`: All Studio, export, import, validation, and template install endpoints enforce fail-closed `TenantContext` and typed RBAC (`workflows.read`, `workflows.create`, `workflows.update`, `workflows.publish`, `workflows.execute`).

## 3. Acceptance Criteria
- `AC-301`: Frontend compiles cleanly with `@xyflow/react`, strict TypeScript, `vp check`, and `vp build`.
- `AC-302`: Rust integration tests pass for validation endpoint, secret-free export, draft-only import (including rejecting cyclic/oversized/malicious-expression imports), template installation, and cross-tenant `404`.
- `AC-303`: Playwright E2E passes in headless Chromium covering account registration, TOTP MFA enrollment, workspace/Studio creation, adding/connecting/configuring nodes, publishing, executing, inspecting execution results, exporting, and importing as draft.
