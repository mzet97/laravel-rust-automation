# Verification Evidence — SPEC-000: M0 Research & SDD Foundation

- **Verified Date:** 2026-12-12
- **Framework:** `laravel-rust 0.3.0` (`edition = "2024"`, `rustc 1.100.1`, `Laravel CLI 0.5.2`)
- **Database:** PostgreSQL 17 (`postgres:17-alpine` via `compose.yaml`, port `5439`) + Redis 7 + Mailpit

## Gate Results

| Gate | Command | Exit Code | Result |
|---|---|---|---|
| Rust format | `cargo fmt --check` | `0` | Pass |
| Rust clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | `0` | Pass (0 warnings) |
| Rust tests | `cargo test --workspace --locked --offline` | `0` | **13 passed, 0 failed** (3 suites: `health_and_api` 3/3, `package_provider_proof` 2/2, `workflow_proof` 8/8) |
| Migrations | `cargo run --locked --offline -- migrate --force` | `0` | **4/4 migrations ran** on PostgreSQL 17 |
| Routes | `cargo run --locked --offline -- route:list` | `0` | Verified (`/`, `/health/live`, `/health/ready`, `/api/version`, `/_workflow/resume`, `/api/{fallback}`) |
| Vulnerability audit | `cargo audit --no-fetch` | `0` | Pass (1,509 advisories loaded; 0 vulnerabilities across 419 dependencies) |
| License / ban / source audit | `cargo deny --offline --target x86_64-pc-windows-msvc check licenses bans sources` | `0` | `bans ok, licenses ok, sources ok` |
| Frontend typecheck | `npm run types:check` | `0` | Pass (`tsc --noEmit`) |
| Frontend lint/format | `npm run check` | `0` | Pass (9 formatted files, 0 warnings/errors in 4 TS/TSX files) |
| Frontend build | `npm run build` | `0` | Pass (`public/build/manifest.json` + assets built in 280ms) |

## Traceability Matrix

| Requirement / AC | Test Case / Verification | Evidence |
|---|---|---|
| `FR-001` / `AC-001` | `tests/health_and_api.rs` (`welcome_page_renders_with_inertia`, `health_endpoints_report_live_and_ready`, `api_version_returns_package_metadata_and_unknown_api_returns_json_404`) | 3/3 Pass against PostgreSQL 17 |
| `FR-002` / `AC-001` | `cargo run --locked --offline -- migrate --force` + `database_workflow_store_persists_runs_and_steps_in_postgres` | 4/4 migrations applied; rows verified in `workflow_runs` & `workflow_steps` |
| `FR-003` / `AC-002` | `tests/workflow_proof.rs` (8 tests: dynamic steps/branching/sleep/replay, retries/idempotency/fatal, wait/resume/timeout/cancel, inbox, `task::try_join!`, `queue::batch` fan-out/fan-in with `.claim()`, tenant context propagation & `.unique()`, PostgreSQL store persistence) | 8/8 Pass |
| `FR-004` / `AC-003` | `tests/package_provider_proof.rs` (`service_provider_registers_config_services_routes_and_workflows_in_host`, `host_can_override_provider_config_and_boot_check_enforces_invariants`) | 2/2 Pass |
| `NFR-001`, `SEC-001` / `AC-004` | `cargo fmt --check`, `cargo clippy`, `cargo audit --no-fetch`, `cargo deny`, `npm run types:check`, `npm run check`, `npm run build` | All Pass |

## Environmental Notes & Discovered Framework Constraints

1. **Host TLS / Schannel root store**: On this Windows host, `curl`/`git`/`cargo` HTTPS requests using Windows `schannel` hit `SEC_E_UNTRUSTED_ROOT`; `laravel-rust 0.3.0` and all 419 crate dependencies resolved cleanly from the local Cargo cache (`--offline`), and `npm` connected directly. GitHub Actions CI runs online with full advisory DB fetch and all targets.
2. **Real `laravel-rust 0.3.0` findings verified in tests**:
   - `queue::batch` requires the `job_batches` database table (`laravel::queue::tables!()`).
   - `laravel::context` propagates through real `Workflow::start()` (whereas the `app.workflow(...)` unit harness creates an isolated context).
   - `ServiceProvider` packages cannot register auth guards (`with_auth` belongs to the host application), confirming the Embedded Mode boundary (ADR-001).
   - `MustVerifyEmail` enforces registration of a `#[laravel::auth::page(verify_email)]` route at boot time (deferred to M1 auth implementation).
