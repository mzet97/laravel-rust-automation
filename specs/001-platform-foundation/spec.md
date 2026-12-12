# SPEC-001: M1 — Platform Foundation

- **Status:** VERIFIED
- **Milestone:** M1
- **Updated:** 2026-12-12

## 1. Objective & Scope

Build the secure, multi-tenant platform foundation for **Laravel Rust Automation** so every workflow, credential, trigger, and studio view in M2+ operates inside verified authentication, mandatory TOTP MFA, organization isolation, typed RBAC, encrypted secret storage, and immutable audit logging.

### In Scope
- Native Laravel Rust session authentication: registration, login, logout, password reset (anti-enumeration), email verification (`MustVerifyEmail`).
- Mandatory TOTP MFA enrollment & challenge for interactive standalone accounts: encrypted TOTP secrets (`laravel::crypt`), atomic replay protection (`mfa_last_step`), hashed one-time recovery codes, per-IP and per-account rate limiting, `session.regenerate()` after MFA completion, `Cache-Control: no-store, private`.
- Multi-tenant organizations: `organizations`, `organization_members`, hashed expiring `organization_invitations`, organization switcher, transactional last-owner invariant, fail-closed `TenantContext`.
- Typed RBAC (`Role`: `Owner`, `Administrator`, `Developer`, `Operator`, `Viewer`; granular `Permission`: `workflows.*`, `executions.*`, `credentials.*`, `integrations.manage`, `members.manage`, `audit.read`).
- Encrypted Credential Vault foundation: `credentials` + `credential_versions`, authenticated encryption (`laravel::crypt`), key version tracking, secret rotation, redaction, never returning decrypted secrets to the browser.
- Audit log foundation: tenant-scoped `audit_logs` capturing auth/MFA, membership/role changes, and credential create/rotate/delete events (without logging secret values).
- Application shell in Inertia + React + TypeScript (strict) + Tailwind CSS: dark & light mode toggle, initial i18n (`en-US` and `pt-BR`), pages for Login, Register, MFA Setup/Recovery/Challenge, Dashboard, Organizations/Members, Credentials, and Audit Logs.
- Negative cross-tenant isolation test suite (M1 Gate).

### Out of Scope
- Workflow definitions, DAG validation, `ExecuteAutomation` runtime, and SSRF-safe HTTP Request node (M2).
- React Flow visual editor (M3).
- Webhooks, schedules, OAuth2 credential refresh flows, and external connectors (M4–M5).

## 2. Actors
- **Guest**: Registers an account, logs in, resets password.
- **Authenticated User (MFA Pending)**: Must enroll or pass TOTP MFA before accessing any workspace route.
- **Organization Owner / Administrator / Developer / Operator / Viewer**: Accesses organization resources strictly according to typed RBAC permissions.

## 3. Requirements

### Functional Requirements
- `FR-101`: Users can register, sign in, verify email, reset password, and sign out using native `laravel::auth`.
- `FR-102`: Standalone human logins require TOTP MFA enrollment (first login) or TOTP/recovery-code verification (subsequent logins) before accessing protected routes.
- `FR-103`: Users can create organizations, switch active organization in session, invite members via hashed expiring tokens, accept invitations, update roles, and remove members (preserving the last-owner invariant).
- `FR-104`: Typed RBAC enforces all 5 roles (`owner`, `administrator`, `developer`, `operator`, `viewer`) and 15 granular permissions (`workflows.*`, `executions.*`, `credentials.*`, `integrations.manage`, `members.manage`, `audit.read`).
- `FR-105`: Authorized members (`credentials.create` / `credentials.rotate` / `credentials.delete`) can store, rotate, list metadata for, and delete encrypted credentials in the organization vault without ever receiving decrypted secrets back over HTTP.
- `FR-106`: Security-sensitive mutations emit immutable `audit_logs` entries readable only by members with `audit.read`.
- `FR-107`: Inertia/React UI provides dark/light theme support and `en-US` / `pt-BR` localization.

### Non-Functional Requirements
- `NFR-101`: All queries for tenant-owned resources include `organization_id` filters backed by composite indexes.
- `NFR-102`: All Rust/frontend CI gates pass (`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `cargo audit`, `cargo deny`, `npm run types:check`, `npm run check`, `npm run build`).

### Security Requirements
- `SEC-101`: MFA codes cannot be replayed (`mfa_last_step` monotonic atomic update) and recovery codes are SHA-256 hashed and consumed atomically once.
- `SEC-102`: Sessions regenerate on login/MFA completion (`session.regenerate()`); auth/MFA/credential endpoints emit `Cache-Control: no-store, private` and security headers (`X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`).
- `SEC-103`: `TenantContext` never trusts a client-supplied `organization_id` alone; write operations fail closed (`403`) if session org membership was revoked; cross-tenant resource lookups return `404` rather than leaking existence.
- `SEC-104`: Credential secrets are encrypted via `laravel::crypt::encrypt_string`, tagged with `key_version`, redacted in logs/errors, and never serialized to Inertia props or JSON APIs.
- `SEC-105`: Unknown roles or permission strings fail closed (`None` / denied).

## 4. Acceptance Criteria
- `AC-101`: Registration → MFA enrollment → recovery codes → logout → login → MFA challenge → Dashboard succeeds end-to-end; bypassing MFA to `/dashboard` redirects to `/mfa/setup` or `/mfa/challenge`.
- `AC-102`: Replaying a previously accepted TOTP code or recovery code is rejected (`422`).
- `AC-103`: User B in Org B receives `404` when attempting to read, rotate, or delete Org A's credentials, view Org A's members/audit logs, or switch into Org A.
- `AC-104`: `Viewer` and `Operator` roles receive `403` when attempting to create/rotate/delete credentials, manage members, or view restricted audit logs; `Developer` cannot manage members or read audit logs.
- `AC-105`: Encrypted credential payload in DB differs from plaintext, decrypts via vault service inside backend, and HTTP responses never contain the plaintext secret.
- `AC-106`: Attempting to demote or remove the last `Owner` of an organization is rejected atomically.
