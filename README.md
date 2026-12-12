# Laravel Rust Automation

**Laravel Rust Automation** is a 100% open-source (**MIT License**) workflow automation, system integration, durable execution, and AI agent orchestration platform built natively on **Laravel for Rust** (`laravel-rust 0.3.0`).

> **Independence Notice:** Laravel Rust Automation is an independent open-source project. No official affiliation, certification, or endorsement by the Laravel team is claimed.

## Current Status

This repository has completed and verified **M0 — Research & SDD Foundation** and **M1 — Platform Foundation** (next: **M2 — Automation Runtime**). See [PROJECT_STATUS.md](PROJECT_STATUS.md) for exact gate results and active milestone progress.

### Verified in M0 & M1
- `laravel-rust 0.3.0` (Rust edition 2024) application with Inertia + React 19 + TypeScript 7 (strict) + Tailwind CSS 4 + Vite Plus.
- Native session authentication, email verification, password reset, and **mandatory TOTP MFA** (encrypted secrets, atomic replay counter, hashed single-use recovery codes, IP + account throttling, session regeneration, security/no-store headers).
- Multi-tenant **Organizations**, memberships, hashed expiring invitations, fail-closed `TenantContext`, transactional last-owner invariant, and exhaustive **Typed RBAC** (`Owner`, `Administrator`, `Developer`, `Operator`, `Viewer` across 15 granular permissions).
- **Encrypted Credential Vault** foundation (`laravel::crypt`, versioned secret rotation, revocation, zero plaintext HTTP leakage) and tenant-scoped immutable **Audit Logs**.
- Dark/light theme toggle, `en-US` and `pt-BR` localization, health endpoints (`/up`, `/health/live`, `/health/ready`), and `/api/version`.
- Automated technical proofs for `laravel-rust 0.3.0` dynamic durable workflows (`tests/workflow_proof.rs`, 8/8), `ServiceProvider` package integration (`tests/package_provider_proof.rs`, 2/2), and M1 security & cross-tenant isolation (`tests/auth_and_mfa.rs`, `tests/tenant_isolation.rs`, `tests/credential_vault.rs`) — **24/24 tests passing** against PostgreSQL 17.
- SDD governance (`.specify/memory/constitution.md`, templates, `ADR-001`–`ADR-006`, STRIDE Threat Model, Framework Capability Matrix), Docker Compose stack, non-root multi-stage `Dockerfile`, `deny.toml`, and CI workflow.

### Planned (Not Yet Implemented)
- **M2:** Dynamic DAG runtime (`ExecuteAutomation`), immutable workflow versions, bounded expression engine, SSRF-safe HTTP Request node.
- **M3:** Visual Automation Studio (`@xyflow/react`) and end-to-end 26-step MVP workflow.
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
