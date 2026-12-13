//! Declarative AI Workflow Builder (`FR-705`, `AC-704`).
//!
//! Translates natural-language intent into a validated `WorkflowDefinition` v1 JSON
//! preview and strictly draft-only persistence — NEVER auto-publishing or auto-activating.

use serde::Serialize;
use serde_json::json;

use crate::automation::graph::validator::{ValidationIssue, validate_graph};
use crate::automation::graph::{EdgeSpec, NodePosition, NodeSpec, WorkflowDefinition};
use crate::automation::runtime::NodeRegistry;

#[derive(Debug, Clone, Serialize)]
pub struct GeneratedWorkflowPreview {
    pub name: String,
    pub description: String,
    pub definition: WorkflowDefinition,
    pub valid: bool,
    pub validation_issues: Vec<ValidationIssue>,
    pub draft_only: bool,
    pub requires_human_confirmation: bool,
}

/// Builds a declarative, DAG-validated `WorkflowDefinition` from natural-language intent
/// using the registered node catalog. Always marks the result as `draft_only = true`
/// and `requires_human_confirmation = true`.
pub fn generate_workflow_preview(prompt: &str) -> GeneratedWorkflowPreview {
    let lower = prompt.to_ascii_lowercase();
    let mut nodes: Vec<NodeSpec> = Vec::new();
    let mut edges: Vec<EdgeSpec> = Vec::new();

    // 1. Choose trigger from intent
    let trigger_type = if lower.contains("webhook") || lower.contains("http hook") {
        "trigger.webhook"
    } else if lower.contains("schedule")
        || lower.contains("cron")
        || lower.contains("daily")
        || lower.contains("every ")
    {
        "trigger.schedule"
    } else if lower.contains("order") || lower.contains("event") || lower.contains("pedido") {
        "trigger.domain_event"
    } else {
        "trigger.manual"
    };

    nodes.push(NodeSpec {
        id: "trigger_1".into(),
        node_type: trigger_type.into(),
        version: 1,
        label: Some("Trigger".into()),
        config: if trigger_type == "trigger.domain_event" {
            json!({ "event_name": "OrderCreated" })
        } else {
            json!({})
        },
        credential_id: None,
        retry: None,
        timeout_seconds: None,
        position: Some(NodePosition { x: 60.0, y: 120.0 }),
    });

    let mut last_id = "trigger_1".to_string();
    let mut x = 320.0;

    // 2. Optional HTTP step
    if lower.contains("http") || lower.contains("api") || lower.contains("fetch") {
        let id = "http_1".to_string();
        nodes.push(NodeSpec {
            id: id.clone(),
            node_type: "network.http_request".into(),
            version: 1,
            label: Some("HTTP Request".into()),
            config: json!({ "method": "GET", "url": "https://api.example.com/resource" }),
            credential_id: None,
            retry: None,
            timeout_seconds: Some(15),
            position: Some(NodePosition { x, y: 120.0 }),
        });
        edges.push(EdgeSpec {
            source: last_id,
            source_port: "output".into(),
            target: id.clone(),
            target_port: "input".into(),
        });
        last_id = id;
        x += 260.0;
    }

    // 3. Optional conditional branch
    if lower.contains("if ")
        || lower.contains("check")
        || lower.contains("verifique")
        || lower.contains("approve")
        || lower.contains("aprov")
    {
        let if_id = "if_1".to_string();
        nodes.push(NodeSpec {
            id: if_id.clone(),
            node_type: "logic.if".into(),
            version: 1,
            label: Some("Check Condition".into()),
            config: json!({ "condition": "input.approved == true" }),
            credential_id: None,
            retry: None,
            timeout_seconds: None,
            position: Some(NodePosition { x, y: 120.0 }),
        });
        edges.push(EdgeSpec {
            source: last_id,
            source_port: "output".into(),
            target: if_id.clone(),
            target_port: "input".into(),
        });
        x += 260.0;

        let true_action =
            if lower.contains("email") || lower.contains("notifi") || lower.contains("confirm") {
                NodeSpec {
                    id: "notify_ok".into(),
                    node_type: "comm.email".into(),
                    version: 1,
                    label: Some("Send Confirmation".into()),
                    config: json!({
                        "to": "{{ input.email ?? 'ops@example.com' }}",
                        "subject": "Workflow Notification",
                        "body": "Automated confirmation generated from draft workflow."
                    }),
                    credential_id: None,
                    retry: None,
                    timeout_seconds: None,
                    position: Some(NodePosition { x, y: 40.0 }),
                }
            } else {
                NodeSpec {
                    id: "branch_ok".into(),
                    node_type: "data.set_fields".into(),
                    version: 1,
                    label: Some("Approved Path".into()),
                    config: json!({ "fields": { "status": "approved" } }),
                    credential_id: None,
                    retry: None,
                    timeout_seconds: None,
                    position: Some(NodePosition { x, y: 40.0 }),
                }
            };

        let false_action = NodeSpec {
            id: "branch_fallback".into(),
            node_type: "data.set_fields".into(),
            version: 1,
            label: Some("Fallback Path".into()),
            config: json!({ "fields": { "status": "needs_review" } }),
            credential_id: None,
            retry: None,
            timeout_seconds: None,
            position: Some(NodePosition { x, y: 210.0 }),
        };

        let true_id = true_action.id.clone();
        let false_id = false_action.id.clone();
        nodes.push(true_action);
        nodes.push(false_action);
        edges.push(EdgeSpec {
            source: if_id.clone(),
            source_port: "true".into(),
            target: true_id,
            target_port: "input".into(),
        });
        edges.push(EdgeSpec {
            source: if_id,
            source_port: "false".into(),
            target: false_id,
            target_port: "input".into(),
        });
    } else {
        let step_id = "transform_1".to_string();
        nodes.push(NodeSpec {
            id: step_id.clone(),
            node_type: "data.set_fields".into(),
            version: 1,
            label: Some("Process Payload".into()),
            config: json!({ "fields": { "processed": true } }),
            credential_id: None,
            retry: None,
            timeout_seconds: None,
            position: Some(NodePosition { x, y: 120.0 }),
        });
        edges.push(EdgeSpec {
            source: last_id,
            source_port: "output".into(),
            target: step_id,
            target_port: "input".into(),
        });
    }

    let definition = WorkflowDefinition {
        schema_version: 1,
        nodes,
        edges,
        policies: Default::default(),
    };

    let registry = NodeRegistry::with_builtin_nodes();
    let (valid, validation_issues) = match validate_graph(&definition, &registry) {
        Ok(_) => (true, Vec::new()),
        Err(issues) => (false, issues),
    };

    let short_title: String = prompt.trim().chars().take(60).collect();
    GeneratedWorkflowPreview {
        name: if short_title.is_empty() {
            "AI Generated Draft".into()
        } else {
            format!("AI Draft: {short_title}")
        },
        description: format!(
            "Draft generated from natural-language intent: {}",
            prompt.trim()
        ),
        definition,
        valid,
        validation_issues,
        draft_only: true,
        requires_human_confirmation: true,
    }
}
