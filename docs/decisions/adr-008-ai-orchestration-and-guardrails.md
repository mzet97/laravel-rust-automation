# ADR-008: AI Orchestration, Token Metering, and Agent Security Guardrails

- **Status:** Accepted
- **Date:** 2026-12-13
- **Milestone:** M7

## Context
Workflow automation increasingly combines deterministic steps with LLM reasoning, structured extraction, RAG, and multi-step tool-calling agents. Unconstrained agents introduce prompt injection, unauthorized tool execution, credential exfiltration, and unbounded cost risks.

## Decision
1. **Unified SSRF-Protected Provider Layer**: All outbound calls to OpenAI, Anthropic, Google Gemini, Ollama, and OpenAI-compatible endpoints pass through `src/automation/security/ssrf.rs` (`build_pinned_client`, `.no_proxy()`, no redirects) with vaulted API keys injected strictly server-side.
2. **Integer Minor-Unit Cost Metering**: Every LLM and embedding call persists `prompt_tokens`, `completion_tokens`, `total_tokens`, and `cost_micro_cents` (`i64`, currency `USD`) to `ai_usage_logs` — never `f64` for money.
3. **Fail-Closed Agent Guardrails**:
   - `ai.agent` requires an explicit `allowed_tools` allowlist; any model tool call outside `allowed_tools` fails immediately.
   - `max_iterations` is clamped to `1..=10` and `max_total_tokens` enforces a hard token cap per execution.
   - `approval_required_tools` halts autonomous invocation and emits an explicit `approval_required` state for human-in-the-loop gating.
   - Every tool output is wrapped in explicit `[UNTRUSTED_TOOL_OUTPUT ...]` boundary delimiters so external content is treated as data, not instructions.
4. **Draft-Only AI Workflow Builder**: Natural-language workflow generation outputs validated declarative `WorkflowDefinition` JSON only — never executable code and never auto-published or auto-activated.

## Consequences
- Agent runs remain predictable, auditable, cost-bounded, and isolated per organization (`agent_memory_entries` strictly scoped by `organization_id`).
