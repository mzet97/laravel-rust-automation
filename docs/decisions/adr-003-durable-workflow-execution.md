# ADR-003: Dynamic Automation Execution on Native Durable Workflows (`ExecuteAutomation`)

- **Status:** Accepted
- **Date:** 2026-12-12
- **Constitution Alignment:** Principles II, V, IX, XI

## Context

Users author workflows dynamically at runtime as versioned JSON graphs, whereas `laravel::workflow` defines durable workflows as Rust structs annotated with `#[workflow]`. We must verify whether `laravel-rust 0.3.0` can execute dynamic user-defined graphs without building a parallel durable workflow engine.

## Decision

1. Implement a single generic native workflow (`ExecuteAutomation`) carrying immutable references: `organization_id`, `workflow_id`, `workflow_version_id`, `execution_id`, and initial trigger input.
2. `ExecuteAutomation::handle` deterministically loads the immutable `workflow_version` definition inside a recorded step (so replays never observe mutated definitions), then interprets the DAG in deterministic topological order.
3. Each node execution maps to a native `run.step(step_id, ...)` where `step_id` is deterministic and unique across branches, iterations, and sub-workflows (e.g., `node:{node_id}:iter:{n}`).
4. External side-effecting nodes receive `workflow::current_step().key()` as their deterministic idempotency key (`at-least-once` delivery with explicit idempotency; never claim unproven `exactly-once`).
5. Parallel branches on a single worker use `laravel::task::try_join!`; distributed fan-out/fan-in across multiple workers uses `queue::batch(jobs).finally(callback)` + `.claim(token)` + `run.wait_for`.
6. Human approvals and external callbacks use `run.wait_for` (or `run.inbox_for`, noting the framework's 1,000-message replay cap per inbox).
7. Schedule `workflow:recover` (every 5 minutes) and `workflow:prune` (daily) in `src/console/mod.rs`.

## Source of Truth Split

- `laravel::workflow` tables (`workflow_runs`, `workflow_steps`, `workflow_waits`, `workflow_resumes`, `workflow_attributes`) are the source of truth for durable replay, leases, step checkpoints, and wake-ups.
- Application tables (`workflow_executions`, `node_executions`, `execution_artifacts`) hold tenant-scoped domain projection, UI timeline metadata, redacted inputs/outputs, and artifact references for large payloads.

## Consequences

- Zero parallel workflow scheduler or custom replay engine needed.
- Every native capability is verified by automated tests in `tests/workflow_proof.rs`.
