# Project Status — Laravel Rust Automation

- **Updated:** 2026-12-12
- **Current Milestone:** **M2 — Automation Runtime (VERIFIED)** → Next eligible milestone: **M3 — Automation Studio**
- **License:** 100% Open Source — OSI-approved **MIT License** ([LICENSE](LICENSE), [ADR-005](docs/decisions/adr-005-mit-license-and-dependencies.md))
- **Toolchain & Framework:** `laravel-rust 0.3.0` (`edition = "2024"`), `rustc 1.100.1`, `Laravel CLI 0.5.2`, Node `24.22.1`, PostgreSQL `17`, Redis `7`

## Completed & Verified Milestones

### M0 — Research & SDD Foundation (`SPEC-000` — VERIFIED)
- Constitution (12 Principles), SDD templates, `ADR-001`–`ADR-006`, STRIDE Threat Model, `framework-capability-matrix.md`, Docker Compose, non-root `Dockerfile`, `deny.toml`, CI workflow, and automated proofs for `laravel-rust 0.3.0` dynamic durable workflows (`tests/workflow_proof.rs`, 8/8) and `ServiceProvider` packages (`tests/package_provider_proof.rs`, 2/2).

### M1 — Platform Foundation (`SPEC-001` — VERIFIED)
- Native session auth, email verification, password reset, **mandatory TOTP MFA** (`totp-rs 6.0.0`, atomic `mfa_last_step`, hashed recovery codes, IP + account throttling, `session.regenerate()`), multi-tenant **Organizations** + fail-closed `TenantContext`, exhaustive **Typed RBAC** (5 roles, 15 permissions), **Encrypted Credential Vault** (`laravel::crypt`, versioned rotation, redaction), immutable `audit_logs`, and dark/light `en-US`/`pt-BR` Inertia shell.

### M2 — Automation Runtime (`SPEC-002` — VERIFIED)
- **Declarative DAG & Immutable Versions:** `workflows`, `workflow_versions` (SHA-256 canonical JSON), `workflow_executions`, `node_executions` (migration `000008`), plus `workflow-definition.v1.schema.json`.
- **DAG Validator & Bounded Expression Engine:** Deterministic Kahn's topological sort, cycle rejection, complexity limits (`100` nodes / `250` edges), port & expression validation, cross-tenant credential check, zero-eval `{{ ... }}` expression AST (4 KiB / depth 16 / 512 ops / 64 KiB output; `credentials.*` blocked).
- **SSRF-Safe HTTP & Built-In Node Catalog:** DNS-pinned + `.no_proxy()` outbound guard (`src/automation/security/ssrf.rs`), `NodeRegistry`, `/api/v1/nodes`, and 5 built-in nodes (`trigger.manual`, `data.set_fields`, `data.json_transform`, `logic.if`, `network.http_request`).
- **Durable `ExecuteAutomation`:** Native `#[workflow(name = "automation.execute")]` with immutable version pinning, deterministic replay, retries/backoff/timeouts, `workflow::current_step().key()` `Idempotency-Key`, branch skipping, and PostgreSQL checkpoint/recovery (`tests/automation_runtime.rs`, 4/4 passed).
- **Workflows & Executions UI:** Draft editor, publish/version history, manual execution, and execution node timeline/cancellation views.

## Latest Verified Gate Results (2026-12-12)

| Gate | Command | Result |
|---|---|---|
| Rust format | `cargo fmt --check` | Pass |
| Rust clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Pass (0 warnings) |
| Rust tests | `cargo test --workspace --locked --offline` | **32 passed, 0 failed** (9 unit + 23 integration/security/runtime/workflow/package) |
| Migrations | `cargo run --locked --offline -- migrate --force` | **9/9 applied** on PostgreSQL 17 (`000000`–`000008`) |
| Security audit | `cargo audit --no-fetch` | Pass (0 vulnerabilities / 422 deps) |
| License/ban audit | `cargo deny --offline --target x86_64-pc-windows-msvc check licenses bans sources` | Pass (`bans ok, licenses ok, sources ok`) |
| Frontend | `npm run types:check && npm run check && npm run build` | Pass (23 TS/TSX files, built in 474ms) |

## Session Handoff (Persistent Context)

- **Last completed task:** `SPEC-002` (`T-201`–`T-208`) — M2 Gate passed.
- **Next eligible task:** Begin **M3 — Automation Studio** by creating `specs/003-automation-studio/{spec.md,plan.md,tasks.md}` covering:
  1. Install `@xyflow/react` + Playwright (`@playwright/test`) in frontend.
  2. Visual Automation Studio canvas (drag-and-drop node catalog, custom nodes/edges, minimap, zoom/pan, undo/redo, keyboard shortcuts, auto-layout, validation status bar).
  3. Schema-driven node configuration panel, expression editor, organization credential picker, save/publish/execute controls, version history, and JSON import/export (draft-only import, secret-free export, credential remapping).
  4. Visual execution timeline & per-node input/output inspector + initial workflow templates.
  5. Automated Playwright E2E test verifying the 26-step Mandatory MVP Scenario (M3 Gate).
- **Known Environment Notes:**
  - Local Windows host `schannel` rejects `github.com`/`crates.io` TLS roots (`SEC_E_UNTRUSTED_ROOT`); Cargo builds cleanly offline (`--offline`); `npm` connects directly to registry.npmjs.org.
  - Remote GitHub repo `https://github.com/mzet97/laravel-rust-automation` is created; push from host terminal with `git push -u origin main`.
  - `Laravel_Rust_SaaS_Kit` remained read-only and untouched.
