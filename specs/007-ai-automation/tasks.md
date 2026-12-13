# Tasks — SPEC-007: M7 AI Automation, Agents & AI Workflow Builder

| ID | Task | Maps To | Status | Evidence |
|---|---|---|---|---|
| T-701 | Write ADR-008, migration `000010`, and `src/models/ai.rs` | `FR-702`, `SEC-701` | DONE | `docs/decisions/adr-008-ai-orchestration-and-guardrails.md`, `database/migrations/0001_01_01_000010_create_ai_tables.rs`, `src/models/ai.rs` |
| T-702 | Implement SSRF-safe multi-provider AI client, integer micro-cent metering, and 8 AI/Agent nodes | `FR-701`–`FR-704`, `SEC-701` | DONE | `src/automation/ai/{mod,nodes}.rs` |
| T-703 | Implement AI Workflow Builder (`POST /workflows/ai-draft`, draft-only) | `FR-705`, `AC-704` | DONE | `src/automation/ai/builder.rs`, `src/http/handlers/ai_workflows.rs` |
| T-704 | Write & pass `tests/ai_automation.rs` + migrate + full quality gates + commit M7 | `AC-701`–`AC-704` | DONE | `tests/ai_automation.rs` (4/4 passed) |
