# SPEC-002: M2 — Automation Runtime

- **Status:** VERIFIED
- **Milestone:** M2
- **Updated:** 2026-12-12

## 1. Objective & Scope

Build the dynamic workflow execution runtime on top of `laravel-rust 0.3.0` native Durable Workflows (`ExecuteAutomation`) so organizations can define versioned declarative DAG workflows, validate them strictly before publication, execute them durably with retries/timeouts/idempotency keys, inspect execution/node history, and recover cleanly after worker interruption.

### In Scope
- Versioned declarative workflow graph JSON schema (`schema_version: 1`) + immutable `workflow_versions` rows (never mutated after publish).
- Workflow & execution lifecycles:
  - Workflow: `draft`, `published`, `active`, `inactive`, `archived`.
  - Execution: `queued`, `running`, `waiting`, `retrying`, `completed`, `failed`, `cancelling`, `cancelled`, `timed_out`.
  - Node execution: `pending`, `ready`, `running`, `completed`, `failed`, `retrying`, `skipped`, `cancelled`.
- Strict backend DAG validator (`src/automation/graph/validator.rs`): unique node IDs, registered node types/versions, valid ports, cycle rejection (Kahn's topological sort), max nodes/edges complexity limits, credential reference existence within organization, expression static syntax/budget validation.
- Typed `NodeRegistry` & `AutomationNode` contract (`src/automation/runtime/registry.rs`) with full `NodeDescriptor` metadata (ports, schemas, side-effect classification, retry/timeout defaults).
- Safe bounded Expression Engine (`src/automation/expressions/mod.rs`, ADR-006): `{{ ... }}` interpolation supporting `input.*`, `nodes.<id>.output.*`, `execution.*`, `workflow.*`, literals, null handling, comparisons (`==`, `!=`, `<`, `<=`, `>`, `>=`), boolean ops (`&&`, `||`, `!`), basic string/math ops, strict byte/depth/op budgets, zero JS `eval`, zero secret/credential access.
- Native durable workflow `ExecuteAutomation` (`src/workflows/execute_automation.rs`):
  - Loads immutable `workflow_version` inside a recorded step.
  - Deterministically interprets DAG in topological order, skipping non-selected branches of `logic.if`.
  - Executes each node inside `run.step("node:{id}:seq:{idx}", ...)` with per-node retry/backoff/timeout policies and deterministic `workflow::current_step().key()` idempotency key passed to external HTTP calls (`Idempotency-Key` header).
  - Records tenant-scoped projections in `workflow_executions` and `node_executions` (with secret redaction).
- Initial built-in M2 node catalog:
  - `trigger.manual` (v1)
  - `data.set_fields` (v1)
  - `data.json_transform` (v1)
  - `logic.if` (v1 — `true` / `false` output ports)
  - `network.http_request` (v1 — DNS-pinned SSRF-safe outbound HTTP with loopback/link-local/RFC1918/IPv4-mapped-IPv6/cloud-metadata blocking, redirects disabled by default, operator allowlist support, response size cap, optional vaulted credential injection without secret leakage).
- Resource-oriented handlers & basic Inertia UI views for Workflows (list, create, update draft, validate, publish, execute) and Executions (list, detail timeline, cancel).
- M2 Gate verification: real PostgreSQL durable workflow executed, retried, interrupted/recovered after worker crash simulation, and verified for SSRF & cross-tenant isolation.

### Out of Scope
- Visual React Flow drag-and-drop canvas (M3).
- Webhook / Schedule / Domain Event triggers, controlled loops, fan-out/fan-in UI nodes, human approval UI (M4).
- WASM untrusted code execution (M8).

## 2. Requirements

### Functional Requirements
- `FR-201`: Authorized members (`workflows.create` / `workflows.update`) can create and edit draft workflows with JSON DAG definitions.
- `FR-202`: Publishing (`workflows.publish`) validates the DAG, rejects cycles/invalid nodes/invalid expressions/missing org credentials, and creates an immutable `workflow_versions` snapshot.
- `FR-203`: Executing (`workflows.execute`) creates a `workflow_executions` row bound to an immutable published `workflow_version_id` and dispatches native `ExecuteAutomation`.
- `FR-204`: `ExecuteAutomation` executes `trigger.manual`, `data.set_fields`, `data.json_transform`, `logic.if`, and `network.http_request`, propagating `true`/`false` branches and marking untaken branches `skipped`.
- `FR-205`: `network.http_request` sends `Idempotency-Key: <step.key()>` on mutating/configured calls, injects decrypted vaulted credentials strictly server-side (never persisting secrets into `node_executions` or logs), and enforces timeouts/retries.
- `FR-206`: Operators (`executions.read` / `executions.cancel`) can inspect execution & per-node status/I/O timelines and cancel active runs.

### Non-Functional Requirements
- `NFR-201`: Graph validation rejects >100 nodes or >250 edges per workflow by default; expressions enforce max 4 KiB length, max AST depth 16, max 512 evaluation ops, and max 64 KiB output.
- `NFR-202`: HTTP Request node caps response body at 1 MiB and default timeout at 15s (configurable up to 60s).

### Security Requirements
- `SEC-201`: Outbound HTTP resolves DNS and pins the validated socket IP (`reqwest::ClientBuilder::resolve`) before connecting; rejects loopback (`127.0.0.0/8`, `::1`), private RFC1918/ULA (`10/8`, `172.16/12`, `192.168/16`, `fc00::/7`), link-local / cloud metadata (`169.254.0.0/16`, `fe80::/10`), multicast/unspecified/CGNAT (`100.64.0.0/10`), and IPv4-mapped IPv6 bypasses (`::ffff:127.0.0.1`, `::ffff:169.254.169.254`), with redirects disabled by default. Explicit operator CIDR/host allowlist supported via `AUTOMATION_HTTP_ALLOWLIST` (never weakening global defaults).
- `SEC-202`: Cross-tenant workflow/version/execution/credential references fail closed (`404`); publishing a workflow referencing another tenant's credential is rejected.
- `SEC-203`: Expression engine cannot evaluate arbitrary code, cannot traverse credentials/env, and never panics on malicious or deeply nested inputs.
- `SEC-204`: Published `workflow_versions` are immutable; in-flight runs remain pinned to the exact version that started them.

## 3. Acceptance Criteria
- `AC-201`: DAG validator accepts valid DAGs and rejects cycles, duplicate IDs, unknown node types, unknown ports, invalid expressions, and cross-tenant credentials.
- `AC-202`: End-to-end execution of `trigger.manual -> network.http_request (against local allowlisted test HTTP server) -> data.json_transform -> logic.if -> data.set_fields` completes, records per-node I/O, skips the untaken branch, and sends `Idempotency-Key`.
- `AC-203`: Controlled transient failure on `network.http_request` retries with the exact same `Idempotency-Key` and succeeds on retry without duplicating side effects.
- `AC-204`: Simulated worker interruption on PostgreSQL (`WORKFLOW_STORE=database`) preserves completed steps in `workflow_steps`; resuming/advancing completes remaining nodes without re-executing already-completed steps (`tries == 1`).
- `AC-205`: SSRF security tests verify blocking of `127.0.0.1`, `localhost`, `169.254.169.254`, `10.0.0.1`, `192.168.1.1`, `[::1]`, `[::ffff:127.0.0.1]`, `[::ffff:169.254.169.254]`, non-HTTP(S) schemes (`file://`), and redirects to internal IPs.
- `AC-206`: Negative cross-tenant tests verify User B in Org B receives `404` on Org A's workflows, versions, publish/execute endpoints, and executions.
