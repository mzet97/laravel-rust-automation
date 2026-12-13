# SPEC-008: M8 — Advanced Ecosystem, Data Pipelines, WASM Sandbox & n8n Importer

- **Status:** APPROVED
- **Milestone:** M8
- **Updated:** 2026-12-13

## 1. Objective & Scope
Expand the data transformation pipeline catalog with 16 pure/hardened nodes (including XXE-safe XML and ReDoS-safe linear-time Regex), introduce a capability-denied fuel-metered WebAssembly v1 MVP sandbox (`code.wasm_sandbox`) for untrusted user code, and ship an independent MIT-original n8n workflow JSON importer (`POST /workflows/import/n8n`) with detailed conversion reporting and strict draft-only semantics.

## 2. Requirements
- `FR-801`: Implement 16 hardened data pipeline nodes (`rename_fields`, `remove_fields`, `json_parse`, `json_serialize`, `csv_parse`, `csv_export`, `xml_parse`, `aggregate`, `sort`, `deduplicate`, `datetime`, `math`, `text`, `regex`, `validate`, `batch`).
- `FR-802`: Implement `code.wasm_sandbox` executing real standard `.wasm` binary modules with CPU fuel metering, bounded linear memory, bounded stack, and zero host imports (FS/network/credentials denied by default).
- `FR-803`: Implement independent MIT-original n8n JSON importer (`POST /workflows/import/n8n`) generating a full `ConversionReport` (`converted_nodes`, `unsupported_nodes`, `incompatible_fields`, `unconverted_expressions`, `credentials_to_configure`, `semantic_differences`), stripping secrets, and importing strictly as `draft`.
- `SEC-801`: `data.xml_parse` rejects `<!DOCTYPE`, `<!ENTITY`, `SYSTEM`, and `PUBLIC` XXE payloads; `data.regex` uses linear-time bounded `regex::RegexBuilder` (no catastrophic backtracking); `code.wasm_sandbox` rejects any module with host imports, traps on out-of-fuel infinite loops, and traps on out-of-bounds memory access.

## 3. Acceptance Criteria
- `AC-801`: Data pipeline nodes execute deterministically; XXE XML payload is rejected fail-closed; ReDoS-style regex runs in linear time or fails cleanly on size limit.
- `AC-802`: `code.wasm_sandbox` executes a real compiled `.wasm` binary computing arithmetic accurately; rejects a `.wasm` module importing host functions (`ImportDenied`); traps an infinite-loop `.wasm` module via fuel exhaustion (`OutOfFuel`); traps out-of-bounds memory access (`OutOfBoundsMemory`).
- `AC-803`: `POST /workflows/import/n8n` converts a multi-node n8n JSON workflow, strips credentials, lists unsupported nodes and credentials to configure in `ConversionReport`, and imports strictly as `status = "draft"` (`published_version_id = None`).
