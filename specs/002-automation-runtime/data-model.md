# Data Model — SPEC-002: M2 Automation Runtime

Forward-only migration `0001_01_01_000008_create_automation_runtime_tables.rs`. Native `laravel::workflow` tables (`workflow_runs`, `workflow_steps`, `workflow_waits`, `workflow_resumes`, `workflow_attributes`) remain the source of truth for replay, leases, and wake-ups; the tables below store tenant-scoped definitions, immutable published snapshots, and execution projections.

## Tables

1. **`workflows`**:
   - `id`, `organization_id` (FK -> `organizations.id` CASCADE), `name`, `description TEXT NULL`, `status VARCHAR(24)` (`draft`, `published`, `active`, `inactive`, `archived`), `draft_definition_json TEXT`, `published_version_id BIGINT NULL`, `created_by_user_id` (FK -> `users.id`), `timestamps`.
   - Composite index `(organization_id, status)`, `(organization_id, id)`.
2. **`workflow_versions`** (immutable after insert):
   - `id`, `organization_id` (FK -> `organizations.id` CASCADE), `workflow_id` (FK -> `workflows.id` CASCADE), `version_number INTEGER`, `schema_version INTEGER DEFAULT 1`, `definition_json TEXT`, `definition_sha256 VARCHAR(64)`, `published_by_user_id` (FK -> `users.id`), `created_at TIMESTAMP`.
   - Unique `(workflow_id, version_number)`, index `(organization_id, workflow_id)`.
3. **`workflow_executions`**:
   - `id`, `organization_id` (FK -> `organizations.id` CASCADE), `workflow_id` (FK -> `workflows.id` CASCADE), `workflow_version_id` (FK -> `workflow_versions.id`), `workflow_run_id UUID NULL` (binds to native `laravel::workflow::RunId`), `trigger_kind VARCHAR(32)` (`manual`, `webhook`, `schedule`, `event`), `status VARCHAR(24)` (`queued`, `running`, `waiting`, `retrying`, `completed`, `failed`, `cancelling`, `cancelled`, `timed_out`), `triggered_by_user_id BIGINT NULL`, `input_json TEXT`, `output_json TEXT NULL`, `error_message TEXT NULL`, `started_at TIMESTAMP NULL`, `finished_at TIMESTAMP NULL`, `timestamps`.
   - Composite indexes `(organization_id, created_at)`, `(organization_id, workflow_id, id)`.
4. **`node_executions`**:
   - `id`, `organization_id` (FK -> `organizations.id` CASCADE), `execution_id` (FK -> `workflow_executions.id` CASCADE), `node_id VARCHAR(120)`, `node_type VARCHAR(120)`, `step_key VARCHAR(200)`, `status VARCHAR(24)` (`pending`, `ready`, `running`, `completed`, `failed`, `retrying`, `skipped`, `cancelled`), `attempts INTEGER DEFAULT 0`, `output_port VARCHAR(64) NULL`, `input_json TEXT NULL`, `output_json TEXT NULL`, `error_message TEXT NULL`, `started_at TIMESTAMP NULL`, `finished_at TIMESTAMP NULL`, `timestamps`.
   - Unique `(execution_id, step_key)`, index `(organization_id, execution_id)`.
