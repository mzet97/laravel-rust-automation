# SPEC-009: M9 — Production Hardening, Chaos Tests, Benchmarks & Release Readiness

- **Status:** APPROVED
- **Milestone:** M9
- **Updated:** 2026-12-13

## 1. Objective & Scope
Harden the platform for production operations with automated chaos & crash-recovery tests, reproducible release-mode runtime benchmarks, supply-chain security CI workflows (Gitleaks, Trivy, CycloneDX SBOM, Cosign), full OpenAPI 3.1 API specification, and complete operational, security, architecture, and SDK documentation.

## 2. Requirements
- `FR-901`: Automated chaos tests (`tests/chaos_and_recovery.rs`) proving PostgreSQL checkpoint recovery, concurrent cancellation, external timeout retries, and concurrent webhook deduplication.
- `FR-902`: Reproducible release benchmark binary (`src/bin/runtime_bench.rs`) measuring real p50/p95/p99 latency and throughput across sequential (10 & 100 nodes), branching, fan-out/fan-in, JSON transform, HMAC verification, WASM sandbox, and multi-tenant concurrency workloads, recorded in `docs/benchmarks/benchmark-report.md`.
- `FR-903`: Complete documentation suite (`THIRD_PARTY_NOTICES.md`, `docs/architecture/*`, `docs/guides/*`, `docs/deployment/*`, `docs/api/openapi.yaml`) and security CI workflow (`.github/workflows/security.yml`).
- `FR-904`: Every quality gate passes (`cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace`, `cargo audit`, `cargo deny`, `npm run types:check`, `npm run check`, `npm run build`, live Playwright E2E).

## 3. Acceptance Criteria
- `AC-901`: All 4 chaos scenarios pass against real PostgreSQL 17 and local TCP chaos servers.
- `AC-902`: `cargo run --release --locked --offline --bin runtime_bench` runs to completion and its exact measured output is documented in `docs/benchmarks/benchmark-report.md`.
- `AC-903`: All required documentation and OpenAPI contract files exist and reflect only verified capabilities.
- `AC-904`: Full Rust, security audit, frontend, and Playwright E2E quality gates pass with zero failures.
