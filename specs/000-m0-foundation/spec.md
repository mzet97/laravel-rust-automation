# SPEC-000: M0 — Research & SDD Foundation

- **Status:** VERIFIED
- **Milestone:** M0
- **Updated:** 2026-12-12

## 1. Objective & Scope

Establish the verified technical, architectural, security, and SDD foundation for **Laravel Rust Automation** on `laravel-rust 0.3.0` prior to implementing platform features in M1+.

### In Scope
- Official `laravel-rust 0.3.0` application layout (`edition = "2024"`, Rust `1.99+`) with Inertia + React + TypeScript (strict) + Tailwind CSS.
- Ratified 12-principle Constitution (`.specify/memory/constitution.md`) and SDD templates.
- Framework Capability Matrix (`docs/architecture/framework-capability-matrix.md`), initial ADRs (`ADR-001`–`ADR-006`), and formal STRIDE/OWASP Threat Model (`docs/security/threat-model.md`).
- Automated technical proofs verifying `laravel-rust 0.3.0` dynamic durable workflows and `ServiceProvider` package integration.
- Health endpoints (`/up`, `/health/live`, `/health/ready`) and `/api/version`.
- Local `compose.yaml` (PostgreSQL 17, Redis 7, Mailpit), non-root multi-stage `Dockerfile`, `deny.toml`, and CI workflow.

### Out of Scope
- User authentication, MFA, organizations, RBAC, and Credential Vault (M1).
- Dynamic DAG runtime `ExecuteAutomation`, expression engine, and SSRF-safe HTTP node (M2).
- Visual React Flow editor (M3).

## 2. Requirements

- `FR-001`: Application boots on `laravel-rust 0.3.0` with Inertia + React + TypeScript + Tailwind and serves `/`, `/up`, `/health/live`, `/health/ready`, and `/api/version`.
- `FR-002`: Core forward-only migrations (`users`, `sessions`, `cache`, `jobs`, `workflow_*`) apply cleanly on PostgreSQL 17.
- `FR-003`: Automated proof verifies dynamic step IDs, persistence/replay, branching, retries with deterministic `current_step().key()` idempotency keys, `fatal`, sleeps, waits/resumes, timeouts, `inbox_for`, `task::try_join!` parallelism, `queue::batch` fan-out/fan-in with early `.claim()`, cancellation, `.unique()`, and `laravel::context` propagation.
- `FR-004`: Automated proof verifies `ServiceProvider` package integration (`config`, `register`, `boot`, `Inject<T>`, package routes, host overrides, and package workflows).
- `NFR-001`: Zero Rust compiler or Clippy warnings (`-D warnings`), clean `cargo fmt --check`, clean frontend `types:check`, `check`, and `build`.
- `SEC-001`: `deny.toml` enforces MIT-compatible licenses only; `Dockerfile` builds frontend in build stage and runs non-root without Node.js; STRIDE threat model documented.

## 3. Acceptance Criteria

- `AC-001`: `tests/health_and_api.rs` passes against real PostgreSQL 17 (`refresh_database`).
- `AC-002`: `tests/workflow_proof.rs` passes all 6 proof test cases covering every mandated dynamic workflow capability.
- `AC-003`: `tests/package_provider_proof.rs` passes both provider integration and boot invariant enforcement tests.
- `AC-004`: All M0 quality gates pass and real results are recorded in `specs/000-m0-foundation/verification.md` and `PROJECT_STATUS.md`.
