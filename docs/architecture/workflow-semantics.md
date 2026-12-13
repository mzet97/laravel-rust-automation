# Workflow Semantics & Durable Execution

## State Machines

```mermaid
stateDiagram-v2
    [*] --> Draft
    Draft --> Published : validate_for_organization + immutable version
    Published --> Published : publish new version (previous immutable)
    Published --> Archived : archive
```

```mermaid
stateDiagram-v2
    [*] --> Queued
    Queued --> Running : load:definition
    Running --> Waiting : flow.wait / flow.human_approval
    Waiting --> Running : timer elapsed / approval resumed
    Running --> Retrying : NodeExecError::Retryable
    Retrying --> Running : backoff elapsed
    Running --> Completed : finalize:completed
    Running --> Failed : NodeExecError::Fatal or max_attempts exceeded
    Waiting --> Cancelled : cancel_execution
    Running --> Cancelled : cancel_execution
```

## Execution Guarantees (ADR-003)
- **Delivery Semantics**: `at-least-once` with deterministic idempotency keys (`workflow::current_step().key()`). Never claims impossible external `exactly-once` guarantees without downstream idempotency support.
- **Immutable Pinning**: Publishing snapshots canonical JSON + SHA-256 into `workflow_versions`; in-flight executions stay pinned to their starting `workflow_version_id`.
- **Deterministic Replay**: Every I/O operation inside `ExecuteAutomation::handle` executes strictly within `run.step(step_key, ...)`. Prior completed steps replay from PostgreSQL without re-executing external side effects.
- **Branching, Fan-Out & Fan-In**: Topological order is computed deterministically via Kahn's algorithm (`BTreeSet`). Inactive branches are persisted as `skipped`. `flow.merge` aggregates all active upstream edges.
- **Bounded Loops & Sub-Workflows**: `flow.loop` enforces `1..=100` iterations (strict fail-closed by default); `flow.sub_workflow` enforces same-organization isolation and max depth `5`.
- **Recovery & Pruning**: Native Laravel scheduler executes `workflow:recover` (every 5 minutes), `workflow:dispatch-schedules` (every minute), and `workflow:prune` (daily).
