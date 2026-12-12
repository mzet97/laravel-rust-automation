# Laravel Rust Automation

**Laravel Rust Automation** is a 100% open-source (**MIT License**) workflow automation, system integration, durable execution, and AI agent orchestration platform built natively on **Laravel for Rust** (`laravel-rust 0.3.0`).

> **Independence Notice:** Laravel Rust Automation is an independent open-source project. No official affiliation, certification, or endorsement by the Laravel team is claimed.

## Current Status

This repository has completed and verified **M0 (Research & SDD Foundation)**, **M1 (Platform Foundation)**, and **M2 (Automation Runtime)** — next: **M3 (Automation Studio)**. See [PROJECT_STATUS.md](PROJECT_STATUS.md) for exact gate results and active milestone progress.

### Verified in M0, M1 & M2
- `laravel-rust 0.3.0` (Rust edition 2024) application with Inertia + React 19 + TypeScript 7 (strict) + Tailwind CSS 4 + Vite Plus.
- Native session authentication, email verification, password reset, and **mandatory TOTP MFA** (encrypted secrets, atomic replay counter, hashed single-use recovery codes, IP + account throttling, session regeneration, security/no-store headers).
- Multi-tenant **Organizations**, memberships, hashed expiring invitations, fail-closed `TenantContext`, transactional last-owner invariant, and exhaustive **Typed RBAC** (`Owner`, `Administrator`, `Developer`, `Operator`, `Viewer` across 15 granular permissions).
- **Encrypted Credential Vault** (`laravel::crypt`, versioned secret rotation, revocation, zero plaintext HTTP leakage) and tenant-scoped immutable **Audit Logs**.
- **Automation Runtime (`ExecuteAutomation`)**: versioned JSON Schema DAGs (`v1`), immutable `workflow_versions`, strict DAG validator (cycle rejection, port/expression/credential validation), safe bounded `ExpressionEngine`, `NodeRegistry` (`/api/v1/nodes`), 5 built-in nodes (`trigger.manual`, `data.set_fields`, `data.json_transform`, `logic.if`, DNS-pinned + `.no_proxy()` SSRF-safe `network.http_request` with `Idempotency-Key`), and PostgreSQL durable persistence/recovery.
- Dark/light theme toggle, `en-US` and `pt-BR` localization, Workflows/Executions views, health endpoints (`/up`, `/health/live`, `/health/ready`), and `/api/version`.
- **32/32 Rust tests passing** against PostgreSQL 17 (`tests/workflow_proof.rs`, `tests/package_provider_proof.rs`, `tests/health_and_api.rs`, `tests/auth_and_mfa.rs`, `tests/tenant_isolation.rs`, `tests/credential_vault.rs`, `tests/automation_runtime.rs` + unit tests).
- SDD governance (`.specify/memory/constitution.md`, templates, `ADR-001`–`ADR-006`, STRIDE Threat Model, Framework Capability Matrix), Docker Compose stack, non-root multi-stage `Dockerfile`, `deny.toml`, and CI workflow.

### Planned (Not Yet Implemented)
- **M3:** Visual Automation Studio (`@xyflow/react`), JSON import/export, templates, and Playwright E2E for the 26-step MVP workflow.
- **M4–M9:** Webhooks/Scheduler/Event triggers, Integration SDK & connectors, Embedded mode (`Laravel_Rust_SaaS_Kit`), AI Agents, WASM sandbox, benchmarks & production hardening.

## Quick Start (Local Development)

### Prerequisites
- Rust `1.99+` (tested with `rustc 1.100.1`)
- Node.js `22+` / `24+` (for frontend asset compilation only — no Node.js runtime in production)
- Docker & Docker Compose (for local PostgreSQL 17, Redis 7, Mailpit)

### Run Locally
```sh
cp .env.example .env
docker compose up -d
npm install
npm run build
cargo run -- migrate
cargo test --workspace --locked
```

## Architecture & Documentation

- [Constitution](.specify/memory/constitution.md)
- [Framework Capability Matrix](docs/architecture/framework-capability-matrix.md)
- [Architecture Decision Records](docs/decisions/README.md)
- [Threat Model (STRIDE + OWASP)](docs/security/threat-model.md)
- [Roadmap](ROADMAP.md)
- [Project Status](PROJECT_STATUS.md)

## License

Licensed under the standard **MIT License** — see [LICENSE](LICENSE).
