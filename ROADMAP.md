# Public Roadmap — Laravel Rust Automation

All code in this repository is 100% open source under the standard **MIT License** (`LICENSE`). Only completed milestones with passing automated verification gates are listed as verified; everything else is planned.

## Milestones

| Milestone | Scope | Gate | Status |
|---|---|---|---|
| **M0 — Research & SDD Foundation** | Constitution, capability matrix, initial ADRs, STRIDE threat model, official `laravel-rust 0.3.0` skeleton, automated proofs for dynamic durable workflows and `ServiceProvider` packages, Docker Compose, CI & supply-chain gates | Framework, toolchain, workflow proofs, and package proof compiled and verified | Verified (2026-12-12) |
| **M1 — Platform Foundation** | Auth, mandatory TOTP MFA, organizations, fail-closed `TenantContext`, typed RBAC, encrypted Credential Vault foundation, audit foundation, `/health/live` & `/health/ready`, dark/light Inertia shell (`en-US`, `pt-BR`) | Cross-tenant isolation proven by negative tests | Verified (2026-12-12) |
| **M2 — Automation Runtime** | Versioned JSON Schema DAG definitions, immutable `workflow_versions`, graph validator, `NodeRegistry`, bounded `ExpressionEngine`, `ExecuteAutomation` durable workflow, Manual Trigger, Set Fields, IF, SSRF-safe HTTP Request, retry/timeout/recovery | Real workflow executed, persisted, and recovered after worker interruption | Verified (2026-12-12) |
| **M3 — Automation Studio** | `@xyflow/react` visual editor, node catalog, schema-driven configuration panel, credential picker, execution timeline & I/O inspector, version history, JSON import/export, templates, Playwright E2E for 26-step MVP | User builds, publishes, executes, and inspects a workflow in the browser | Verified (2026-12-12) |
| **M4 — Triggers & Advanced Execution** | Webhook Trigger (HMAC/replay/idempotency), Schedule Trigger, Domain Event Trigger, branching, parallel/fan-out/fan-in/merge, controlled loops, wait, human approval, sub-workflows, cancellation | Event-driven and scheduled automations verified under concurrency | Next |
| **M5 — Integration SDK & Connectors** | Node/Trigger/Credential/Integration SDK, OAuth2, Email/SMTP, PostgreSQL, Redis, GitHub, Slack, Google Sheets, `automation` CLI scaffolding | Developer adds a custom node without modifying core | Planned |
| **M6 — Embedded Automation** | `ServiceProvider` package integration, reusable editor package, host auth/tenant/RBAC/events/domain-service/AI-Gateway adapters, `Laravel_Rust_SaaS_Kit` integration example | SaaS Kit example embeds Automation Studio without duplicate auth | Planned |
| **M7 — AI Automation** | AI provider abstraction, LLM nodes, structured outputs, tool calling, AI Agent with iteration/token/permission limits, human-in-the-loop, AI Workflow Builder | Agentic workflow runs authorized tools within strict resource & security bounds | Planned |
| **M8 — Advanced Ecosystem** | Community catalog, templates, Wasmtime Component Model sandbox, n8n JSON importer with conversion report, distributed workers | Untrusted WASM extensions blocked from unauthorized host resources | Planned |
| **M9 — Production Hardening & Release** | Security review, chaos drills, load tests, reproducible benchmarks (`docs/benchmarks/`), backup/restore drill, SBOM, Cosign signed images, release artifacts | Production criteria met with published verifiable evidence | Planned |
