# ADR-006: Safe Bounded Declarative Expression Engine Strategy

- **Status:** Accepted (Implemented in M2 — `src/automation/expressions/mod.rs`)
- **Date:** 2026-12-12
- **Constitution Alignment:** Principles I, IV, IX, XI

## Context

Nodes require dynamic parameter binding such as `{{ input.customer.email }}` and `{{ nodes.webhook.output.body.name }}`. Executing JavaScript (`eval`), arbitrary Rust, Shell, or SQL inside expressions creates severe RCE, DoS, and credential exfiltration risks.

## Options Evaluated

1. **JSON Pointer (RFC 6901) / JSONPath**: Safe path lookup, but lacks comparisons, boolean logic, string formatting, and conditional expressions needed by `IF`/`Set Fields`.
2. **CEL (Common Expression Language, e.g., `cel-interpreter`)**: Non-Turing-complete by design (no unbounded loops), strong typing, fast evaluation, but adds syntax differences from `{{ ... }}` mustache templates and external crate maintenance/license review.
3. **Bounded Custom AST Evaluator in Rust (`{{ ... }}` template interpolation + expression AST)**: Full control over syntax, deterministic error reporting, strict AST depth limit, max expression byte length, max evaluation steps, bounded regex/string allocation, and structural isolation preventing any access to secret/credential namespaces.

## Preliminary Recommendation

Adopt a **hybrid bounded approach** in M2:
- Parse `{{ ... }}` template segments with a small, zero-unsafe, deterministic Rust expression parser/evaluator (supporting path traversal, null coalescing, literals, comparisons, boolean ops, basic arithmetic, and curated pure functions).
- Enforce hard compile-time and runtime budgets: max expression length (e.g., 4 KiB), max AST depth (16), max output string size (64 KiB), max evaluation ops (1,024), zero filesystem/network/credential access.
- Re-evaluate `cel-interpreter` in M2 `research.md` against license, security, and size criteria before writing the M2 implementation.

## Consequences

- Deterministic, sandboxed, fast expression evaluation with pre-publish static validation and zero RCE surface.
