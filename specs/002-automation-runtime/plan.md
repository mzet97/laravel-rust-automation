# Technical Plan — SPEC-002: M2 Automation Runtime

## 1. Constitutional Alignment
- **Rust First (I) & Laravel Rust First (II):** All runtime execution runs natively in Rust on `laravel-rust 0.3.0`'s `#[workflow]` durable workflow engine. Uses already-locked crates (`reqwest 0.13.5`, `url 2.5.9`, `ipnet 2.12.3`, `tokio 1.54.1`) — zero new external crates added to the dependency graph.
- **Durable Execution (V):** `ExecuteAutomation` persists every step via `run.step(...)`, uses `workflow::current_step().key()` as deterministic idempotency key, supports retries/backoff/timeouts/cancellation, and pins immutable `workflow_version_id`.
- **Secure by Default (IV) & Tenant Isolation (VI):** DNS-pinned SSRF guard on outbound HTTP, strict RBAC (`workflows.*`, `executions.*`), cross-tenant `404`, and redacted execution projections.

## 2. Module Layout
- `database/migrations/0001_01_01_000008_create_automation_runtime_tables.rs`
  - `workflows`, `workflow_versions`, `workflow_executions`, `node_executions`
- `src/models/workflow.rs` — `Workflow`, `WorkflowVersion`, `WorkflowExecution`, `NodeExecution`
- `src/automation/`:
  - `mod.rs`
  - `graph/mod.rs` — `WorkflowDefinition` (`schema_version`, `nodes`, `edges`, `policies`), `NodeSpec`, `EdgeSpec`, `RetryPolicy`, `ExecutionStatus`, `NodeExecutionStatus`.
  - `graph/validator.rs` — Structural validation, Kahn's topological sort + cycle detection, port checks, expression syntax checks, resource limits, and tenant credential verification.
  - `expressions/mod.rs` — Safe bounded `{{ ... }}` template & expression lexer/parser/evaluator (ADR-006).
  - `security/ssrf.rs` — DNS-pinned outbound HTTP policy (`ValidatedTarget`, IPv4/IPv6/IPv4-mapped IPv6 checks, operator allowlist, `reqwest::ClientBuilder::resolve`, redirects disabled, bounded body read).
  - `runtime/mod.rs` — `AutomationNode` trait (`NodeFuture`, `NodeDescriptor`, `PortDescriptor`, `SideEffectClass`, `ExecutionContext`, `NodeOutput`), `NodeRegistry`.
  - `runtime/nodes.rs` — Built-in M2 nodes (`trigger.manual`, `data.set_fields`, `data.json_transform`, `logic.if`, `network.http_request`).
- `src/workflows/execute_automation.rs` — Native `#[workflow(name = "automation.execute")]` durable workflow executing topological DAGs with branch skipping, retry/backoff/timeout mapping, `current_step().key()` idempotency, and DB projections.
- `src/actions/workflows.rs` — Cohesive workflow CRUD, validation, immutable publishing, execution dispatch, and cancellation actions.
- `src/http/handlers/`: `workflows.rs`, `workflow_publications.rs`, `workflow_executions.rs`, `execution_cancellations.rs`.
- `resources/js/pages/Workflows/{Index,Show}.tsx` and `resources/js/pages/Executions/{Index,Show}.tsx`.

## 3. Verification Strategy
- Unit tests in `src/automation/`: DAG validator, cycle detection, expression engine budgets & edge cases, SSRF IP classifier (incl. IPv4-mapped IPv6).
- `tests/automation_runtime.rs`: Full M2 runtime integration tests against PostgreSQL 17 + local `tokio::net::TcpListener` HTTP test server:
  - End-to-end DAG (`Manual Trigger -> HTTP Request -> JSON Transform -> IF -> Set Fields`) + untaken branch marked `skipped`.
  - Transient HTTP 503 retry preserving identical `Idempotency-Key` header.
  - PostgreSQL durable checkpoint + simulated worker interruption/recovery proving already-completed steps execute once (`tries == 1`) and remaining steps complete on advance.
  - SSRF negative tests blocking loopback, private IPs, metadata IP, IPv4-mapped IPv6, and redirects.
  - Cross-tenant negative isolation (`404`) and RBAC enforcement (`Viewer` / `Operator` / `Developer`).
