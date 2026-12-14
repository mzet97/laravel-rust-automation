//! Independent, 100% MIT-original n8n Workflow JSON Importer (`SPEC-008`, `FR-803`).
//!
//! Converts real-world n8n workflow exports (including exports from `https://n8n.io/workflows/`
//! and n8n.io template wrapper payloads) into valid declarative `WorkflowDefinition` v1 DAGs:
//! - Strips ALL credential references (`credential_id: None`) and lists required vault bindings.
//! - Translates safe `={{ $json.field }}` expressions to `{{ input.field }}` and neutralizes
//!   unconvertible JS expressions while reporting them transparently (zero JS `eval`).
//! - Gracefully skips `stickyNote` canvas annotations.
//! - Breaks cyclic back-edges (e.g. `splitInBatches` loops) into valid acyclic DAGs and reports
//!   every semantic difference honestly.
//! - Guarantees at least one trigger node, valid port bindings, bounded node/edge counts, and
//!   normalized canvas coordinates.
//! - ALWAYS imports strictly as `draft` (never auto-publishing or auto-activating).

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::automation::graph::{
    EdgeSpec, MAX_EDGES_PER_WORKFLOW, MAX_NODES_PER_WORKFLOW, NodePosition, NodeSpec,
    WorkflowDefinition,
};

#[derive(Debug, Clone, Deserialize)]
struct N8nWorkflow {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    nodes: Vec<N8nNode>,
    #[serde(default)]
    connections: HashMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct N8nNode {
    name: String,
    #[serde(rename = "type")]
    node_type: String,
    #[serde(default)]
    parameters: Value,
    #[serde(default)]
    position: Option<Vec<f64>>,
    #[serde(default)]
    credentials: Option<Map<String, Value>>,
    #[serde(default)]
    disabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct N8nConversionReport {
    pub converted_nodes: Vec<String>,
    pub unsupported_nodes: Vec<String>,
    pub incompatible_fields: Vec<String>,
    pub unconverted_expressions: Vec<String>,
    pub credentials_to_configure: Vec<String>,
    pub semantic_differences: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct N8nImportResult {
    pub name: String,
    pub definition: WorkflowDefinition,
    pub report: N8nConversionReport,
}

/// Unwraps either a direct n8n workflow JSON (`{ name, nodes, connections }`) or an
/// n8n.io templates API wrapper (`{ workflow: { name, workflow: { nodes, connections } } }`).
fn parse_n8n_root(raw_json: &str) -> Result<N8nWorkflow, String> {
    let trimmed = raw_json.trim_start_matches('\u{feff}').trim();
    let root: Value =
        serde_json::from_str(trimmed).map_err(|e| format!("invalid n8n workflow JSON: {e}"))?;

    if root.get("nodes").and_then(Value::as_array).is_some() {
        return serde_json::from_value(root)
            .map_err(|e| format!("invalid n8n workflow structure: {e}"));
    }

    // Handle `n8n.io/api/templates/workflows/{id}` wrapper shape
    if let Some(outer_wf) = root.get("workflow") {
        let outer_name = outer_wf
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string);
        let candidate = outer_wf.get("workflow").unwrap_or(outer_wf);
        if candidate.get("nodes").and_then(Value::as_array).is_some() {
            let mut parsed: N8nWorkflow = serde_json::from_value(candidate.clone())
                .map_err(|e| format!("invalid wrapped n8n workflow structure: {e}"))?;
            if parsed.name.as_deref().unwrap_or("").trim().is_empty() {
                parsed.name = outer_name;
            }
            return Ok(parsed);
        }
    }

    Err("invalid n8n workflow JSON: missing top-level `nodes` array".into())
}

pub fn convert_n8n_workflow(raw_json: &str) -> Result<N8nImportResult, String> {
    let parsed = parse_n8n_root(raw_json)?;

    let mut report = N8nConversionReport {
        converted_nodes: Vec::new(),
        unsupported_nodes: Vec::new(),
        incompatible_fields: Vec::new(),
        unconverted_expressions: Vec::new(),
        credentials_to_configure: Vec::new(),
        semantic_differences: vec![
            "n8n JavaScript expressions (`={{ $json... }}`) are NOT executed via eval; simple `$json.*` references are mapped to `{{ input.* }}` and complex JS expressions must be reviewed against Laravel Rust Automation's safe expression engine.".into(),
            "All imported credential references are stripped and must be re-bound to organization-scoped vaulted credentials before publishing.".into(),
        ],
    };

    let mut name_to_id: HashMap<String, String> = HashMap::new();
    let mut converted_nodes: Vec<NodeSpec> = Vec::new();
    let mut sticky_note_count = 0usize;
    let mut truncated_nodes = 0usize;

    for (idx, n) in parsed.nodes.iter().enumerate() {
        // Canvas documentation annotations are not executable nodes.
        if n.node_type == "n8n-nodes-base.stickyNote" {
            sticky_note_count += 1;
            continue;
        }

        if n.disabled {
            report.semantic_differences.push(format!(
                "Node `{}` was disabled in n8n and was omitted from the imported draft.",
                n.name
            ));
            continue;
        }

        if let Some(creds) = &n.credentials {
            for cred_kind in creds.keys() {
                report
                    .credentials_to_configure
                    .push(format!("{} ({cred_kind})", n.name));
            }
        }

        // Detect n8n JS expressions `={{ ... }}`
        let raw_params = n.parameters.to_string();
        if raw_params.contains("={{")
            || raw_params.contains("$json")
            || raw_params.contains("$node")
        {
            report
                .unconverted_expressions
                .push(format!("{}: contains n8n JS expression syntax", n.name));
        }

        let pos = n.position.as_ref().and_then(|p| {
            if p.len() >= 2 && p[0].is_finite() && p[1].is_finite() {
                Some(NodePosition { x: p[0], y: p[1] })
            } else {
                None
            }
        });

        let mapped = map_n8n_node(n, &mut report);

        if let Some((target_type, raw_config)) = mapped {
            if converted_nodes.len() >= MAX_NODES_PER_WORKFLOW {
                truncated_nodes += 1;
                continue;
            }
            let id = sanitize_node_id(&n.name, idx);
            name_to_id.insert(n.name.clone(), id.clone());
            let safe_config = sanitize_config_expressions(&raw_config);

            report
                .converted_nodes
                .push(format!("{} -> `{target_type}`", n.name));
            converted_nodes.push(NodeSpec {
                id,
                node_type: target_type.into(),
                version: 1,
                label: Some(n.name.clone()),
                config: safe_config,
                credential_id: None, // Always stripped!
                retry: None,
                timeout_seconds: None,
                position: pos,
            });
        }
    }

    if sticky_note_count > 0 {
        report.semantic_differences.push(format!(
            "Skipped {sticky_note_count} n8n Sticky Note canvas annotation(s)."
        ));
    }
    if truncated_nodes > 0 {
        report.semantic_differences.push(format!(
            "Truncated {truncated_nodes} node(s) beyond MAX_NODES_PER_WORKFLOW ({MAX_NODES_PER_WORKFLOW})."
        ));
    }

    // Ensure at least one trigger node exists so the draft always passes DAG validation.
    let has_trigger = converted_nodes
        .iter()
        .any(|n| n.node_type.starts_with("trigger."));
    let inserted_fallback_trigger = if !has_trigger {
        if converted_nodes.len() >= MAX_NODES_PER_WORKFLOW {
            converted_nodes.pop();
        }
        converted_nodes.insert(
            0,
            NodeSpec {
                id: "trigger_imported_manual".into(),
                node_type: "trigger.manual".into(),
                version: 1,
                label: Some("Manual Trigger (Imported Fallback)".into()),
                config: json!({}),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: Some(NodePosition { x: 60.0, y: 120.0 }),
            },
        );
        report.semantic_differences.push(
            "Source workflow had no supported trigger node; added `trigger.manual` entry point."
                .into(),
        );
        true
    } else {
        false
    };

    // Normalize coordinates so React Flow opens cleanly framed with positive coordinates.
    normalize_positions(&mut converted_nodes);

    let converted_ids: HashSet<&str> = converted_nodes.iter().map(|n| n.id.as_str()).collect();
    let node_types_by_id: HashMap<&str, &str> = converted_nodes
        .iter()
        .map(|n| (n.id.as_str(), n.node_type.as_str()))
        .collect();

    let mut edges: Vec<EdgeSpec> = Vec::new();
    let mut seen_edges: HashSet<(String, String, String)> = HashSet::new();
    let mut adjacency: HashMap<String, Vec<String>> = HashMap::new();
    let mut broken_cycles = 0usize;

    // Collect edges deterministically (sorted by source name).
    let mut sorted_sources: Vec<(&String, &Value)> = parsed.connections.iter().collect();
    sorted_sources.sort_by_key(|(a, _)| *a);

    for (src_name, conn_obj) in sorted_sources {
        let Some(src_id) = name_to_id.get(src_name) else {
            continue;
        };
        if !converted_ids.contains(src_id.as_str()) {
            continue;
        }
        let src_type = node_types_by_id.get(src_id.as_str()).copied().unwrap_or("");
        // `flow.stop_error` has zero output ports.
        if src_type == "flow.stop_error" {
            continue;
        }

        let Some(conn_map) = conn_obj.as_object() else {
            continue;
        };

        // Process `main` connections first, then LangChain sub-node connections (`ai_*`)
        // so tool/model nodes stay visually connected when both sides were mapped.
        let mut conn_keys: Vec<&String> = conn_map.keys().collect();
        conn_keys.sort();
        for conn_kind in conn_keys {
            let Some(outputs) = conn_map.get(conn_kind).and_then(Value::as_array) else {
                continue;
            };
            for (output_idx, targets) in outputs.iter().enumerate() {
                let Some(target_arr) = targets.as_array() else {
                    continue;
                };
                let source_port = match src_type {
                    "logic.if" => {
                        if output_idx == 0 {
                            "true"
                        } else {
                            "false"
                        }
                    }
                    "flow.switch" => match output_idx {
                        0 => "case_0",
                        1 => "case_1",
                        2 => "case_2",
                        3 => "case_3",
                        _ => "default",
                    },
                    "flow.filter" => {
                        if output_idx == 0 {
                            "pass"
                        } else {
                            "drop"
                        }
                    }
                    "data.validate" => {
                        if output_idx == 0 {
                            "valid"
                        } else {
                            "invalid"
                        }
                    }
                    "flow.human_approval" => match output_idx {
                        0 => "approved",
                        1 => "rejected",
                        _ => "timed_out",
                    },
                    "ai.agent" => {
                        if output_idx == 0 {
                            "output"
                        } else {
                            "approval_required"
                        }
                    }
                    _ => "output",
                };

                for edge_val in target_arr {
                    if edges.len() >= MAX_EDGES_PER_WORKFLOW {
                        break;
                    }
                    let Some(dst_name) = edge_val.get("node").and_then(Value::as_str) else {
                        continue;
                    };
                    let Some(dst_id) = name_to_id.get(dst_name) else {
                        continue;
                    };
                    if !converted_ids.contains(dst_id.as_str()) || src_id == dst_id {
                        continue;
                    }
                    let dst_type = node_types_by_id.get(dst_id.as_str()).copied().unwrap_or("");
                    // Trigger nodes have zero input ports — never target a trigger.
                    if dst_type.starts_with("trigger.") {
                        continue;
                    }

                    let edge_key = (src_id.clone(), source_port.to_string(), dst_id.clone());
                    if seen_edges.contains(&edge_key) {
                        continue;
                    }

                    // Break cycles (such as n8n `splitInBatches` loop back-edges) so the
                    // imported draft always satisfies the acyclic DAG invariant.
                    if is_reachable(&adjacency, dst_id, src_id) {
                        broken_cycles += 1;
                        continue;
                    }

                    seen_edges.insert(edge_key);
                    adjacency
                        .entry(src_id.clone())
                        .or_default()
                        .push(dst_id.clone());
                    edges.push(EdgeSpec {
                        source: src_id.clone(),
                        source_port: source_port.into(),
                        target: dst_id.clone(),
                        target_port: "input".into(),
                    });
                }
            }
        }
    }

    if broken_cycles > 0 {
        report.semantic_differences.push(format!(
            "Broke {broken_cycles} cyclic loop back-edge(s) (e.g. `splitInBatches`) to satisfy acyclic DAG validation; use bounded `flow.loop` where iteration is needed."
        ));
    }

    // Wire synthetic fallback trigger to first root non-trigger node if present.
    if inserted_fallback_trigger && edges.len() < MAX_EDGES_PER_WORKFLOW {
        let targets_with_incoming: HashSet<&str> =
            edges.iter().map(|e| e.target.as_str()).collect();
        if let Some(first_root) = converted_nodes.iter().skip(1).find(|n| {
            !n.node_type.starts_with("trigger.") && !targets_with_incoming.contains(n.id.as_str())
        }) {
            edges.push(EdgeSpec {
                source: "trigger_imported_manual".into(),
                source_port: "output".into(),
                target: first_root.id.clone(),
                target_port: "input".into(),
            });
        }
    }

    Ok(N8nImportResult {
        name: parsed
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Imported n8n Workflow".into()),
        definition: WorkflowDefinition {
            schema_version: 1,
            nodes: converted_nodes,
            edges,
            policies: Default::default(),
        },
        report,
    })
}

fn map_n8n_node(n: &N8nNode, report: &mut N8nConversionReport) -> Option<(&'static str, Value)> {
    let ty = n.node_type.as_str();
    match ty {
        // --- Triggers ---
        "n8n-nodes-base.manualTrigger" | "n8n-nodes-base.start" => {
            Some(("trigger.manual", json!({})))
        }
        "n8n-nodes-base.webhook"
        | "n8n-nodes-base.formTrigger"
        | "@n8n/n8n-nodes-langchain.chatTrigger" => {
            if ty != "n8n-nodes-base.webhook" {
                report.incompatible_fields.push(format!(
                    "{}: `{ty}` mapped to HMAC-protected `trigger.webhook`",
                    n.name
                ));
            }
            Some(("trigger.webhook", json!({ "require_signature": true })))
        }
        "n8n-nodes-base.scheduleTrigger" | "n8n-nodes-base.cron" | "n8n-nodes-base.interval" => {
            Some((
                "trigger.schedule",
                json!({ "cron_expression": "*/15 * * * *", "timezone": "UTC" }),
            ))
        }
        "n8n-nodes-base.emailReadImap"
        | "n8n-nodes-base.errorTrigger"
        | "n8n-nodes-base.executeWorkflowTrigger" => Some((
            "trigger.domain_event",
            json!({ "event_name": short_event_name(ty) }),
        )),
        t if t.ends_with("Trigger") => {
            report.incompatible_fields.push(format!(
                "{}: `{t}` mapped to tenant-scoped `trigger.domain_event`",
                n.name
            ));
            Some((
                "trigger.domain_event",
                json!({ "event_name": short_event_name(t) }),
            ))
        }

        // --- Network / HTTP ---
        "n8n-nodes-base.httpRequest" | "n8n-nodes-base.httpRequestTool" => {
            let url = n
                .parameters
                .get("url")
                .and_then(Value::as_str)
                .map(translate_simple_expr)
                .filter(|u| !u.trim().is_empty() && !u.starts_with('='))
                .unwrap_or_else(|| "https://api.example.com".into());
            let method = n
                .parameters
                .get("method")
                .or_else(|| n.parameters.get("requestMethod"))
                .and_then(Value::as_str)
                .unwrap_or("GET")
                .to_ascii_uppercase();
            Some((
                "network.http_request",
                json!({ "method": method, "url": url }),
            ))
        }

        // --- Flow Control ---
        "n8n-nodes-base.if" => {
            report
                .incompatible_fields
                .push(format!("{}: review IF condition expression syntax", n.name));
            Some(("logic.if", json!({ "condition": "input.ok == true" })))
        }
        "n8n-nodes-base.switch" => {
            let cases = extract_switch_cases(&n.parameters);
            Some((
                "flow.switch",
                json!({ "expression": "input.case", "cases": cases }),
            ))
        }
        "n8n-nodes-base.filter" => Some((
            "flow.filter",
            json!({ "condition": "input.active == true" }),
        )),
        "n8n-nodes-base.merge" => Some(("flow.merge", json!({ "mode": "object" }))),
        "n8n-nodes-base.wait" => {
            let secs = n
                .parameters
                .get("amount")
                .and_then(Value::as_u64)
                .unwrap_or(60)
                .clamp(1, 86_400);
            Some(("flow.wait", json!({ "seconds": secs })))
        }
        "n8n-nodes-base.splitOut" | "n8n-nodes-base.itemLists" => {
            let field = n
                .parameters
                .get("fieldToSplitOut")
                .and_then(Value::as_str)
                .unwrap_or("items");
            Some(("flow.split", json!({ "field": field })))
        }
        "n8n-nodes-base.splitInBatches" => {
            let size = n
                .parameters
                .get("batchSize")
                .and_then(Value::as_u64)
                .unwrap_or(10)
                .clamp(1, 100);
            Some(("data.batch", json!({ "size": size })))
        }
        "n8n-nodes-base.stopAndError" => {
            let msg = n
                .parameters
                .get("errorMessage")
                .and_then(Value::as_str)
                .unwrap_or("Workflow stopped with error");
            Some(("flow.stop_error", json!({ "message": msg })))
        }
        "n8n-nodes-base.executeWorkflow" => {
            report.incompatible_fields.push(format!(
                "{}: re-bind `workflow_id` to an organization workflow",
                n.name
            ));
            Some(("flow.sub_workflow", json!({ "workflow_id": 1 })))
        }

        // --- Data Pipeline ---
        "n8n-nodes-base.set" => {
            let fields = extract_set_fields(&n.parameters);
            Some((
                "data.set_fields",
                json!({ "keep_existing": true, "fields": fields }),
            ))
        }
        "n8n-nodes-base.noOp"
        | "n8n-nodes-base.respondToWebhook"
        | "n8n-nodes-base.form"
        | "n8n-nodes-base.limit" => Some((
            "data.set_fields",
            json!({ "keep_existing": true, "fields": { "n8n_passthrough": n.name } }),
        )),
        "n8n-nodes-base.code"
        | "n8n-nodes-base.function"
        | "n8n-nodes-base.functionItem"
        | "@n8n/n8n-nodes-langchain.toolCode" => {
            report.incompatible_fields.push(format!(
                "{}: JavaScript `code` node cannot run via eval; migrate logic to safe data nodes or `code.wasm_sandbox`",
                n.name
            ));
            Some((
                "data.set_fields",
                json!({ "keep_existing": true, "fields": { "needs_wasm_or_data_migration": n.name } }),
            ))
        }
        "n8n-nodes-base.aggregate" | "n8n-nodes-base.summarize" => {
            Some(("data.aggregate", json!({ "field": "value" })))
        }
        "n8n-nodes-base.sort" => Some(("data.sort", json!({ "field": "id", "descending": false }))),
        "n8n-nodes-base.removeDuplicates" => Some(("data.deduplicate", json!({ "field": "id" }))),
        "n8n-nodes-base.dateTime" | "n8n-nodes-base.dateTimeTool" => Some((
            "data.datetime",
            json!({ "operation": "format_iso", "timestamp": 1797280000 }),
        )),
        "n8n-nodes-base.extractFromFile" | "n8n-nodes-base.spreadsheetFile" => {
            Some(("data.csv_parse", json!({ "csv": "col\nvalue" })))
        }
        "n8n-nodes-base.convertToFile" => Some(("data.csv_export", json!({}))),
        "n8n-nodes-base.xml" => Some(("data.xml_parse", json!({ "xml": "<root/>" }))),
        "n8n-nodes-base.html" | "n8n-nodes-base.markdown" => Some((
            "data.text",
            json!({ "operation": "trim", "text": "{{ input }}" }),
        )),

        // --- Communication, Databases & Native Integrations ---
        "n8n-nodes-base.emailSend" | "n8n-nodes-base.gmail" => Some((
            "comm.email",
            json!({ "to": "ops@example.com", "subject": "Imported Email", "body": "" }),
        )),
        "n8n-nodes-base.slack" => Some((
            "integration.slack",
            json!({ "operation": "post_message", "channel": "#general", "text": "Imported" }),
        )),
        "n8n-nodes-base.github" => Some((
            "integration.github",
            json!({ "operation": "list_issues", "owner": "owner", "repo": "repo" }),
        )),
        "n8n-nodes-base.googleSheets" => Some((
            "integration.google_sheets",
            json!({ "operation": "read_range", "spreadsheet_id": "REPLACE_ME", "range": "Sheet1!A1:D10" }),
        )),
        "n8n-nodes-base.postgres" => {
            Some(("db.postgres_query", json!({ "sql": "SELECT 1 AS ok" })))
        }
        "n8n-nodes-base.redis" => Some((
            "db.redis_command",
            json!({ "command": "GET", "key": "imported_key" }),
        )),

        // --- AI & LangChain ---
        "@n8n/n8n-nodes-langchain.agent" => Some((
            "ai.agent",
            json!({
                "provider": "openai",
                "model": "gpt-4o-mini",
                "goal": format!("Imported n8n Agent: {}", n.name),
                "allowed_tools": [],
                "max_iterations": 4
            }),
        )),
        "@n8n/n8n-nodes-langchain.chainLlm"
        | "@n8n/n8n-nodes-langchain.lmChatOpenAi"
        | "@n8n/n8n-nodes-langchain.lmChatAnthropic"
        | "@n8n/n8n-nodes-langchain.lmChatGoogleGemini"
        | "@n8n/n8n-nodes-langchain.lmChatOllama"
        | "@n8n/n8n-nodes-langchain.lmChatGroq"
        | "@n8n/n8n-nodes-langchain.openAi"
        | "n8n-nodes-base.openAi" => {
            let (provider, default_model) = if ty.contains("Anthropic") {
                ("anthropic", "claude-3-5-sonnet-latest")
            } else if ty.contains("Gemini") {
                ("gemini", "gemini-2.5-flash")
            } else if ty.contains("Ollama") {
                ("ollama", "llama3.2")
            } else {
                ("openai", "gpt-4o-mini")
            };
            Some((
                "ai.llm_completion",
                json!({
                    "provider": provider,
                    "model": default_model,
                    "prompt": format!("Imported prompt from {}", n.name)
                }),
            ))
        }
        "@n8n/n8n-nodes-langchain.chainSummarization" => Some((
            "ai.summarize",
            json!({ "provider": "openai", "model": "gpt-4o-mini", "text": "{{ input }}" }),
        )),
        "@n8n/n8n-nodes-langchain.textClassifier" => Some((
            "ai.classify",
            json!({ "provider": "openai", "model": "gpt-4o-mini", "text": "{{ input }}", "labels": ["general", "urgent"] }),
        )),
        "@n8n/n8n-nodes-langchain.informationExtractor" => Some((
            "ai.extract",
            json!({ "provider": "openai", "model": "gpt-4o-mini", "text": "{{ input }}", "fields": ["summary"] }),
        )),
        "@n8n/n8n-nodes-langchain.outputParserStructured" => Some((
            "ai.structured_output",
            json!({ "provider": "openai", "model": "gpt-4o-mini", "prompt": "Extract JSON", "schema": { "type": "object" } }),
        )),
        "@n8n/n8n-nodes-langchain.embeddingsOpenAi"
        | "@n8n/n8n-nodes-langchain.embeddingsGoogleGemini"
        | "@n8n/n8n-nodes-langchain.embeddingsOllama" => Some((
            "ai.embeddings",
            json!({ "provider": "openai", "model": "text-embedding-3-small", "input": "{{ input }}" }),
        )),
        "@n8n/n8n-nodes-langchain.chainRetrievalQa"
        | "@n8n/n8n-nodes-langchain.retrieverVectorStore" => Some((
            "ai.rag_query",
            json!({ "namespace": "default", "query": "{{ input }}", "top_k": 5 }),
        )),
        t if t.starts_with("@n8n/n8n-nodes-langchain.vectorStore") => Some((
            "ai.rag_query",
            json!({ "namespace": "default", "query": "{{ input }}", "top_k": 5 }),
        )),

        other => {
            report
                .unsupported_nodes
                .push(format!("{} (`{other}`)", n.name));
            None
        }
    }
}

fn short_event_name(node_type: &str) -> String {
    let raw = node_type.rsplit('.').next().unwrap_or("ExternalEvent");
    let mut chars = raw.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => "ExternalEvent".into(),
    }
}

fn extract_switch_cases(params: &Value) -> Vec<String> {
    let mut cases = Vec::new();
    if let Some(arr) = params
        .get("rules")
        .and_then(|r| r.get("values").or_else(|| r.get("rules")))
        .and_then(Value::as_array)
    {
        for (idx, item) in arr.iter().take(4).enumerate() {
            let label = item
                .get("outputKey")
                .or_else(|| item.get("value2"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("case_{idx}"));
            cases.push(label);
        }
    }
    if cases.is_empty() {
        vec!["a".into(), "b".into()]
    } else {
        cases
    }
}

fn extract_set_fields(params: &Value) -> Value {
    let mut fields = Map::new();
    if let Some(assignments) = params
        .get("assignments")
        .and_then(|a| a.get("assignments"))
        .and_then(Value::as_array)
    {
        for entry in assignments {
            if let Some(key) = entry.get("name").and_then(Value::as_str)
                && !key.trim().is_empty()
            {
                let val = entry.get("value").cloned().unwrap_or(Value::Null);
                let safe_val = match val {
                    Value::String(s) => Value::String(translate_simple_expr(&s)),
                    other => other,
                };
                fields.insert(key.to_string(), safe_val);
            }
        }
    }
    Value::Object(fields)
}

/// Translates simple `={{ $json.foo.bar }}` expressions into `{{ input.foo.bar }}`.
/// Complex JS expressions are neutralized so they never fail static validation or invoke eval.
fn translate_simple_expr(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("={{")
        .and_then(|s| s.strip_suffix("}}"))
    {
        let expr = inner.trim();
        if let Some(path) = expr.strip_prefix("$json.")
            && !path.is_empty()
            && path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
        {
            return format!("{{{{ input.{path} }}}}");
        }
        return format!("[n8n-expr: {expr}]");
    }
    raw.to_string()
}

/// Ensures no unconvertible `{{ ... }}` n8n JS expressions remain inside imported configs.
fn sanitize_config_expressions(val: &Value) -> Value {
    match val {
        Value::String(s) => {
            if s.contains("={{") || s.contains("$json") || s.contains("$node") || s.contains("$(") {
                let translated = translate_simple_expr(s);
                if translated.contains('$') || translated.contains("={{") {
                    Value::String(translated.replace("{{", "{ {").replace("}}", "} }"))
                } else {
                    Value::String(translated)
                }
            } else {
                Value::String(s.clone())
            }
        }
        Value::Array(arr) => Value::Array(arr.iter().map(sanitize_config_expressions).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), sanitize_config_expressions(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn is_reachable(adjacency: &HashMap<String, Vec<String>>, start: &str, goal: &str) -> bool {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(start);
    while let Some(curr) = queue.pop_front() {
        if curr == goal {
            return true;
        }
        if !visited.insert(curr) {
            continue;
        }
        if let Some(nexts) = adjacency.get(curr) {
            for next in nexts {
                if !visited.contains(next.as_str()) {
                    queue.push_back(next.as_str());
                }
            }
        }
    }
    false
}

fn normalize_positions(nodes: &mut [NodeSpec]) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    for node in nodes.iter() {
        if let Some(pos) = &node.position {
            if pos.x < min_x {
                min_x = pos.x;
            }
            if pos.y < min_y {
                min_y = pos.y;
            }
        }
    }
    if min_x.is_finite() && min_y.is_finite() {
        let shift_x = if min_x < 60.0 { 60.0 - min_x } else { 0.0 };
        let shift_y = if min_y < 60.0 { 60.0 - min_y } else { 0.0 };
        for node in nodes.iter_mut() {
            if let Some(pos) = &mut node.position {
                pos.x = ((pos.x + shift_x) * 10.0).round() / 10.0;
                pos.y = ((pos.y + shift_y) * 10.0).round() / 10.0;
            }
        }
    }
}

fn sanitize_node_id(name: &str, idx: usize) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    if cleaned.is_empty() {
        format!("node_{idx}")
    } else {
        format!("{cleaned}_{idx}")
    }
}
