# Technical Plan — SPEC-001: M1 Platform Foundation

## 1. Constitutional Alignment
- **Rust First (I) & Laravel Rust First (II):** Uses `laravel::auth`, `laravel::crypt`, `laravel::db`, `laravel::model`, `laravel::validation`, `laravel::http::middleware::Throttle`, and Inertia. Only adds `totp-rs = "=6.0.0"`, `sha2`, `hex`, `base64`, `hmac`, `subtle` (all MIT/Apache-2.0, already audited & cached locally) for RFC 6238 TOTP and constant-time hashing.
- **Secure by Default (IV) & Tenant Isolation (VI):** Mandatory MFA middleware (`require_mfa`), security headers middleware (`security_headers`), fail-closed `TenantContext`, exhaustive typed `Role`/`Permission` enums, encrypted credential vault, and negative cross-tenant tests.
- **No Overengineering (XI):** Direct resource-oriented handlers, co-located model/factory files, cohesive `src/support/` (`authorization.rs`, `tenancy.rs`, `mfa.rs`, `vault.rs`) and `src/actions/` (`audit.rs`, `tenancy.rs`).

## 2. External Crate Justification (Constitution Principle II)
| Crate | Requirement | Why `laravel-rust` Doesn't Cover | License | Security / Perf |
|---|---|---|---|---|
| `totp-rs = "=6.0.0"` | RFC 6238 TOTP generation, `otpauth://` URI, constant-time window verify | Framework provides session auth, not TOTP MFA | MIT | Zeroizes secrets (`zeroize` feature); minimal overhead |
| `sha2`, `hex`, `subtle` | SHA-256 hashing & constant-time compare for recovery codes and invitation tokens | `laravel::hash` is bcrypt/Argon2 for interactive passwords; high-entropy tokens use fast SHA-256 lookup | MIT/Apache-2.0, BSD-3-Clause | Standard RustCrypto crates |

## 3. Component Design
- **Migrations (`database/migrations/`):**
  - `0001_01_01_000004_add_mfa_and_locale_to_users.rs` (`mfa_secret_encrypted`, `mfa_enabled`, `mfa_last_step`, `locale`, plus `mfa_recovery_codes` & `password_reset_tokens` tables)
  - `0001_01_01_000005_create_organizations_and_members_tables.rs` (`organizations`, `organization_members`, `organization_invitations`)
  - `0001_01_01_000006_create_credentials_vault_tables.rs` (`credentials`, `credential_versions`)
  - `0001_01_01_000007_create_audit_logs_table.rs` (`audit_logs`)
- **Models (`src/models/`):** `User`, `Organization`, `OrganizationMember`, `OrganizationInvitation`, `Credential`, `CredentialVersion`, `AuditLog`.
- **Support (`src/support/`):**
  - `authorization.rs`: `Role` (`Owner`, `Administrator`, `Developer`, `Operator`, `Viewer`) and `Permission` (15 granular permissions).
  - `tenancy.rs`: `TenantContext` (`for_user`, `active_for_user`, `active_for_write`, `from_session`, `from_session_for_write`, `authorize`, `ensure_initial_organization`).
  - `mfa.rs`: TOTP secret generation, step validation, recovery code generation & SHA-256 hashing.
  - `vault.rs`: Encrypted credential storage, versioning, rotation, and redaction helpers.
- **Middleware (`src/http/middleware/`):** `HandleInertiaRequests` (shares `auth`, `active_tenant`, `permissions`, `locale`), `security_headers`, `require_mfa`, `throttle_mfa`.
- **Handlers (`src/http/handlers/`):**
  - `auth.rs`: register, login, logout, verify email, password reset request/update.
  - `mfa.rs`: setup, store (enroll), challenge, verify.
  - `dashboard.rs`: tenant-scoped overview (counts of members, credentials, recent audit events).
  - `organizations.rs` + `organization_switches.rs` + `organization_members.rs` + `organization_invitations.rs`.
  - `credentials.rs` + `credential_rotations.rs`.
  - `audit_logs.rs`.
  - `preferences.rs` (locale `en-US` / `pt-BR` switcher).
- **Frontend (`resources/js/`):**
  - `i18n/messages.ts` (`en-US`, `pt-BR`) + `layouts/AppLayout.tsx` (dark/light toggle, org switcher, locale switcher, RBAC-aware nav).
  - Pages: `auth/{Login,Register,MfaSetup,MfaRecoveryCodes,MfaChallenge,ForgotPassword,ResetPassword,VerifyEmail}.tsx`, `Dashboard.tsx`, `Organizations/Index.tsx`, `Credentials/Index.tsx`, `AuditLogs/Index.tsx`.

## 4. Verification Strategy
- `tests/auth_and_mfa.rs`: Registration, login, MFA gate enforcement, TOTP replay rejection, recovery code one-time consumption, logout/session regeneration.
- `tests/tenant_isolation.rs`: Mandatory M1 Gate — cross-tenant `404` on credentials, rotation, deletion, member management, org switch, and audit logs; fail-closed revoked-membership write (`403`); last-owner invariant; exhaustive RBAC matrix (`Owner`..`Viewer`).
- `tests/credential_vault.rs`: Encryption at rest verification, versioned rotation, backend decryption, zero plaintext leakage in HTTP/Inertia responses and audit logs.
