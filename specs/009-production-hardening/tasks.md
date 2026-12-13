# Tasks — SPEC-009: M9 Production Hardening & Release Readiness

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-901 | Implement chaos & recovery suite (`tests/chaos_and_recovery.rs`) | `FR-901`, `AC-901` | DONE | `tests/chaos_and_recovery.rs` (4/4 passed) |
| T-902 | Implement & execute reproducible release benchmark suite (`src/bin/runtime_bench.rs` -> `docs/benchmarks/benchmark-report.md`) | `FR-902`, `AC-902` | DONE | `src/bin/runtime_bench.rs`, `docs/benchmarks/benchmark-report.md` |
| T-903 | Complete documentation suite (`THIRD_PARTY_NOTICES.md`, `docs/architecture/*`, `docs/guides/*`, `docs/deployment/*`, `docs/api/openapi.yaml`, `.github/workflows/security.yml`) | `FR-903`, `AC-903` | DONE | `docs/`, `THIRD_PARTY_NOTICES.md`, `.github/workflows/security.yml` |
| T-904 | Execute ALL workspace quality gates (Rust, Audit, Deny, Frontend, Live Playwright E2E) & update `PROJECT_STATUS.md`, `ROADMAP.md`, `CHANGELOG.md`, `README.md`, `verification.md` & commit M9 | `FR-904`, `AC-904` | DONE | `specs/009-production-hardening/verification.md` (57/57 Rust + 1/1 E2E) |
