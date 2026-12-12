# ADR-002: Laravel Rust 0.3.0 Native Capabilities First

- **Status:** Accepted
- **Date:** 2026-12-12
- **Constitution Alignment:** Principles I, II, VII, XI

## Context

`laravel-rust 0.3.0` (`edition = "2024"`, Rust `1.99+`) is available and introduces unified database APIs (`laravel::db::Transaction` without `sqlx` exposure), enhanced durable workflows (`task::try_join!`, `inbox_for`, `claim`, `current_step().key()`), module-level `migrations!`, `TokenMismatch` `403` CSRF handling, and `ServiceProvider` package support.

## Decision

1. Pin `laravel-rust = "0.3"` with features `["database-postgres", "redis", "opentelemetry"]` as the foundational backend framework.
2. Always consult the installed `laravel-rust-0.3.0/docs/` Markdown documentation before using any framework API.
3. Require every non-framework crate added to `Cargo.toml` to document: requirement solved, why `laravel-rust` does not cover it, MIT-compatible license, security impact, performance impact, and maintenance cost.
4. Keep Node.js strictly confined to frontend build/typecheck/lint/E2E tooling; production runtime is pure compiled Rust.

## Consequences

- Eliminates custom auth, queue, scheduler, workflow, session, and CSRF boilerplate.
- Pre-1.0 framework risk is mitigated via `Cargo.lock`, automated CI gates, and the `framework-capability-matrix.md` audit.
