# Project Status — Laravel Rust Automation

- **Updated:** 2026-12-12
- **Current Milestone:** **M1 — Platform Foundation (VERIFIED)** → Next eligible milestone: **M2 — Automation Runtime**
- **License:** 100% Open Source — OSI-approved **MIT License** ([LICENSE](LICENSE), [ADR-005](docs/decisions/adr-005-mit-license-and-dependencies.md))
- **Toolchain & Framework:** `laravel-rust 0.3.0` (`edition = "2024"`), `rustc 1.100.1`, `Laravel CLI 0.5.2`, Node `24.22.1`, PostgreSQL `17`, Redis `7`

## Completed & Verified Milestones

### M0 — Research & SDD Foundation (`SPEC-000` — VERIFIED)
- Constitution (12 Principles), SDD templates, `AGENTS.md`, `LICENSE` (MIT), `docs/architecture/framework-capability-matrix.md`, `ADR-001`–`ADR-006`, STRIDE Threat Model, Docker Compose (`5439`/`6380`/`1026`), non-root multi-stage `Dockerfile`, `deny.toml`, CI workflow, and automated proofs for `laravel-rust 0.3.0` dynamic durable workflows (`tests/workflow_proof.rs`, 8/8) and `ServiceProvider` packages (`tests/package_provider_proof.rs`, 2/2).

### M1 — Platform Foundation (`SPEC-001` — VERIFIED)
- **Authentication & Mandatory TOTP MFA:** Registration, login, logout, email verification (`MustVerifyEmail`), password reset, mandatory TOTP enrollment (`totp-rs 6.0.0`), atomic replay counter (`mfa_last_step`), hashed single-use recovery codes, IP + account MFA rate limits, `session.regenerate()`, `security_headers` + `Cache-Control: no-store, private`.
- **Multi-Tenancy & Typed RBAC:** `organizations`, `organization_members`, hashed expiring `organization_invitations`, organization switcher, fail-closed `TenantContext::from_session_for_write`, transactional last-owner invariant, exhaustive `Role` (`Owner`, `Administrator`, `Developer`, `Operator`, `Viewer`) & 15 granular `Permission` variants.
- **Encrypted Credential Vault & Audit Logs:** `credentials` + `credential_versions` encrypted via `laravel::crypt`, versioned rotation, revocation, `VaultSecret` redaction, zero plaintext HTTP exposure, and immutable tenant-scoped `audit_logs`.
- **Inertia/React Shell:** Dark/light theme toggle, `en-US` & `pt-BR` localization, RBAC-aware navigation, Auth/MFA/Dashboard/Organizations/Credentials/Audit Logs pages.
- **M1 Gate:** Cross-tenant isolation proven by negative tests (`tests/tenant_isolation.rs`, `tests/auth_and_mfa.rs`, `tests/credential_vault.rs`).

## Latest Verified Gate Results (2026-12-12)

| Gate | Command | Result |
|---|---|---|
| Rust format | `cargo fmt --check` | Pass |
| Rust clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Pass (0 warnings) |
| Rust tests | `cargo test --workspace --locked --offline` | **24 passed, 0 failed** (5 unit + 19 integration/security/workflow/package) |
| Migrations | `cargo run --locked --offline -- migrate --force` | **8/8 applied** on PostgreSQL 17 (`000000`–`000007`) |
| Security audit | `cargo audit --no-fetch` | Pass (0 vulnerabilities / 422 deps) |
| License/ban audit | `cargo deny --offline --target x86_64-pc-windows-msvc check licenses bans sources` | Pass (`bans ok, licenses ok, sources ok`) |
| Frontend | `npm run types:check && npm run check && npm run build` | Pass (19 TS/TSX files, built in 393ms) |

## Session Handoff (Persistent Context)

- **Last completed task:** `SPEC-001` (`T-101`–`T-108`) — M1 Gate passed.
- **Next eligible task:** Begin **M2 — Automation Runtime** by creating `specs/002-automation-runtime/{spec.md,plan.md,data-model.md,tasks.md}` covering:
  1. Versioned JSON Schema DAG definitions (`workflows`, immutable `workflow_versions`, `workflow_executions`, `node_executions`).
  2. Strict DAG validator (unique IDs, valid ports, cycle rejection, complexity limits, credential reference validation).
  3. Typed `NodeRegistry` + `AutomationNode` trait + bounded safe `ExpressionEngine` (ADR-006).
  4. Native durable workflow `ExecuteAutomation` with `Manual Trigger`, `Set Fields`, `IF`, and DNS-pinned SSRF-safe `HTTP Request`.
  5. Execution history, retries, timeouts, deterministic `current_step().key()` idempotency, and worker-interruption recovery test (M2 Gate).
- **Known Environment Notes / Blockers:**
  - Remote GitHub repo creation via `gh` requires the owner to run `gh auth login -h github.com` (cached keyring token for `mzet97` is invalid) and `gh repo create mzet97/laravel-rust-automation --public --source=. --remote=origin --push`.
  - Windows host `schannel` rejects `github.com`/`crates.io` TLS roots (`SEC_E_UNTRUSTED_ROOT`); Cargo builds cleanly offline with `--offline`.
  - `Laravel_Rust_SaaS_Kit` remained read-only and untouched.
