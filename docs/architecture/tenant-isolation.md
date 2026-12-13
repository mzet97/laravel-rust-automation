# Security Architecture: Credential Vault & Tenant Isolation

## Tenant Isolation (`Constitution VI`)
1. **Never Trust Client Tenant IDs**: Every authenticated web/API request resolves `TenantContext` from the signed server session (`active_organization_id`) and re-verifies active membership in `organization_members` (fail-closed `403` on revoked membership).
2. **404 Over 403 for Cross-Tenant Probes**: Workflows, executions, credentials, approvals, and sub-workflows filter strictly by `organization_id = ctx.organization.id` and return `404 Not Found` on cross-tenant IDs to prevent existence disclosure.
3. **Async & Trigger Propagation**: `organization_id` is explicitly carried into `ExecuteAutomation` payloads, `workflow_attributes`, `domain_event_subscriptions`, `human_approvals`, and `agent_memory_entries`.
4. **Negative Tests**: Proven by `tests/tenant_isolation.rs`, `tests/automation_runtime.rs`, `tests/triggers_and_advanced_execution.rs`, and `tests/ai_automation.rs`.

## Credential Vault (`SEC-104`)
- Secrets are encrypted at rest with authenticated encryption (`laravel::crypt::encrypt_string`, supporting key rotation via `APP_PREVIOUS_KEYS`) and stored in `credential_versions`.
- `VaultSecret` and `OAuth2TokenBundle` redact `Debug` output (`[REDACTED]`).
- Browser/Inertia responses, workflow exports (`GET /workflows/{id}/export`), n8n imports, and execution outputs NEVER include decrypted secrets or foreign credential IDs.
- Decryption occurs strictly server-side inside node executors scoped to `ctx.organization_id`.

## Outbound Network & Code Execution Defense-in-Depth
- **SSRF Guard (`src/automation/security/ssrf.rs`)**: DNS-pinned `reqwest` client with `.no_proxy()` and `Policy::none()` redirects; denies loopback, RFC1918, ULA, CGNAT, `169.254.169.254`, and IPv4-mapped IPv6 addresses unless explicitly allowed via `AUTOMATION_HTTP_ALLOWLIST`.
- **Database Connectors**: `db.postgres_query` rejects non-`SELECT`/multi-statement SQL, sets `default_transaction_read_only = on`, caps rows at 200, and explicitly blocks the platform's own internal database. `db.redis_command` allows only `GET`/`SET`/`DEL`/`EXPIRE`/`EXISTS`/`TTL`.
- **WASM Sandbox (`ADR-007`)**: Zero host imports, CPU fuel cap, bounded linear memory (max 256 KiB), bounded stack.
- **AI Guardrails (`ADR-008`)**: Strict `allowed_tools` allowlist, iteration & token caps, human-approval gating, untrusted-data delimiters, and draft-only AI workflow generation.
