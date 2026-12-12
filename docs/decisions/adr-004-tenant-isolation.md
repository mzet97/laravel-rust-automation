# ADR-004: Shared PostgreSQL Schema with Strict Tenant Context Propagation

- **Status:** Accepted
- **Date:** 2026-12-12
- **Constitution Alignment:** Principles III, IV, VI

## Context

Laravel Rust Automation is multi-tenant by design: organizations own workflows, versions, executions, credentials, webhooks, schedules, and audit logs. Tenant boundaries must hold across HTTP requests, API keys, webhooks, queued jobs, and durable workflow replays.

## Decision

1. Use **PostgreSQL** as the single primary database with a shared schema and explicit non-null `organization_id` foreign keys on all tenant-owned tables (with composite indexes starting with `organization_id`).
2. Introduce a fail-closed `TenantContext` extractor/resolver (M1) that derives the active organization from verified server-side membership or API key binding — **never** trusting a client-supplied `organization_id` alone.
3. Prefer `404 Not Found` over `403 Forbidden` when returning `403` would leak cross-tenant resource existence.
4. Propagate `organization_id` through `laravel::context` on workflow/job dispatch so every worker advance restores tenant context automatically; enforce explicit `organization_id` filtering on every query executed inside workers and nodes.
5. Evaluate PostgreSQL Row-Level Security (RLS) as defense-in-depth in M1/M2 using transaction-scoped `SET LOCAL app.current_organization_id = ...` (never session-level `SET` across pooled connections) so connection pool reuse cannot leak tenant state.

## Consequences

- Simple migrations, operational backup/restore, and SaaS Kit alignment.
- Mandatory negative cross-tenant isolation test suite gates M1 and every subsequent milestone.
