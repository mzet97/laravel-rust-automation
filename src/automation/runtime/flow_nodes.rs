//! Built-in M4 Trigger and Flow Control Nodes:
//! - Triggers: `trigger.webhook`, `trigger.schedule`, `trigger.domain_event`
//! - Flow control: `flow.switch`, `flow.filter`, `flow.split`, `flow.merge`,
//!   `flow.wait`, `flow.human_approval`, `flow.loop`, `flow.sub_workflow`, `flow.stop_error`.

use serde_json::{Map, Value, json};

use crate::automation::expressions::{EvalScope, eval_expression, is_truthy, resolve_value};
use crate::automation::graph::RetryPolicy;
use crate::automation::runtime::{
    AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture, NodeOutput,
    PortDescriptor, SideEffectClass,
};

pub const MAX_LOOP_ITERATIONS: usize = 100;
pub const MAX_SPLIT_ITEMS: usize = 100;
pub const MAX_WAIT_SECONDS: u32 = 86_400;
pub const MAX_APPROVAL_TIMEOUT_SECONDS: u32 = 604_800;

fn default_pure_retry() -> RetryPolicy {
    RetryPolicy {
        max_attempts: 1,
        backoff_seconds: vec![1],
    }
}

fn eval_cond_or_expr(raw: &str, scope: &EvalScope) -> Result<Value, NodeExecError> {
    let trimmed = raw.trim();
    if trimmed.starts_with("{{") && trimmed.ends_with("}}") {
        resolve_value(&Value::String(trimmed.to_string()), scope)
    } else {
        eval_expression(trimmed, scope)
    }
    .map_err(|e| NodeExecError::Fatal(e.to_string()))
}

// ---------------------------------------------------------------------------
// Triggers: webhook, schedule, domain_event
// ---------------------------------------------------------------------------

pub struct WebhookTriggerNode;

impl AutomationNode for WebhookTriggerNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "trigger.webhook".into(),
            name: "Webhook Trigger".into(),
            category: "trigger".into(),
            description: "Starts a workflow when an authenticated HTTP webhook is received.".into(),
            version: 1,
            input_ports: vec![],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "require_signature": { "type": "boolean", "default": true }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        _config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move { Ok(NodeOutput::primary(input)) })
    }
}

pub struct ScheduleTriggerNode;

impl AutomationNode for ScheduleTriggerNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "trigger.schedule".into(),
            name: "Schedule Trigger".into(),
            category: "trigger".into(),
            description: "Starts a workflow on a configured cron schedule.".into(),
            version: 1,
            input_ports: vec![],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "cron_expression": { "type": "string", "default": "*/5 * * * *" },
                    "timezone": { "type": "string", "default": "UTC" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        _config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move { Ok(NodeOutput::primary(input)) })
    }
}

pub struct DomainEventTriggerNode;

impl AutomationNode for DomainEventTriggerNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "trigger.domain_event".into(),
            name: "Domain Event Trigger".into(),
            category: "trigger".into(),
            description: "Starts a workflow when a tenant-scoped domain event is emitted.".into(),
            version: 1,
            input_ports: vec![],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "event_name": { "type": "string" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        _config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move { Ok(NodeOutput::primary(input)) })
    }
}

// ---------------------------------------------------------------------------
// Flow control: switch, filter, split, merge, wait, human_approval, loop,
// sub_workflow, stop_error
// ---------------------------------------------------------------------------

pub struct SwitchNode;

impl AutomationNode for SwitchNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.switch".into(),
            name: "Switch".into(),
            category: "flow".into(),
            description: "Routes execution to one of up to 4 case ports or `default`.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![
                PortDescriptor::new("case_0", "Case 0"),
                PortDescriptor::new("case_1", "Case 1"),
                PortDescriptor::new("case_2", "Case 2"),
                PortDescriptor::new("case_3", "Case 3"),
                PortDescriptor::new("default", "Default"),
            ],
            config_schema: json!({
                "type": "object",
                "required": ["expression", "cases"],
                "properties": {
                    "expression": { "type": "string" },
                    "cases": { "type": "array", "maxItems": 4 }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let expr = config
                .get("expression")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`flow.switch` requires a string `expression`".into())
                })?;
            let cases = config
                .get("cases")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`flow.switch` requires a `cases` array".into())
                })?;

            let value = eval_cond_or_expr(expr, &ctx.scope)?;
            let mut matched_port = "default".to_string();
            for (idx, case_val) in cases.iter().take(4).enumerate() {
                if case_val == &value {
                    matched_port = format!("case_{idx}");
                    break;
                }
            }

            Ok(NodeOutput::on_port(
                matched_port.clone(),
                json!({
                    "matched_port": matched_port,
                    "value": value,
                    "input": input,
                }),
            ))
        })
    }
}

pub struct FilterNode;

impl AutomationNode for FilterNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.filter".into(),
            name: "Filter".into(),
            category: "flow".into(),
            description: "Continues on `pass` when condition is truthy, otherwise `drop`.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![
                PortDescriptor::new("pass", "Pass"),
                PortDescriptor::new("drop", "Drop"),
            ],
            config_schema: json!({
                "type": "object",
                "required": ["condition"],
                "properties": {
                    "condition": { "type": "string" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let cond = config
                .get("condition")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`flow.filter` requires a string `condition`".into())
                })?;
            let evaluated = eval_cond_or_expr(cond, &ctx.scope)?;
            let passed = is_truthy(&evaluated);
            let port = if passed { "pass" } else { "drop" };
            Ok(NodeOutput::on_port(
                port,
                json!({
                    "passed": passed,
                    "input": input,
                }),
            ))
        })
    }
}

pub struct SplitNode;

impl AutomationNode for SplitNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.split".into(),
            name: "Split / Fan-Out".into(),
            category: "flow".into(),
            description:
                "Extracts a bounded array (up to 100 items) for fan-out downstream branches.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "items_expression": { "type": "string" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let items_val =
                if let Some(expr) = config.get("items_expression").and_then(Value::as_str) {
                    eval_cond_or_expr(expr, &ctx.scope)?
                } else if input.is_array() {
                    input
                } else if let Some(arr) = input.get("items") {
                    arr.clone()
                } else {
                    Value::Array(vec![input])
                };

            let items = items_val.as_array().ok_or_else(|| {
                NodeExecError::Fatal("`flow.split` resolved value must be a JSON array".into())
            })?;

            if items.len() > MAX_SPLIT_ITEMS {
                return Err(NodeExecError::Fatal(format!(
                    "`flow.split` array length {} exceeds maximum of {MAX_SPLIT_ITEMS}",
                    items.len()
                )));
            }

            Ok(NodeOutput::primary(json!({
                "items": items,
                "count": items.len(),
            })))
        })
    }
}

pub struct MergeNode;

impl AutomationNode for MergeNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.merge".into(),
            name: "Merge / Fan-In".into(),
            category: "flow".into(),
            description: "Combines outputs from multiple active upstream branches.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["object", "array"], "default": "object" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let mode = config
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("object");

            let branches = input
                .get("branches")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();

            if mode == "array" {
                let items = input
                    .get("items")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_else(|| branches.values().cloned().collect());
                return Ok(NodeOutput::primary(json!({
                    "mode": "array",
                    "count": items.len(),
                    "items": items,
                })));
            }

            let mut merged = Map::new();
            for (branch_id, val) in &branches {
                if let Some(obj) = val.as_object() {
                    for (k, v) in obj {
                        merged.insert(k.clone(), v.clone());
                    }
                } else {
                    merged.insert(branch_id.clone(), val.clone());
                }
            }

            Ok(NodeOutput::primary(json!({
                "mode": "object",
                "branches": branches,
                "merged": merged,
            })))
        })
    }
}

pub struct WaitNode;

impl AutomationNode for WaitNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.wait".into(),
            name: "Durable Wait".into(),
            category: "flow".into(),
            description: "Suspends the durable workflow for a configured number of seconds using native workflow sleep.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["seconds"],
                "properties": {
                    "seconds": { "type": "integer", "minimum": 1, "maximum": 86400 }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 30,
        }
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let seconds = config
                .get("seconds")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .clamp(1, u64::from(MAX_WAIT_SECONDS));
            Ok(NodeOutput::primary(json!({
                "waited_seconds": seconds,
                "input": input,
            })))
        })
    }
}

pub struct HumanApprovalNode;

impl AutomationNode for HumanApprovalNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.human_approval".into(),
            name: "Human Approval".into(),
            category: "flow".into(),
            description: "Pauses durable execution until an authorized organization operator approves or rejects, or until timeout.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![
                PortDescriptor::new("approved", "Approved"),
                PortDescriptor::new("rejected", "Rejected"),
                PortDescriptor::new("timed_out", "Timed Out"),
            ],
            config_schema: json!({
                "type": "object",
                "required": ["prompt"],
                "properties": {
                    "prompt": { "type": "string" },
                    "timeout_seconds": { "type": "integer", "minimum": 60, "maximum": 604800, "default": 3600 }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 30,
        }
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        _config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            Err(NodeExecError::Fatal(
                "`flow.human_approval` must run inside the durable workflow runtime".into(),
            ))
        })
    }
}

pub struct LoopNode;

impl AutomationNode for LoopNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.loop".into(),
            name: "Bounded Loop".into(),
            category: "flow".into(),
            description: "Iterates deterministically over an array (max 100 iterations) and projects each item using a template.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "items_expression": { "type": "string" },
                    "max_iterations": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 },
                    "strict_limit": { "type": "boolean", "default": true },
                    "item_template": {}
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 15,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let max_iterations = config
                .get("max_iterations")
                .and_then(Value::as_u64)
                .map(|v| usize::try_from(v).unwrap_or(MAX_LOOP_ITERATIONS))
                .unwrap_or(25)
                .clamp(1, MAX_LOOP_ITERATIONS);

            let strict_limit = config
                .get("strict_limit")
                .and_then(Value::as_bool)
                .unwrap_or(true);

            let raw_items =
                if let Some(expr) = config.get("items_expression").and_then(Value::as_str) {
                    eval_cond_or_expr(expr, &ctx.scope)?
                } else if input.is_array() {
                    input
                } else if let Some(arr) = input.get("items") {
                    arr.clone()
                } else {
                    return Err(NodeExecError::Fatal(
                        "`flow.loop` requires an array input or `items_expression`".into(),
                    ));
                };

            let items = raw_items.as_array().ok_or_else(|| {
                NodeExecError::Fatal("`flow.loop` target must resolve to an array".into())
            })?;

            if items.len() > max_iterations && strict_limit {
                return Err(NodeExecError::Fatal(format!(
                    "`flow.loop` received {} items, exceeding max_iterations ({max_iterations})",
                    items.len()
                )));
            }

            let mut results = Vec::with_capacity(items.len().min(max_iterations));
            for (index, item) in items.iter().take(max_iterations).enumerate() {
                if let Some(tpl) = config.get("item_template") {
                    let mut iter_scope = ctx.scope.clone();
                    iter_scope.variables = json!({
                        "item": item,
                        "index": index,
                    });
                    let projected = resolve_value(tpl, &iter_scope)
                        .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
                    results.push(projected);
                } else {
                    results.push(item.clone());
                }
            }

            Ok(NodeOutput::primary(json!({
                "iterations": results.len(),
                "results": results,
            })))
        })
    }
}

pub struct SubWorkflowNode;

impl AutomationNode for SubWorkflowNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.sub_workflow".into(),
            name: "Sub-Workflow".into(),
            category: "flow".into(),
            description: "Executes a published child workflow within the same organization (max nesting depth 5).".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["workflow_id"],
                "properties": {
                    "workflow_id": { "type": "integer" },
                    "input_template": {}
                }
            }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 60,
        }
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        _config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            Err(NodeExecError::Fatal(
                "`flow.sub_workflow` must run inside the durable workflow runtime".into(),
            ))
        })
    }
}

pub struct StopErrorNode;

impl AutomationNode for StopErrorNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.stop_error".into(),
            name: "Stop and Error".into(),
            category: "flow".into(),
            description: "Aborts the current execution with a fatal, non-retryable error message."
                .into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![],
            config_schema: json!({
                "type": "object",
                "required": ["message"],
                "properties": {
                    "message": { "type": "string" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: default_pure_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let raw_msg = config
                .get("message")
                .cloned()
                .unwrap_or_else(|| Value::String("Workflow stopped by flow.stop_error".into()));
            let resolved = resolve_value(&raw_msg, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let msg = match resolved {
                Value::String(s) => s,
                other => other.to_string(),
            };
            Err(NodeExecError::Fatal(msg))
        })
    }
}
