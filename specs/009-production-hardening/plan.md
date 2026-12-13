# Plan — SPEC-009: M9 Production Hardening & Release Readiness

1. Implement `tests/chaos_and_recovery.rs` covering worker interruption/checkpoint recovery, concurrent cancellation, external timeout retries, and concurrent duplicate webhook storms.
2. Implement `src/bin/runtime_bench.rs` and run in `--release` mode to collect real p50/p95/p99 and throughput measurements.
3. Author complete operational, architecture, SDK, deployment, troubleshooting, OpenAPI 3.1, and third-party license documentation plus `.github/workflows/security.yml`.
4. Execute every Rust, security, frontend, benchmark, and live Playwright E2E quality gate and update `PROJECT_STATUS.md`, `ROADMAP.md`, `CHANGELOG.md`, `README.md`, and `specs/009-production-hardening/verification.md`.
