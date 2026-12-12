# ADR-005: 100% Standard MIT License & Dependency Governance

- **Status:** Accepted
- **Date:** 2026-12-12
- **Constitution Alignment:** Principles II, IV, VII

## Context

Unlike proprietary or Sustainable-Use-licensed automation tools, Laravel Rust Automation commits to unrestricted commercial and self-hosted open-source freedom under the standard OSI-approved MIT License.

## Decision

1. License all original Rust, TypeScript, CSS, SQL, and documentation assets under the standard **MIT License** (`LICENSE`) with zero additional clauses.
2. Enforce automated license and vulnerability checks in CI using `cargo-deny` (`deny.toml`) and `cargo-audit`:
   - Allowed dependency licenses: `MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `Unicode-3.0`, `BSL-1.0`, `CC0-1.0`, `MPL-2.0` (only when file-level copyleft does not restrict MIT distribution, explicitly reviewed).
   - Prohibited: `GPL-*`, `AGPL-*`, `SSPL-*`, Sustainable Use / source-available licenses.
3. Never copy code, visual assets, icons, or documentation from n8n or any license-incompatible project.

## Consequences

- Guaranteed clean commercial and embedded adoption (including inside MIT/proprietary SaaS Kit applications).
- CI automatically blocks incompatible dependency licenses or known unpatched advisories.
