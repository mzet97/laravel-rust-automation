# Verification Evidence — SPEC-NNN: <Title>

- **Verified Date:** YYYY-MM-DD
- **Commit / Working Tree:** ...

## Gate Results

| Gate | Command | Exit Code | Result |
|---|---|---|---|
| Rust format | `cargo fmt --check` | | |
| Rust clippy | `cargo clippy --workspace --all-targets --locked -- -D warnings` | | |
| Rust tests | `cargo test --workspace --locked` | | |
| Security audit | `cargo audit` | | |
| License audit | `cargo deny check` | | |
| Frontend types | `npm run types:check` | | |
| Frontend check | `npm run check` | | |
| Frontend build | `npm run build` | | |

## Traceability Matrix

| Requirement / AC | Test Case | Evidence |
|---|---|---|
| `FR-001` / `AC-001` | `TEST-001` | Pass |

## Blockers / Known Limitations
- None (or document exact evidence, cause, alternatives, impact, next action).
