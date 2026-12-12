# Laravel Rust Automation

**Laravel Rust Automation** is a 100% open-source (**MIT License**) workflow automation, system integration, durable execution, and AI agent orchestration platform built natively on **Laravel for Rust** (`laravel-rust 0.3.0`).

> **Independence Notice:** Laravel Rust Automation is an independent open-source project. No official affiliation, certification, or endorsement by the Laravel team is claimed.

## Current Status

This repository is currently at **M0 — Research & SDD Foundation**. See [PROJECT_STATUS.md](PROJECT_STATUS.md) for the exact list of verified capabilities, test results, and active milestone progress.

### Verified in M0
- `laravel-rust 0.3.0` (Rust edition 2024) application skeleton with Inertia + React + TypeScript (strict) + Tailwind CSS.
- Health endpoints (`/up`, `/health/live`, `/health/ready`) and `/api/version`.
- Forward-only database migrations including `laravel::workflow::tables!()`, `laravel::queue::tables!()`, and `laravel::cache::tables!()`.
- Automated technical proofs verifying `laravel-rust 0.3.0` dynamic durable workflows (dynamic step IDs, replay, retries, sleeps, waits/resumes, early claim, `task::try_join!` parallelism, `queue::batch` fan-out/fan-in, cancellation, and `current_step().key()` idempotency keys) and `ServiceProvider` package registration.
- SDD governance (`.specify/memory/constitution.md`, templates, `ADR-001`–`ADR-006`, STRIDE Threat Model, Framework Capability Matrix).
- Local Docker Compose stack (PostgreSQL 17, Redis 7, Mailpit), multi-stage non-root `Dockerfile`, `deny.toml`, and CI workflow.

### Planned (Not Yet Implemented)
- **M1:** Authentication, mandatory TOTP MFA, multi-tenant organizations, typed RBAC, encrypted Credential Vault, audit logs.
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
