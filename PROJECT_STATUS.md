# Project Status — Laravel Rust Automation

- **Updated:** 2026-12-12
- **Current Milestone:** **M0 — Research & SDD Foundation (VERIFIED)** → Next eligible milestone: **M1 — Platform Foundation**
- **License:** 100% Open Source — OSI-approved **MIT License** ([LICENSE](LICENSE), [ADR-005](docs/decisions/adr-005-mit-license-and-dependencies.md))
- **Toolchain & Framework:** `laravel-rust 0.3.0` (`edition = "2024"`), `rustc 1.100.1`, `Laravel CLI 0.5.2`, Node `24.22.1`, PostgreSQL `17`, Redis `7`

## Completed & Verified Milestones

### M0 — Research & SDD Foundation (`SPEC-000` — VERIFIED)
- **Constitution & Governance:** 12-principle Constitution (`.specify/memory/constitution.md`), 4 SDD templates (`.specify/templates/`), `AGENTS.md`, `LICENSE` (MIT), `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `ROADMAP.md`, `CHANGELOG.md`.
- **Architecture & Security Baseline:** `docs/architecture/framework-capability-matrix.md`, `ADR-001`–`ADR-006` (`docs/decisions/`), formal STRIDE + OWASP Threat Model (`docs/security/threat-model.md`).
- **Application Skeleton (`laravel-rust 0.3.0`):** `src/app.rs`, `src/config/`, `src/models/user.rs`, `src/routes/`, `src/http/`, `src/console/mod.rs` (`workflow:recover` & `workflow:prune`), 4 forward-only migrations (`users`, `sessions`, `cache`, `jobs`, `workflow_*`), Inertia + React 19 + TypeScript 7 (strict) + Tailwind 4 + Vite Plus frontend.
- **Technical Proofs:**
  - `tests/workflow_proof.rs` (**8/8 passed**): dynamic step IDs, branching, sleep/replay, retries + deterministic `current_step().key()` idempotency keys + `fatal`, waits/resumes/timeouts/cancellation, `inbox_for`, `task::try_join!` parallelism, `queue::batch` fan-out/fan-in with `.claim()`, `laravel::context` tenant propagation & `.unique()`, and real PostgreSQL `WORKFLOW_STORE=database` persistence in `workflow_runs` & `workflow_steps`.
  - `tests/package_provider_proof.rs` (**2/2 passed**): `ServiceProvider` config/singleton/route/workflow registration + host override & boot invariant validation.
  - `tests/health_and_api.rs` (**3/3 passed**): Inertia `Welcome`, `/up`, `/health/live`, `/health/ready` (PostgreSQL 17), `/api/version`, JSON 404 fallback.
- **Infra & CI:** `compose.yaml` (PostgreSQL 17 on `5439`, Redis 7 on `6380`, Mailpit on `1026`/`8026`), multi-stage non-root `Dockerfile`, `deny.toml`, `.github/workflows/ci.yml`.

## Latest Verified Gate Results (2026-12-12)

| Gate | Command | Result |
|---|---|---|
| Rust format | `cargo fmt --check` | Pass |
| Rust clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Pass (0 warnings) |
| Rust tests | `cargo test --workspace --locked --offline` | **13 passed, 0 failed** |
| Migrations | `cargo run --locked --offline -- migrate --force` | **4/4 applied** on PostgreSQL 17 |
| Security audit | `cargo audit --no-fetch` | Pass (0 vulnerabilities / 419 deps) |
| License/ban audit | `cargo deny --offline --target x86_64-pc-windows-msvc check licenses bans sources` | Pass (`bans ok, licenses ok, sources ok`) |
| Frontend | `npm run types:check && npm run check && npm run build` | Pass |

## Session Handoff (Persistent Context)

- **Last completed task:** `SPEC-000` (`T-001`–`T-007`) — M0 Gate passed.
- **Next eligible task:** Begin **M1 — Platform Foundation** by creating `specs/001-platform-foundation/{spec.md,plan.md,data-model.md,tasks.md}` covering:
  1. Registration, login, email verification (`MustVerifyEmail` + `#[laravel::auth::page(verify_email)]`), password reset, mandatory TOTP MFA (`totp-rs`) + hashed recovery codes + `session.regenerate()`.
  2. Organizations, memberships, hashed expiring invitations, fail-closed `TenantContext`.
  3. Typed RBAC (`Owner`, `Administrator`, `Developer`, `Operator`, `Viewer` + granular permissions `workflows.*`, `executions.*`, `credentials.*`, `integrations.manage`, `members.manage`, `audit.read`).
  4. Encrypted Credential Vault foundation (`laravel::crypt` / key versioning, zero decrypted secret return to browser).
  5. Audit log foundation + Inertia dark/light shell (`en-US`, `pt-BR`).
  6. Negative cross-tenant isolation test suite (M1 Gate).
- **Known Environment Notes / Blockers:**
  - Local Windows host `schannel` rejects GitHub/crates.io TLS roots (`SEC_E_UNTRUSTED_ROOT`); cached Cargo crates build offline cleanly (`--offline`). Adding new Rust crates (e.g. `totp-rs` for M1 — already cached locally in Cargo cache from `Laravel_Rust_SaaS_Kit`!) works offline as long as pinned to cached versions, or online once host root CA store is fixed.
  - `Laravel_Rust_SaaS_Kit` was inspected read-only and NOT modified.
