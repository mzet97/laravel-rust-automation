# Changelog

All notable changes to **Laravel Rust Automation** are documented in this file.

## [Unreleased]

### Added (M3 — Automation Studio)
- Built visual React Flow (`@xyflow/react`) Automation Studio (`resources/js/automation/`) with searchable/filterable node catalog, custom typed Automation nodes/ports, minimap, controls, undo/redo stack, deterministic DAG auto-layout, schema-driven node configuration panel, vaulted credential selector, live execution I/O inspector, and JSON toggle.
- Added secret-free workflow JSON export (`GET /workflows/{id}/export`), validated draft-only import stripping foreign credentials (`POST /workflows/import`), live validation endpoint (`POST /workflows/{id}/validations`), and installable starter templates (`GET /templates`, `POST /templates/{slug}/install`).
- Added Rust Studio tests (`tests/automation_studio.rs`) and live Chromium Playwright E2E test (`e2e/mvp-studio.spec.ts`) passing end-to-end against PostgreSQL 17.

### Added (M2 — Automation Runtime)
- Added migration `000008` and domain models (`Workflow`, `WorkflowVersion`, `WorkflowExecution`, `NodeExecution`).
- Implemented versioned declarative DAG schema (`v1`, JSON Schema contract) and strict backend DAG validator (`src/automation/graph/validator.rs`: Kahn topological sort, cycle rejection, complexity limits, port/node validation, expression validation, and tenant credential ownership check).
- Implemented safe bounded declarative `ExpressionEngine` (`src/automation/expressions/mod.rs`, ADR-006) with hard byte/AST-depth/op-count/output limits and strict namespace allowlist.
- Implemented DNS-pinned + `.no_proxy()` SSRF-safe outbound HTTP guard (`src/automation/security/ssrf.rs`) blocking loopback, private RFC1918/ULA, link-local/cloud metadata (`169.254.169.254`), CGNAT, IPv4-mapped IPv6 bypasses, and redirects by default.
- Implemented `AutomationNode` trait, `NodeRegistry`, and 5 built-in nodes (`trigger.manual`, `data.set_fields`, `data.json_transform`, `logic.if`, `network.http_request`) plus `/api/v1/nodes` catalog endpoint.
- Implemented native durable workflow `ExecuteAutomation` (`src/workflows/execute_automation.rs`) with immutable version pinning, deterministic replay, retries/backoff/timeouts, deterministic `workflow::current_step().key()` idempotency keys, branch skipping, and PostgreSQL persistence/recovery.
- Added Workflows & Executions resource handlers, Inertia UI views, and M2 runtime/SSRF/recovery/isolation tests (`tests/automation_runtime.rs` — 32/32 workspace tests passing).

### Added (M1 — Platform Foundation)
- Implemented native `laravel::auth` registration, login, logout, email verification (`MustVerifyEmail`), and anti-enumeration password reset flows.
- Implemented mandatory TOTP MFA enrollment, atomic replay protection (`mfa_last_step`), SHA-256 hashed one-time recovery codes, IP + account MFA throttling, session regeneration (`session.regenerate()`), and security/no-store headers.
- Implemented multi-tenant organizations, memberships, hashed expiring invitations, fail-closed `TenantContext` (`from_session_for_write`), and transactional last-owner protection.
- Implemented exhaustive typed RBAC (`Role`: `Owner`, `Administrator`, `Developer`, `Operator`, `Viewer`; 15 granular `Permission` variants failing closed).
- Implemented Encrypted Credential Vault foundation (`credentials` & `credential_versions`) using `laravel::crypt` authenticated encryption, versioned rotation, revocation, `VaultSecret` debug redaction, and zero plaintext exposure over HTTP.
- Implemented tenant-scoped immutable `audit_logs` and Inertia/React workspace UI with dark/light theme toggle and `en-US` / `pt-BR` localization.
- Added M1 automated security & negative cross-tenant isolation tests (`tests/auth_and_mfa.rs`, `tests/tenant_isolation.rs`, `tests/credential_vault.rs` — 24/24 workspace tests passing).

### Added (M0 — Research & SDD Foundation)
- Initialized `laravel-rust 0.3.0` (`edition = "2024"`, Rust `1.99+`) application skeleton with Inertia + React + TypeScript + Tailwind CSS.
- Added forward-only core migrations (`users`, `sessions`, `cache`, `jobs`, `workflow_runs/steps/waits/resumes/attributes`).
- Ratified 12-principle Constitution (`.specify/memory/constitution.md`) and SDD templates (`.specify/templates/`).
- Documented `docs/architecture/framework-capability-matrix.md`, initial ADRs (`ADR-001`–`ADR-006`), and formal STRIDE/OWASP `docs/security/threat-model.md`.
- Added automated M0 proof tests for dynamic durable workflows (`tests/workflow_proof.rs`) and `ServiceProvider` package integration (`tests/package_provider_proof.rs`).
- Configured local `compose.yaml` (PostgreSQL 17, Redis 7, Mailpit), multi-stage non-root `Dockerfile`, `deny.toml`, and GitHub Actions CI.
