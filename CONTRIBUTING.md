# Contributing to Laravel Rust Automation

Thank you for your interest in contributing to **Laravel Rust Automation**! All contributions are licensed under the standard **MIT License** (`LICENSE`).

## Development Workflow (Spec-Driven Development)

1. Read `.specify/memory/constitution.md` and `AGENTS.md`.
2. Check `PROJECT_STATUS.md` and `ROADMAP.md` for the active milestone.
3. For any new feature or behavioral change, create or update the specification under `specs/` before implementing.
4. Keep changes cohesive, idiomatic, and covered by positive, negative, and (where applicable) tenant-isolation or security tests.
5. Run all local quality gates before opening a PR:
   ```sh
   cargo fmt --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   cargo audit
   cargo deny check
   npm run types:check
   npm run check
   npm run build
   ```
6. Update `verification.md`, `PROJECT_STATUS.md`, and `CHANGELOG.md` with verified results only.
