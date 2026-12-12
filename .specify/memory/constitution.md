# Laravel Rust Automation — Constitution

- **Version:** 1.0.0
- **Ratified:** 2026-12-12
- **Repository:** `https://github.com/mzet97/laravel-rust-automation`

> Independent open-source project. No official affiliation, certification, or endorsement by the Laravel team is claimed.

This Constitution is the highest technical authority of the project. No implementation decision may violate these principles without a formal constitutional amendment recorded in an Architecture Decision Record (`docs/decisions/`) and a version bump in this file.

---

## Principle I — Rust First

All backend code, async processing, workflow execution, integrations, security controls, and business rules MUST be implemented in Rust.

Using Node.js, PHP, Python, Java, Go, Deno, or Bun as a backend runtime is prohibited. Node.js MAY be used exclusively for frontend development, testing, dependency management, and asset compilation. No Node.js runtime dependency may exist in production.

## Principle II — Laravel Rust First

`laravel-rust` is the primary application framework. Native framework capabilities MUST be preferred for bootstrap, service container, service providers/packages, DI, routing, middleware, auth, authorization, validation, database/ORM, migrations, queues, durable workflows, scheduler, events/listeners, cache, Redis, HTTP client, rate limiting, cryptography, filesystem, mail, notifications, broadcasting/WebSockets, Inertia, console commands, testing, and observability.

External dependencies MUST NOT replace native capabilities without documented justification answering:
1. Which requirement it solves.
2. Why `laravel-rust` does not satisfy that requirement.
3. Its license (must be MIT-compatible).
4. Its security impact.
5. Its performance impact.
6. Its maintenance cost.

APIs MUST NEVER be guessed from Laravel PHP; always verify against the installed crate's bundled Markdown documentation.

## Principle III — Modular Monolith First

The initial architecture MUST be a modular monolith: one repository, one primary database (PostgreSQL), and one primary application artifact. HTTP server, queue workers, and scheduler MAY run as separate processes from the same artifact. Kubernetes, Kafka, RabbitMQ, Temporal, or a service mesh MUST NOT be required for initial operation.

## Principle IV — Secure by Default

Security is mandatory across every feature: authentication, authorization, tenant isolation, input validation, access control, credential encryption, audit logging, resource limits, abuse protection, privacy, and supply chain security. No sensitive operation may rely solely on frontend validation or hiding UI elements.

## Principle V — Durable Execution

Workflows MUST execute persistently with verified recovery mechanisms backed by `laravel-rust` Durable Workflows: worker restart recovery, application restart recovery, retries, backoff, checkpoints, persisted state, durable sleeps/waits, cancellation, and failure recovery. Never claim `exactly-once` for external side effects without proven mechanisms; prefer `at-least-once` with explicit deterministic idempotency (`workflow::current_step().key()`).

## Principle VI — Tenant Isolation

The platform MUST support multiple organizations. No user, worker, integration, or workflow may access another organization's data without explicit authorization. Tenant context MUST propagate across async executions and durable workflow advances. Never trust a client-supplied `organization_id` alone. Negative cross-tenant isolation tests are mandatory. Prefer `404` over `403` when cross-tenant existence disclosure is a risk.

## Principle VII — Open Source Freedom

All original code is distributed under the standard OSI-approved **MIT License** (`LICENSE`): no royalties, no commercial-use restrictions, no DRM, no mandatory licensing server, no artificially license-gated features, no mandatory commercial dependencies, and no clauses added to MIT. All dependencies MUST pass automated license compatibility auditing (`cargo deny check`).

## Principle VIII — Extensibility

Any Rust developer MUST be able to build new nodes, triggers, connectors, and extensions through documented contracts without modifying the platform core. Extensions MUST NOT bypass security, authorization, or tenant isolation policies.

## Principle IX — Performance and Efficiency

Use idiomatic Rust, async I/O, structured concurrency, and explicit resource bounds. Avoid unnecessary cloning, excessive allocations, N+1 queries, busy polling, long-held locks, unbounded queues, uncontrolled fan-out, and loading arbitrarily large datasets into memory. Performance claims MUST be backed by reproducible benchmarks in `docs/benchmarks/`.

## Principle X — Spec-Driven Development

No product feature may be implemented without a specification, acceptance criteria, and technical plan using traceable IDs (`FR-*`, `NFR-*`, `SEC-*`, `AC-*`, `TEST-*`, `ADR-*`). Progressive / Just-in-Time SDD applies: fully specify the active milestone while keeping future milestones at roadmap level. No feature may be marked `VERIFIED` without executed tests and verifiable evidence.

## Principle XI — No Overengineering

Do not introduce speculative abstractions, crates, services, or indirection layers without concrete benefit. Prefer native, simple, cohesive, evolvable designs. Do not build premature distributed architectures.

## Principle XII — Honest Product Capabilities

Never declare a capability as available when it only exists as a UI mockup, stub, placeholder, doc entry, partial implementation, ignored test, uncompiled code, or unverified dependency. Public capability status (`PROJECT_STATUS.md`, `README.md`, `docs/architecture/framework-capability-matrix.md`) MUST reflect verified reality.

---

## Governance

- **SDD Cycle:** `CONSTITUTION → SPECIFY → CLARIFY → RESEARCH → PLAN → CONTRACTS → TASKS → TEST → IMPLEMENT → VERIFY → DOCUMENT → RELEASE`.
- **Amendments:** Require a recorded ADR in `docs/decisions/` and a semantic version bump in this document.
