# Framework Capability Matrix — Laravel Rust Automation

- **Framework:** `laravel-rust 0.3.0` (`edition = "2024"`, minimum Rust `1.99`, verified on `rustc 1.100.1`)
- **CLI:** `Laravel CLI 0.5.2`
- **Updated:** 2026-12-12
- **Verification Standard:** Per Constitution Principle XII, a capability is marked `VERIFIED` **only** after automated tests in this repository compile and pass against `laravel-rust 0.3.0`.

## Classification Legend

| Status | Meaning |
|---|---|
| `VERIFIED` | Tested and proven in this repository against `laravel-rust 0.3.0`. |
| `IMPLEMENTED` | Wired in application code, pending full end-to-end verification. |
| `PLANNED` | Documented in `laravel-rust 0.3.0` crate docs and scheduled for upcoming milestone. |
| `OPTIONAL` | Supported via Cargo feature or optional infrastructure. |
| `BLOCKED_BY_FRAMEWORK` | Not natively supported by `laravel-rust 0.3.0`; requires ADR + minimal extension. |
| `NOT_APPLICABLE` | Outside scope or explicitly replaced per ADR. |

## Core Framework Capabilities

| Capability | `laravel-rust 0.3.0` API / Feature | Status | Evidence / Notes |
|---|---|---|---|
| Application bootstrap | `Application::configure()` | `VERIFIED` | `src/app.rs`, `tests/health_and_api.rs` |
| Service container & DI | `Inject<T>`, `Registrar`, `Container` | `VERIFIED` | `tests/package_provider_proof.rs` |
| Service providers & packages | `ServiceProvider` (`config`, `register`, `boot`) | `VERIFIED` | `tests/package_provider_proof.rs`; note: packages cannot register auth guards (`with_auth` belongs to host app — ideal for Embedded Mode) |
| Routing (Web, API, Channels, Health) | `Router`, `.web()`, `.api()`, `.channels()`, `.health("/up")` | `VERIFIED` | `src/routes/`, `tests/health_and_api.rs` |
| Middleware & CSRF (`TokenMismatch`) | `middleware.web`, `TokenMismatch` (`403` + `X-CSRF-Error`) | `IMPLEMENTED` | `src/app.rs` (`0.3.0` breaking change applied) |
| Database & forward-only migrations | `laravel::db::migrations!(fn migrations = ...)`, `&mut Transaction<'_>`, `database-postgres` | `VERIFIED` | `database/migrations/`, verified against PostgreSQL 17 |
| ORM, Models & Factories | `#[model]`, `#[factory(T)]`, typed queries | `IMPLEMENTED` | `src/models/user.rs` |
| Inertia + React + TS + Tailwind | `inertia` default feature, `vite-plus`, `@inertiajs/react` | `VERIFIED` | `resources/js/`, `npm run build` + `tests/health_and_api.rs` |
| Authentication (session/request) | `auth.session::<model::Users<User>>()` + `MustVerifyEmail` + `Passwords<User>` | `VERIFIED` | `src/http/handlers/auth.rs`, `tests/auth_and_mfa.rs` |
| Authorization (Policies & Gates) | Exhaustive typed RBAC (`Role` / `Permission`) + `TenantContext::authorize` | `VERIFIED` | `src/support/authorization.rs`, `tests/tenant_isolation.rs` |
| Encryption (`APP_KEY`) | `laravel::crypt::encrypt_string` / `decrypt_string` | `VERIFIED` | `src/support/vault.rs`, `tests/credential_vault.rs` |
| Queues & Job Batches | `laravel::queue`, `queue::tables!()`, `queue::batch` | `VERIFIED` | `tests/workflow_proof.rs` |
| Scheduler | `#[schedule::tasks]`, `workflow:recover`, `workflow:prune` | `IMPLEMENTED` | `src/console/mod.rs` |
| Redis | `redis` Cargo feature | `OPTIONAL` | Enabled in `Cargo.toml`; Redis 7 in `compose.yaml` |
| OpenTelemetry & Tracing | `opentelemetry` Cargo feature, `tracing` | `OPTIONAL` | Enabled in `Cargo.toml`; disabled by default in local dev |
| HTTP Client | `laravel::http::client::Client` + `configure_transport` (`.no_proxy()`, DNS pinning, no redirects) | `VERIFIED` | `src/automation/security/ssrf.rs`, `src/automation/runtime/nodes.rs`, `tests/automation_runtime.rs` |
| File Storage (Local & S3) | `laravel::storage`, optional `s3` feature | `OPTIONAL` | Local disk default; S3 optional in later milestones |
| Rate Limiting & Validation | `#[laravel::input]`, `Valid<T>`, `Throttle` (IP + account buckets) | `VERIFIED` | `src/http/middleware/mod.rs`, `src/routes/web.rs`, `tests/auth_and_mfa.rs` |

## Durable Workflows Deep Audit (`laravel::workflow` in `0.3.0`)

Required M0 verification for dynamic workflow interpretation (`ExecuteAutomation`):

| Dynamic Workflow Capability | Native Support in `laravel-rust 0.3.0` | Status | Notes / Limitations |
|---|---|---|---|
| Dynamic string step IDs | `run.step(format!(...), future)` | `VERIFIED` | `tests/workflow_proof.rs` — dynamic node/branch/iteration keys work natively |
| Step result persistence & replay | Recorded in `workflow_steps` (or memory store in tests) | `VERIFIED` | `tests/workflow_proof.rs` — replayed steps execute once (`tries == 1`) |
| Step retries, backoff & timeouts | `.tries(n).backoff([...]).timeout(span)` + `workflow::fatal` + `workflow::retry_after` | `VERIFIED` | `tests/workflow_proof.rs` |
| Deterministic step idempotency keys | `workflow::current_step().key()` (`run_id` + step name) & `.attempt()` | `VERIFIED` | `tests/workflow_proof.rs` — stable across retries |
| Deduplicated workflow start | `.start().unique(key)` (`Started::New` / `Started::Existing`) | `VERIFIED` | `tests/workflow_proof.rs` |
| Durable sleeps | `run.sleep(span)` / `run.sleep_until(ts)` | `VERIFIED` | `tests/workflow_proof.rs` |
| Durable waits & external resumes | `run.wait_for::<T>(token).timeout(span)` + `workflow::resume` + `.claim(token)` | `VERIFIED` | `tests/workflow_proof.rs` |
| Multi-message inbox | `run.inbox_for::<T>(token)` (max 1,000 reads per inbox) | `VERIFIED` | `tests/workflow_proof.rs` — note 1,000-read cap documented in ADR-003 |
| Single-worker parallel steps | `laravel::task::try_join!(run.step(...), ...)` | `VERIFIED` | `tests/workflow_proof.rs` |
| Distributed fan-out / fan-in | `queue::batch(jobs).finally(callback)` + `.claim(token)` + `run.wait_for` | `VERIFIED` | `tests/workflow_proof.rs` |
| Cancellation | `workflow::cancel(run_id).reason(...)` | `VERIFIED` | `tests/workflow_proof.rs` — running step finishes, subsequent steps do not start |
| Worker crash / restart recovery | Database store (`workflow_runs`/`workflow_steps` checkpoint + replay advance) | `VERIFIED` | `tests/automation_runtime.rs::end_to_end_http_retry_idempotency_branching_and_postgres_recovery` (real PostgreSQL 17 `WORKFLOW_STORE=database`) |
| Context propagation (Tenant ID) | `laravel::context` captured on `start()` and restored on every advance | `VERIFIED` | `tests/workflow_proof.rs` |
| Workflow versioning for dynamic DAGs | Immutable `workflow_versions` bound at `ExecuteAutomation` start; loaded inside recorded step `load:definition` | `VERIFIED` | `src/workflows/execute_automation.rs`, `tests/automation_runtime.rs` (ADR-003) |
| External package workflow registration | `#[workflow]` uses `inventory` registration; packages can export `#[workflow]` types + `ServiceProvider` | `VERIFIED` | `tests/package_provider_proof.rs` |
| Untrusted user code sandboxing | Not built into framework | `NOT_APPLICABLE` | Deferred to M8 (Wasmtime Component Model + OS isolation) |
