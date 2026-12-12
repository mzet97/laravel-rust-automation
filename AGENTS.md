# Laravel Rust Automation — Agent & Developer Guide

This repository is **Laravel Rust Automation** (`https://github.com/mzet97/laravel-rust-automation`), a 100% open-source (MIT) workflow automation, system integration, durable execution, and AI agent orchestration platform built on **Laravel for Rust** (`laravel-rust 0.3.0`).

> Independent project. No official affiliation, certification, or endorsement by the Laravel team is claimed.

## Governance & Persistent Memory

Before making any change, read:
1. `.specify/memory/constitution.md` — 12 inviolable architectural & product principles.
2. `PROJECT_STATUS.md` — current milestone, verified capabilities, gate results, blockers, and next eligible task.
3. `ROADMAP.md` — milestone plan (`M0`–`M9`).
4. `docs/architecture/framework-capability-matrix.md` — verified vs. planned `laravel-rust 0.3.0` capabilities.
5. `docs/decisions/README.md` — Architecture Decision Records (`ADR-*`).
6. Active spec directory under `specs/` (`spec.md`, `plan.md`, `tasks.md`, `verification.md`).

## Project Layout

- `src/app.rs` — Application bootstrap (`Application::configure()`), migrations, auth, routing, middleware, error rendering.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Resource-oriented request handlers (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`; extract sub-resources instead of custom verbs).
- `src/http/middleware/` — Application middleware (`HandleInertiaRequests`, security/tenant/MFA middleware).
- `src/models/` — Database models, factories, and policies (co-located per domain model).
- `src/config/` — Configuration sections (`database.rs`, `cors.rs`, etc.).
- `src/console/` — Console commands and scheduled tasks (`workflow:recover`, `workflow:prune`).
- `src/workflows/` — Native `laravel::workflow` durable workflows.
- `database/migrations/` — Forward-only Rust migrations (`&mut laravel::db::Transaction<'_>`).
- `resources/js/` — Inertia + React + TypeScript (strict) + Tailwind frontend.
- `tests/` — Feature, workflow, package-provider, security, and integration tests (`#[laravel::test]`).

## Commands

- Rust format check: `cargo fmt --check`
- Rust lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- Rust tests: `cargo test --workspace --locked` (add `--offline` if offline)
- Security & license audit: `cargo audit` and `cargo deny check`
- Frontend typecheck: `npm run types:check`
- Frontend lint/format: `npm run check` / `npm run check:fix`
- Frontend build: `npm run build`
- Local infra: `docker compose up -d` (PostgreSQL 17 on `5439`, Redis 7 on `6380`, Mailpit on `1026`/`8026`)

## Conventions

- **Check installed framework docs first.** Locate `laravel-rust-0.3.0/docs/` in the Cargo registry cache before using any framework API. Never invent APIs from Laravel PHP.
- **Keep `[lib] name = "app"`** in `Cargo.toml`.
- **Declare migrations at module level** (`laravel::db::migrations!(fn migrations = "database/migrations");`) per `laravel-rust 0.2+`.
- **Tenant safety:** never trust a client-supplied `organization_id` alone; prefer `404` over `403` when cross-tenant existence disclosure is a risk; propagate tenant context across async/workflow boundaries.
- **No fabricated claims:** never mark a feature `VERIFIED` without executed tests and recorded evidence in `verification.md` and `PROJECT_STATUS.md`.
- **Never modify `Laravel_Rust_SaaS_Kit`** without explicit owner authorization.
