# Laravel Rust Automation

100% Open-Source (**MIT**) workflow automation, system integration, durable execution, and AI agent orchestration platform built natively on **Rust** and **Laravel for Rust (`laravel-rust 0.3.0`)**.

> **Independent Project:** No official affiliation, certification, or endorsement by the Laravel team is claimed. No code, visual assets, or licensed material from n8n or proprietary automation tools is copied.

## Verified Capabilities (v0.2.0 — M0–M9 Complete)
- **Security & Multi-Tenancy by Default**: Mandatory TOTP MFA (atomic anti-replay + single-use SHA-256 recovery codes), multi-tenant organizations (404 cross-tenant isolation, fail-closed membership checks), **PostgreSQL Row-Level Security (RLS)** forced on all 14 tenant tables (`automation_tenant_guard`, `SET LOCAL` pool-safe), typed RBAC (5 roles, 15 granular permissions), encrypted versioned Credential Vault (`laravel::crypt`, OAuth2 refresh), immutable audit logs, and DNS-pinned `.no_proxy()` SSRF guard.
- **Durable Workflow Engine (`laravel::workflow`)**: Versioned declarative DAGs (JSON Schema v1), deterministic Kahn topological validation, immutable version pinning, bounded safe expression engine (zero `eval`), deterministic `Idempotency-Key` retries, PostgreSQL crash recovery, durable `flow.wait`, durable `flow.human_approval`, fan-out/fan-in `flow.merge`, bounded `flow.loop`, and tenant-scoped `flow.sub_workflow`.
- **Complete Visual Automation Studio & Admin UI**: React 19 + TypeScript (strict) + Inertia + React Flow (`@xyflow/react`) visual editor, Triggers Panel (HMAC webhooks, cron schedules, domain events), Human Approvals (`/approvals`), Integrations Catalog (`/integrations`), Settings (`/settings`), Owner/Admin System Health (`/admin/health`), Platform Docs (`/docs`), AI Workflow Builder, n8n Importer with Conversion Report, dark/light theme, and `en-US` / `pt-BR` i18n.
- **Event & Scheduled Triggers**: HMAC-SHA256 + replay-window + idempotency-deduplicated webhooks (`/api/webhooks/{token}`), `FOR UPDATE SKIP LOCKED` cron scheduler (`workflow:dispatch-schedules`), and strictly tenant-scoped domain event subscriptions.
- **48 Built-in Nodes + Publishable Pure-Rust SDK (`laravel-rust-automation-sdk`)**: Triggers, flow control, 16 hardened data pipeline nodes (XXE-safe XML, linear-time bounded Regex, CSV, JSON, Math, Aggregate, Deduplicate, Batch), network/HTTP, Email (`laravel::mail`), read-only parameterized PostgreSQL (blocking platform internal DB), allowlisted Redis, GitHub, Slack, Google Sheets, 8 AI/Agent nodes (`OpenAI`, `Anthropic`, `Google Gemini`, `Ollama`, `OpenAI-compatible`, guardrailed `ai.agent`, tenant-scoped `ai.rag_query`), and pure-Rust fuel-metered capability-denied WebAssembly sandbox (`code.wasm_sandbox`).
- **Embedded Mode for Laravel Rust SaaS Kit**: Embed `laravel-rust-automation-sdk` (framework-agnostic, compatible with `laravel-rust 0.1+`) or `AutomationServiceProvider` in-process with zero duplicate auth and zero internal HTTP calls.
- **Dedicated `automation` CLI Binary**: `automation setup|doctor|migrate|serve|worker|scheduler|make:node|make:trigger|make:integration|make:workflow|workflow:validate|workflow:import|workflow:export|workflow:execute|credentials:rotate|backup|version`.

## Quick Start

```bash
# 1. Start PostgreSQL 17, Redis 7, and Mailpit
docker compose up -d --wait

# 2. Run migrations & diagnostics
cargo run -- migrate --force
cargo run -- automation:doctor

# 3. Build frontend assets & serve (zero Node.js required in production runtime)
npm install
npm run build
cargo run -- serve --host 127.0.0.1 --port 8000
```

## Quality Gates & Benchmarks
- **Rust Tests:** `cargo test --workspace --locked` (**57/57 passed**, including unit, tenant isolation, durable workflow recovery, connectors, embedded SaaS Kit, AI/agents, WASM sandbox, n8n importer, and chaos tests)
- **Live Browser E2E:** `npx playwright test` (**1/1 passed** against live compiled Rust binary + PostgreSQL 17)
- **Lint & Security:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo audit`, `cargo deny check licenses bans sources`, `npm run types:check`, `npm run check`
- **Reproducible Benchmarks:** `cargo run --release --bin runtime_bench` — see [docs/benchmarks/benchmark-report.md](docs/benchmarks/benchmark-report.md)

## Documentation
- [Architecture Overview](docs/architecture/overview.md) & [Domain / Data Model](docs/architecture/domain-model.md)
- [Workflow Semantics & Durable Execution](docs/architecture/workflow-semantics.md)
- [Tenant Isolation & Credential Vault](docs/architecture/tenant-isolation.md) & [Threat Model](docs/security/threat-model.md)
- [Rust Node & Trigger SDK](docs/guides/node-sdk.md)
- [SaaS Kit Embedded Integration](docs/guides/saas-kit-integration.md)
- [Deployment, Backup & Troubleshooting](docs/deployment/deployment-guide.md)
- [OpenAPI 3.1 Specification](docs/api/openapi.yaml)
- [Architecture Decision Records (ADR-001..ADR-008)](docs/decisions/README.md)
- [Project Status](PROJECT_STATUS.md) & [Roadmap](ROADMAP.md)

## License
Standard [MIT License](LICENSE). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [SECURITY.md](SECURITY.md).
