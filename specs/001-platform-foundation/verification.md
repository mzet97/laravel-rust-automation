# Verification Evidence — SPEC-001: M1 Platform Foundation

- **Verified Date:** 2026-12-12
- **Framework:** `laravel-rust 0.3.0` (`edition = "2024"`, `rustc 1.100.1`, PostgreSQL 17)

## Gate Results

| Gate | Command | Exit Code | Result |
|---|---|---|---|
| Rust format | `cargo fmt --check` | `0` | Pass |
| Rust clippy | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | `0` | Pass (0 warnings) |
| Migrations | `cargo run --locked --offline -- migrate --force` | `0` | Pass (8/8 total migrations `000000`–`000007` on PostgreSQL 17) |
| Rust tests | `cargo test --workspace --locked --offline` | `0` | **24 passed, 0 failed** (5 unit + 19 integration/security/workflow/package) |
| Vulnerability audit | `cargo audit --no-fetch` | `0` | Pass (0 vulnerabilities / 422 dependencies) |
| License / ban / source audit | `cargo deny --offline --target x86_64-pc-windows-msvc check licenses bans sources` | `0` | `bans ok, licenses ok, sources ok` |
| Frontend checks & build | `npm run types:check && npm run check && npm run build` | `0` | Pass (19 TS/TSX files, 0 warnings/errors, built in 393ms) |

## Traceability Matrix

| Requirement / AC | Test Case | Evidence |
|---|---|---|
| `FR-101`, `FR-102`, `SEC-102` / `AC-101` | `tests/auth_and_mfa.rs::registration_enforces_mandatory_mfa_and_protects_dashboard` | Pass (MFA gate redirect, `no-store` & security headers, enrollment, recovery codes, dashboard unlock) |
| `SEC-101` / `AC-102` | `tests/auth_and_mfa.rs::totp_replay_is_rejected_and_recovery_codes_are_single_use` | Pass (atomic `mfa_last_step` replay reject, one-time recovery code reuse reject, next-step TOTP pass) |
| `FR-103`, `SEC-103` / `AC-103` | `tests/tenant_isolation.rs::cross_tenant_access_returns_404_and_never_leaks_other_tenant_data` | Pass (cross-tenant 404 on org switch, credential rotate/revoke, member update/remove; zero cross-tenant leakage) |
| `SEC-103` | `tests/tenant_isolation.rs::revoked_membership_fails_closed_on_write_operations` | Pass (`403` on revoked active org write, 0 unintended writes to fallback org) |
| `FR-104`, `SEC-105` / `AC-104`, `AC-106` | `tests/tenant_isolation.rs::rbac_enforces_roles_and_preserves_last_owner_invariant` + unit tests in `src/support/authorization.rs` | Pass (`Viewer` / `Developer` / `Owner` boundaries + last-owner transactional lock) |
| `FR-105`, `FR-106`, `SEC-104` / `AC-105` | `tests/credential_vault.rs::credential_vault_encrypts_at_rest_rotates_and_never_leaks_secrets` | Pass (ciphertext at rest, cross-tenant decrypt `None`, versioned rotation, zero plaintext in HTTP/audit, revocation) |
| `FR-107` / `NFR-102` | `npm run types:check && npm run check && npm run build` | Pass (`en-US` / `pt-BR`, dark/light mode, 19 typed Inertia/React files) |
