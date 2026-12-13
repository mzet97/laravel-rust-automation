# Domain & Data Model

PostgreSQL 17 is the single source of truth for all durable state (`migrations 000000`–`000010`). Redis is never the sole store for critical workflow or credential state.

```mermaid
erDiagram
    users ||--o{ organization_members : "belongs to"
    organizations ||--o{ organization_members : "has"
    organizations ||--o{ credentials : "owns"
    credentials ||--o{ credential_versions : "rotates"
    organizations ||--o{ workflows : "owns"
    workflows ||--o{ workflow_versions : "publishes immutable"
    workflows ||--o{ workflow_executions : "runs"
    workflow_versions ||--o{ workflow_executions : "pins"
    workflow_executions ||--o{ node_executions : "tracks"
    workflows ||--o{ webhook_endpoints : "exposes"
    webhook_endpoints ||--o{ webhook_events : "deduplicates"
    workflows ||--o{ workflow_schedules : "schedules"
    workflows ||--o{ domain_event_subscriptions : "subscribes"
    workflow_executions ||--o{ human_approvals : "pauses for"
    organizations ||--o{ ai_usage_logs : "meters"
    organizations ||--o{ agent_memory_entries : "stores RAG memory"
    organizations ||--o{ audit_logs : "audits"
```

## Tables & Source of Truth
| Area | Tables | Key Invariants |
|---|---|---|
| Identity & MFA | `users`, `sessions`, `mfa_recovery_codes`, `password_reset_tokens` | Mandatory TOTP MFA, atomic `mfa_last_step` anti-replay, SHA-256 single-use recovery codes |
| Multi-Tenancy & RBAC | `organizations`, `organization_members`, `organization_invitations`, `audit_logs` | Transactional last-owner protection, fail-closed membership revalidation |
| Credential Vault | `credentials`, `credential_versions` | Authenticated `laravel::crypt` encryption at rest, versioned rotation, soft revocation |
| Automation Core | `workflows`, `workflow_versions`, `workflow_executions`, `node_executions` | Immutable version snapshots (SHA-256), execution pinned to `workflow_version_id` |
| Native Durable Workflows | `workflow_runs`, `workflow_steps`, `workflow_waits`, `workflow_resumes`, `workflow_attributes` | Managed directly by `laravel-rust 0.3.0` |
| Triggers & Approvals | `webhook_endpoints`, `webhook_events`, `workflow_schedules`, `domain_event_subscriptions`, `human_approvals` | Unique `(webhook_endpoint_id, idempotency_key)`, `FOR UPDATE SKIP LOCKED` schedules, unique `wait_token` |
| AI & Agent Memory | `ai_usage_logs`, `agent_memory_entries` | Integer `cost_micro_cents` (`USD`, never `f64`), tenant-scoped `(organization_id, namespace, entry_key)` |
