# Changelog

All notable changes to **Laravel Rust Automation** are documented in this file.

## [Unreleased]

### Added (M0 — Research & SDD Foundation)
- Initialized `laravel-rust 0.3.0` (`edition = "2024"`, Rust `1.99+`) application skeleton with Inertia + React + TypeScript + Tailwind CSS.
- Added forward-only core migrations (`users`, `sessions`, `cache`, `jobs`, `workflow_runs/steps/waits/resumes/attributes`).
- Ratified 12-principle Constitution (`.specify/memory/constitution.md`) and SDD templates (`.specify/templates/`).
- Documented `docs/architecture/framework-capability-matrix.md`, initial ADRs (`ADR-001`–`ADR-006`), and formal STRIDE/OWASP `docs/security/threat-model.md`.
- Added automated M0 proof tests for dynamic durable workflows (`tests/workflow_proof.rs`) and `ServiceProvider` package integration (`tests/package_provider_proof.rs`).
- Configured local `compose.yaml` (PostgreSQL 17, Redis 7, Mailpit), multi-stage non-root `Dockerfile`, `deny.toml`, and GitHub Actions CI.
