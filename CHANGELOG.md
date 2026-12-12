# Changelog

All notable changes to **Laravel Rust Automation** are documented in this file.

## [Unreleased]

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
