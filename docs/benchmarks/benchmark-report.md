# Benchmark Report — Laravel Rust Automation

- **Date:** 2026-12-13
- **Profile:** `cargo run --release --locked --offline --bin runtime_bench` (`lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `mimalloc`)
- **Toolchain:** `rustc 1.100.1`, `laravel-rust 0.3.0`, Windows x86_64 host
- **Source:** [src/bin/runtime_bench.rs](../../src/bin/runtime_bench.rs)

## Measured Results (In-Process CPU-Bound Runtime Workloads)

| Scenario | Runs | p50 | p95 | p99 | Throughput |
|---|---:|---:|---:|---:|---:|
| 10-node sequential DAG | 500 | 96 µs | 148 µs | 208 µs | 9,615.3 ops/s |
| 100-node sequential DAG | 100 | 2,880 µs | 4,754 µs | 5,825 µs | 323.0 ops/s |
| Branching (IF) DAG | 500 | 25 µs | 35 µs | 47 µs | 36,905.5 ops/s |
| Fan-out / Fan-in Merge DAG | 500 | 44 µs | 53 µs | 76 µs | 22,033.5 ops/s |
| Expression JSON transform | 2,000 | 4 µs | 5 µs | 8 µs | 200,904.1 ops/s |
| Webhook HMAC-SHA256 verify | 5,000 | <1 µs | <1 µs | <1 µs | 1,325,837.9 ops/s |
| WASM sandbox `add(19, 23)` | 2,000 | <1 µs | <1 µs | <1 µs | 2,453,385.7 ops/s |
| Concurrent multi-tenant (16 tasks × 40 runs, 4 orgs) | 640 | 288 µs | 500 µs | 817 µs | 47,181.3 ops/s |

## Methodology & Honest Disclaimers (`Constitution XII`)
- These measurements exercise the **CPU-bound in-process runtime** (DAG validation, Kahn topological sort, expression evaluation, RBAC/entitlement checks, HMAC constant-time verification, and pure-Rust WASM sandbox execution) with zero artificial mocking of the core interpreter.
- **I/O-bound durable execution** (persisting each `workflow_runs`/`workflow_steps` checkpoint in PostgreSQL 17 and outbound HTTP/database/AI calls) is bounded by PostgreSQL write latency and upstream network latency, not the in-process interpreter overhead above.
- **No comparative claim against n8n or other platforms is made in this report**, because a fair comparison requires executing identical workloads, database persistence policies, and concurrency levels side-by-side on identical hardware (Master Prompt §22).

## Reproducing Locally
```bash
cargo run --release --locked --offline --bin runtime_bench
```
