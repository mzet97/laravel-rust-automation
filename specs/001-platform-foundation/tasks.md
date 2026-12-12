# Tasks — SPEC-001: M1 Platform Foundation

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-101 | Add M1 crates (`totp-rs`, `sha2`, `hex`, `subtle`) and migrations `000004`–`000007` | `FR-101`–`FR-106`, `NFR-101` | DONE | `Cargo.toml`, `database/migrations/000004`–`000007` |
| T-102 | Implement models (`User` MFA, `Organization`, `OrganizationMember`, `OrganizationInvitation`, `Credential`, `CredentialVersion`, `AuditLog`) | `FR-101`–`FR-106` | DONE | `src/models/` |
| T-103 | Implement `src/support/` (`authorization.rs`, `tenancy.rs`, `mfa.rs`, `vault.rs`) and `src/actions/` (`audit.rs`, `tenancy.rs`) | `FR-102`–`FR-106`, `SEC-101`–`SEC-105` | DONE | `src/support/`, `src/actions/` (5/5 unit tests) |
| T-104 | Implement middleware (`require_mfa`, `throttle_mfa`, `security_headers`, `HandleInertiaRequests`) & wire `src/app.rs` | `SEC-102`, `SEC-103` | DONE | `src/http/middleware/`, `src/app.rs` |
| T-105 | Implement Auth & Mandatory MFA handlers + routes (`auth.rs`, `mfa.rs`) | `FR-101`, `FR-102`, `AC-101`, `AC-102` | DONE | `tests/auth_and_mfa.rs` (2/2 passed) |
| T-106 | Implement Organizations, Members, Invitations, Credentials Vault, Audit Logs, Dashboard & Preferences handlers | `FR-103`–`FR-107`, `AC-103`–`AC-106` | DONE | `tests/tenant_isolation.rs` (3/3), `tests/credential_vault.rs` (1/1) |
| T-107 | Build Inertia/React M1 UI shell (dark/light, `en-US`/`pt-BR`, Auth, MFA, Dashboard, Organizations, Credentials, Audit Logs) | `FR-107`, `NFR-102` | DONE | `npm run types:check && npm run check && npm run build` (19 TS/TSX files) |
| T-108 | Write & pass M1 test suites (`auth_and_mfa`, `tenant_isolation`, `credential_vault`) & full quality gates | `AC-101`–`AC-106`, `NFR-102` | DONE | `specs/001-platform-foundation/verification.md` |
