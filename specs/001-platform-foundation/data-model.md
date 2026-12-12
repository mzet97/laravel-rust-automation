# Data Model — SPEC-001: M1 Platform Foundation

All migrations are forward-only in PostgreSQL (`&mut laravel::db::Transaction<'_>`). Every tenant-owned table enforces a non-null `organization_id` foreign key and composite indexes starting with `organization_id`.

## Entity Overview

```mermaid
erDiagram
    users ||--o{ mfa_recovery_codes : has
    users ||--o{ organization_members : joins
    organizations ||--o{ organization_members : has
    organizations ||--o{ organization_invitations : issues
    organizations ||--o{ credentials : owns
    credentials ||--o{ credential_versions : versions
    organizations ||--o{ audit_logs : records
```

## Tables

1. **`users` (extended in `000004`)**:
   - Adds `mfa_secret_encrypted TEXT NULL`, `mfa_enabled BOOLEAN NOT NULL DEFAULT FALSE`, `mfa_last_step BIGINT NULL`, `locale VARCHAR(16) NOT NULL DEFAULT 'en-US'`.
2. **`mfa_recovery_codes` (`000004`)**:
   - `id`, `user_id` (FK -> `users.id` ON DELETE CASCADE), `code_hash VARCHAR(64)` (SHA-256 hex), `used_at TIMESTAMP NULL`, `created_at`, `updated_at`. Index `(user_id, used_at)`.
3. **`password_reset_tokens` (`000004`)**:
   - `email` (PK), `token`, `created_at`.
4. **`organizations` (`000005`)**:
   - `id`, `name`, `slug` (UNIQUE), `created_by_user_id` (FK -> `users.id`), `timestamps`.
5. **`organization_members` (`000005`)**:
   - `id`, `organization_id` (FK -> `organizations.id` ON DELETE CASCADE), `user_id` (FK -> `users.id` ON DELETE CASCADE), `role VARCHAR(32)` (`owner`, `administrator`, `developer`, `operator`, `viewer`), `timestamps`. Unique `(organization_id, user_id)`, index `(user_id, organization_id)`.
6. **`organization_invitations` (`000005`)**:
   - `id`, `organization_id` (FK -> `organizations.id` ON DELETE CASCADE), `email`, `role VARCHAR(32)`, `token_hash VARCHAR(64)` (UNIQUE), `invited_by_user_id` (FK -> `users.id`), `expires_at TIMESTAMP`, `accepted_at TIMESTAMP NULL`, `timestamps`. Index `(organization_id, email)`.
7. **`credentials` (`000006`)**:
   - `id`, `organization_id` (FK -> `organizations.id` ON DELETE CASCADE), `name`, `credential_type VARCHAR(64)` (`api_key`, `basic_auth`, `bearer_token`, `oauth2`, `database`, `custom_secret`), `current_version INTEGER NOT NULL DEFAULT 1`, `created_by_user_id` (FK -> `users.id`), `revoked_at TIMESTAMP NULL`, `timestamps`. Unique `(organization_id, name)`.
8. **`credential_versions` (`000006`)**:
   - `id`, `organization_id` (FK -> `organizations.id` ON DELETE CASCADE), `credential_id` (FK -> `credentials.id` ON DELETE CASCADE), `version INTEGER NOT NULL`, `key_version VARCHAR(32) NOT NULL DEFAULT 'v1'`, `encrypted_payload TEXT NOT NULL` (`laravel::crypt`), `created_by_user_id` (FK -> `users.id`), `created_at TIMESTAMP`. Unique `(credential_id, version)`, index `(organization_id, credential_id)`.
9. **`audit_logs` (`000007`)**:
   - `id`, `organization_id BIGINT NULL` (indexed; nullable only for pre-tenant auth events like login/MFA), `actor_user_id BIGINT NULL`, `action VARCHAR(128)`, `target_type VARCHAR(64)`, `target_id BIGINT NULL`, `metadata_json TEXT NULL` (redacted, never secrets), `created_at TIMESTAMP`. Composite index `(organization_id, created_at)`.
