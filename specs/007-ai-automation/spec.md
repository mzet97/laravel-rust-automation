# SPEC-007: M7 — AI Automation, Agents & AI Workflow Builder

- **Status:** APPROVED
- **Milestone:** M7
- **Updated:** 2026-12-13

## 1. Objective & Scope
Implement a multi-provider, SSRF-protected AI abstraction layer (`OpenAI`, `Anthropic`, `Google Gemini`, `Ollama`, `OpenAI-compatible`), integer micro-cent token/cost metering (`ai_usage_logs`), tenant-scoped agent memory (`agent_memory_entries`), 8 built-in AI & Agent nodes (`ai.llm_completion`, `ai.structured_output`, `ai.embeddings`, `ai.classify`, `ai.summarize`, `ai.extract`, `ai.rag_query`, `ai.agent`), and the declarative AI Workflow Builder (`POST /workflows/ai-draft`) that never auto-activates generated workflows.

## 2. Requirements
- `FR-701`: Unified SSRF-safe AI provider layer supporting OpenAI, Anthropic, Google Gemini, Ollama, and OpenAI-compatible endpoints using vaulted API keys.
- `FR-702`: Persist every AI call's token counts and cost (in integer micro-cents, currency `USD` — never `f64`) to tenant-scoped `ai_usage_logs`.
- `FR-703`: Provide `ai.llm_completion`, `ai.structured_output`, `ai.embeddings`, `ai.classify`, `ai.summarize`, `ai.extract`, `ai.rag_query`, and `ai.agent` nodes.
- `FR-704`: `ai.agent` enforces explicit `allowed_tools`, `max_iterations` (`1..=10`), `max_total_tokens` budget, prompt-injection trust boundary framing on all tool outputs, and human-approval gating for sensitive tools.
- `FR-705`: AI Workflow Builder (`POST /workflows/ai-draft`) translates natural-language intent into a validated declarative `WorkflowDefinition` v1 preview and optional **draft-only** workflow — never auto-publishing or auto-activating.
- `SEC-701`: Agents cannot execute tools outside `allowed_tools`; `ai.rag_query` strictly isolates `agent_memory_entries` by `organization_id`; vaulted API keys are never persisted in outputs or logs.

## 3. Acceptance Criteria
- `AC-701`: `ai.llm_completion`, `ai.structured_output`, `ai.classify`, and `ai.embeddings` execute against real local HTTP mock provider servers, inject vaulted keys, and record exact integer token & micro-cent rows in `ai_usage_logs`.
- `AC-702`: `ai.agent` executes authorized tools within iteration/token budgets, blocks unauthorized tool calls fail-closed, halts on `approval_required_tools`, and wraps tool output with untrusted-data delimiters.
- `AC-703`: `ai.rag_query` retrieves entries strictly for its own `organization_id` and never leaks another organization's memory.
- `AC-704`: `POST /workflows/ai-draft` produces a DAG-validated workflow definition and, when persisted, saves strictly as `draft` with `published_version_id = None`.
