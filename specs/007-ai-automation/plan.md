# Plan — SPEC-007: M7 AI Automation, Agents & AI Workflow Builder

1. Add ADR-008 documenting AI provider architecture, integer micro-cent metering, and prompt-injection/tool-allowlist guardrails.
2. Add migration `0001_01_01_000010_create_ai_tables.rs` (`ai_usage_logs`, `agent_memory_entries`) and `src/models/ai.rs`.
3. Implement `src/automation/ai/{mod,nodes,builder}.rs` and register all 8 AI nodes in `NodeRegistry::with_builtin_nodes()`.
4. Add `POST /workflows/ai-draft` handler (`src/http/handlers/ai_workflows.rs`) and wire in `src/routes/web.rs`.
5. Verify `AC-701`–`AC-704` in `tests/ai_automation.rs` against real local HTTP mock LLM servers and PostgreSQL 17.
