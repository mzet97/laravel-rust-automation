# Tasks — SPEC-000: M0 Research & SDD Foundation

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-001 | Initialize `laravel-rust 0.3.0` skeleton & forward-only migrations | `FR-001`, `FR-002` | DONE | `Cargo.toml`, `src/`, `database/migrations/`, `resources/` |
| T-002 | Ratify `.specify/memory/constitution.md`, templates & root governance docs | Constitution X | DONE | `.specify/`, `LICENSE`, `AGENTS.md`, `ROADMAP.md`, `SECURITY.md` |
| T-003 | Write Framework Capability Matrix, `ADR-001`–`ADR-006`, STRIDE Threat Model | Constitution II, IV, X | DONE | `docs/architecture/`, `docs/decisions/`, `docs/security/` |
| T-004 | Implement & pass dynamic durable workflow proofs | `FR-003`, `AC-002` | DONE | `tests/workflow_proof.rs` (8/8 passed) |
| T-005 | Implement & pass `ServiceProvider` package integration proofs | `FR-004`, `AC-003` | DONE | `tests/package_provider_proof.rs` (2/2 passed) |
| T-006 | Configure `compose.yaml`, `Dockerfile`, `deny.toml`, `.github/workflows/ci.yml` | `SEC-001`, `NFR-001` | DONE | Root & `.github/workflows/ci.yml` |
| T-007 | Run full M0 verification gates (incl. PostgreSQL 17) & record `verification.md` + `PROJECT_STATUS.md` | `AC-001`, `AC-004` | DONE | `specs/000-m0-foundation/verification.md` |
