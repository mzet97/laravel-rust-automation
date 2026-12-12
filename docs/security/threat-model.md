# Threat Model — Laravel Rust Automation

- **Version:** 0.1.0 (M0 Baseline)
- **Updated:** 2026-12-12
- **Methodology:** STRIDE + OWASP Top 10 / OWASP API Security Top 10 / OWASP LLM Top 10

## 1. System Trust Boundaries

```mermaid
flowchart LR
    Internet["Untrusted Internet / Webhooks / Browsers"]
    App["HTTP Server & Inertia/API (Auth + MFA + CSRF + Rate Limit)"]
    Worker["Queue & Workflow Workers (Scoped Execution Context)"]
    Vault["Encrypted Credential Vault"]
    DB["PostgreSQL (Tenant-Isolated Data) & Redis"]
    Ext["External APIs / LLMs / Databases"]

    Internet -->|TB-1: TLS, CSRF, HMAC, Rate Limit| App
    App -->|TB-2: TenantContext + Typed RBAC| DB
    App -->|TB-3: Context-Propagated Jobs| Worker
    Worker -->|TB-4: Least-Privilege Secret Lease| Vault
    Worker -->|TB-5: DNS-Pinned SSRF Guard & Quotas| Ext
```

## 2. Primary Adversary Profiles

1. **Unauthenticated External Attacker**: Targets auth, MFA, webhooks, public API, CSRF, and DoS.
2. **Malicious Authenticated Tenant / User**: Attempts cross-tenant IDOR, privilege escalation, SSRF into internal networks/cloud metadata, resource exhaustion via malicious DAGs/expressions, or credential exfiltration.
3. **Compromised External Integration / Untrusted Data Source**: Returns oversized payloads, malicious redirects, XXE, or **prompt injection** payloads targeting AI Agent nodes (M7).
4. **Supply Chain Compromise**: Malicious Cargo/npm dependencies, leaked secrets in git, or vulnerable base container images.

## 3. STRIDE Threat Analysis & Controls

| ID | STRIDE | Threat Scenario | Target Milestone | Required Mitigation & Verification |
|---|---|---|---|---|
| `SEC-TM-01` | Spoofing | Account takeover / session hijacking / MFA replay | M1 | Native Laravel auth, mandatory TOTP MFA for standalone humans, atomic MFA step replay counter, hashed one-time recovery codes, `session.regenerate()` post-MFA, `SESSION_ENCRYPT=true` in prod, brute-force throttles. |
| `SEC-TM-02` | Spoofing | Forged webhook or replayed callback triggering workflows | M4 | Mandatory/policy-enforced HMAC signature verification, timestamp replay window, idempotency deduplication, per-endpoint rate limiting. |
| `SEC-TM-03` | Tampering | Cross-tenant data access or IDOR via client-supplied `organization_id` | M1–M2 | Fail-closed `TenantContext`, composite `organization_id` queries, `404` over `403` for cross-tenant existence hiding, mandatory negative cross-tenant tests, PostgreSQL RLS (`SET LOCAL`) evaluation. |
| `SEC-TM-04` | Tampering | Mutating a published workflow version while runs are in flight | M2 | Immutable `workflow_versions` rows; `ExecuteAutomation` locks `workflow_version_id` at start; database/app invariants prevent retroactive edits. |
| `SEC-TM-05` | Repudiation | Untracked credential rotation, workflow publication, or member privilege change | M1–M2 | Immutable tenant-scoped `audit_logs` with actor, organization, action, correlation ID, and timestamp; never logging raw secrets. |
| `SEC-TM-06` | Information Disclosure | Secret leakage in workflow JSON exports, execution logs, UI responses, or error traces | M1–M3 | Authenticated encryption (`APP_KEY` / envelope encryption with key versioning), credential references only in DAGs, strict redaction filter on outputs/logs/errors, never returning decrypted secrets to browser. |
| `SEC-TM-07` | Information Disclosure | SSRF / DNS rebinding / IPv4-mapped IPv6 bypass accessing `127.0.0.1`, `169.254.169.254`, or private RFC1918 networks via HTTP Request node | M2 | DNS-pinned outbound connector validating the actual connected socket IP against denylist (loopback, link-local, metadata, private ranges, IPv4-mapped IPv6); redirects disabled by default or re-validated per hop; explicit operator allowlists for self-hosted internal endpoints. |
| `SEC-TM-08` | Denial of Service | Malicious DAGs (cycles, huge fan-out), ReDoS, giant payloads, or runaway loops exhausting workers/DB | M2, M4 | DAG cycle rejection at publish, hard caps on nodes/workflow, concurrent executions/tenant, payload sizes (`LimitBody`), regex backtracking limits, bounded expression AST depth/ops, controlled loop iteration caps, fair scheduling. |
| `SEC-TM-09` | Elevation of Privilege | Low-privilege role (`Viewer`/`Operator`) publishing workflows or reading/using restricted credentials; worker running with admin privileges | M1–M2 | Exhaustive typed `Role`/`Permission` RBAC enforced on every handler and execution boundary; scoped worker execution identities and credential access policies. |
| `SEC-TM-10` | Elevation of Privilege | Prompt injection causing AI Agent to invoke unauthorized tools or exfiltrate secrets | M7 | Treat all LLM/web/integration outputs as untrusted; strict per-agent tool allowlists, iteration/token/time caps, secret-free tool contexts, human-in-the-loop approval for sensitive actions, never auto-activating AI-generated workflows. |
| `SEC-TM-11` | Tampering / EoP | Malicious untrusted user code escaping sandbox | M8 | Out of MVP scope; M8 evaluates Wasmtime Component Model with memory/fuel/epoch limits, deny-by-default FS/network, and OS process isolation for hostile multi-tenancy. |
| `SEC-TM-12` | Supply Chain | Vulnerable or license-incompatible dependencies, committed secrets, root containers | M0, M9 | `cargo-audit`, `cargo-deny` (`deny.toml`), `Gitleaks`, `Trivy`, pinned lockfiles (`Cargo.lock`, `package-lock.json`), non-root multi-stage `Dockerfile`, CycloneDX SBOM & Cosign in M9. |

## 4. Mandatory Security Testing Policy

Every control above must have corresponding negative automated tests before its milestone gate is marked `VERIFIED`.
