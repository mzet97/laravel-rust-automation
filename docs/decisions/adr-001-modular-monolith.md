# ADR-001: Modular Monolith First & Lazy Workspace Extraction

- **Status:** Accepted
- **Date:** 2026-12-12
- **Constitution Alignment:** Principles I, III, VIII, XI

## Context

Laravel Rust Automation must eventually support three deployment modes:
1. **Standalone** (primary web + worker + scheduler application),
2. **Embedded** (registered into host apps such as `Laravel_Rust_SaaS_Kit` via `ServiceProvider`), and
3. **Library / SDK** (programmatic node authoring and workflow execution without the web UI).

Prematurely splitting the repository into empty crates adds compilation and maintenance overhead without verified boundaries.

## Decision

1. Start as a **modular monolith** following the official `laravel-rust 0.3.0` application layout (`[lib] name = "app"`), running HTTP server, queue workers, and scheduler from the same compiled binary artifact.
2. Organize domain boundaries cleanly inside `src/automation/` (`graph`, `runtime`, `triggers`, `credentials`, `expressions`, `integrations`, `security`, `observability`) as milestones activate them.
3. Promote modules into dedicated Cargo workspace crates (`crates/automation-core`, `crates/automation-sdk`, `crates/automation-laravel`) only when their public contracts stabilize (M2/M5/M6) and reuse/embedding delivers concrete value.

## Consequences

- Zero extra operational infrastructure (no Kafka, Temporal, RabbitMQ, or Kubernetes) required to run or deploy.
- Clean path to Embedded Mode via `laravel::foundation::ServiceProvider`, verified in M0 (`tests/package_provider_proof.rs`).
