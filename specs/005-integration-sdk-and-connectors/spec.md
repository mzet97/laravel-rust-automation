# SPEC-005: M5 — Integration SDK, Connectors & CLI

- **Status:** APPROVED
- **Milestone:** M5
- **Updated:** 2026-12-13

## 1. Objective & Scope
Provide a documented, extensible Rust Node & Trigger SDK (`src/automation/sdk.rs`) so developers can register custom nodes without modifying the core runtime; implement real, security-hardened connectors (`comm.email`, `db.postgres_query`, `db.redis_command`, `integration.github`, `integration.slack`, `integration.google_sheets`) with OAuth2 token-refresh support in the credential vault; and expose native `automation:*` console commands for diagnostics, workflow validation/import/export/execution, credential rotation, and scaffolding.

## 2. Requirements
- `FR-501`: Public Rust SDK (`app::automation::sdk::prelude`) and `AutomationExtension` hook allow registering custom `AutomationNode` implementations without editing core runtime code.
- `FR-502`: Native `comm.email` node sends transactional emails via `laravel::mail` (compatible with `mail::fake()`).
- `FR-503`: `db.postgres_query` executes parameterized read-only `SELECT` queries against an organization-scoped vaulted external connection string, caps rows at 200, and explicitly blocks access to the platform's internal `DATABASE_URL`.
- `FR-504`: `db.redis_command` executes allowlisted safe Redis commands (`GET`, `SET`, `DEL`, `EXPIRE`, `EXISTS`, `TTL`) against a vaulted Redis URL and rejects dangerous administrative/scripting commands (`FLUSHALL`, `EVAL`, `CONFIG`, `KEYS`).
- `FR-505`: `integration.github`, `integration.slack`, and `integration.google_sheets` operate through the DNS-pinned SSRF guard with server-side vaulted credential injection and deterministic idempotency keys.
- `FR-506`: Credential vault supports structured `OAuth2TokenBundle` storage and SSRF-safe token refresh.
- `FR-507`: Native console CLI commands (`automation:doctor`, `automation:version`, `automation:workflow-validate`, `automation:workflow-export`, `automation:workflow-import`, `automation:workflow-execute`, `automation:credentials-rotate`, `automation:make-node`, `automation:make-trigger`) work via the single Rust binary.
- `SEC-501`: `db.postgres_query` rejects non-`SELECT` statements and blocks platform internal database URLs; `db.redis_command` rejects all non-allowlisted commands; HTTP integrations enforce SSRF protection and never leak tokens in outputs/logs.

## 3. Acceptance Criteria
- `AC-501`: A custom node registered via `AutomationExtension` validates and executes end-to-end inside `ExecuteAutomation` without modifying core runtime files.
- `AC-502`: `comm.email` delivers mail verifiable via `laravel::mail::fake()`.
- `AC-503`: `db.postgres_query` executes parameterized `SELECT` against a real PostgreSQL connection, rejects `DROP`/`DELETE`, and blocks the platform's internal `DATABASE_URL`.
- `AC-504`: `db.redis_command` executes `SET`/`GET`/`DEL` against real Redis (`127.0.0.1:6380`) and rejects `FLUSHALL`/`EVAL`.
- `AC-505`: `integration.github`, `integration.slack`, `integration.google_sheets`, and `refresh_oauth2_token` work against real local HTTP test servers (with allowlist) and inject vaulted credentials without leaking them.
- `AC-506`: `automation:doctor`, `automation:version`, `automation:workflow-validate`, and `automation:make-node` execute cleanly via the application binary.
