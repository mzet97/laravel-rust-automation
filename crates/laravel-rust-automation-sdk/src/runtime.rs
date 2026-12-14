//! Core `AutomationNode` trait, `NodeRegistry`, and pure built-in nodes.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use thiserror::Error;

use crate::expressions::{EvalScope, eval_expression, is_truthy, resolve_value};
use crate::graph::RetryPolicy;

pub type NodeFuture<'a> =
    Pin<Box<dyn Future<Output = Result<NodeOutput, NodeExecError>> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideEffectClass {
    Pure,
    ReadOnlyExternal,
    MutatingExternal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortDescriptor {
    pub name: String,
    pub label: String,
}

impl PortDescriptor {
    pub fn new(name: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeDescriptor {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub version: u32,
    pub input_ports: Vec<PortDescriptor>,
    pub output_ports: Vec<PortDescriptor>,
    pub config_schema: Value,
    pub side_effect: SideEffectClass,
    pub default_retry: RetryPolicy,
    pub default_timeout_seconds: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeOutput {
    pub port: String,
    pub data: Value,
}

impl NodeOutput {
    pub fn primary(data: Value) -> Self {
        Self {
            port: "output".to_string(),
            data,
        }
    }

    pub fn on_port(port: impl Into<String>, data: Value) -> Self {
        Self {
            port: port.into(),
            data,
        }
    }
}

#[derive(Debug, Error)]
pub enum NodeExecError {
    #[error("{0}")]
    Retryable(String),
    #[error("{0}")]
    Fatal(String),
}

#[derive(Debug, Clone)]
pub struct NodeExecutionContext {
    pub organization_id: i64,
    pub workflow_id: i64,
    pub execution_id: i64,
    pub node_id: String,
    pub credential_id: Option<i64>,
    pub idempotency_key: String,
    pub timeout_seconds: u32,
    pub scope: EvalScope,
}

pub trait AutomationNode: Send + Sync {
    fn descriptor(&self) -> NodeDescriptor;

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a>;
}

#[derive(Default)]
pub struct NodeRegistry {
    nodes: BTreeMap<(String, u32), Arc<dyn AutomationNode>>,
}

impl NodeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry pre-populated with pure framework-agnostic triggers, flow
    /// control, and transformation nodes.
    pub fn with_core_nodes() -> Self {
        let mut registry = Self::default();
        registry.register(ManualTriggerNode);
        registry.register(DomainEventTriggerNode);
        registry.register(SetFieldsNode);
        registry.register(JsonTransformNode);
        registry.register(IfNode);
        registry.register(MergeNode);
        registry
    }

    pub fn register<N: AutomationNode + 'static>(&mut self, node: N) {
        let desc = node.descriptor();
        self.nodes.insert((desc.id, desc.version), Arc::new(node));
    }

    pub fn get(&self, id: &str, version: u32) -> Option<Arc<dyn AutomationNode>> {
        self.nodes.get(&(id.to_string(), version)).cloned()
    }

    pub fn descriptor(&self, id: &str, version: u32) -> Option<NodeDescriptor> {
        self.nodes
            .get(&(id.to_string(), version))
            .map(|n| n.descriptor())
    }

    pub fn catalog(&self) -> Vec<NodeDescriptor> {
        self.nodes.values().map(|n| n.descriptor()).collect()
    }
}

pub struct ManualTriggerNode;
impl AutomationNode for ManualTriggerNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "trigger.manual".into(),
            name: "Manual Trigger".into(),
            category: "trigger".into(),
            description: "Starts a workflow manually with an optional JSON payload.".into(),
            version: 1,
            input_ports: vec![],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({ "type": "object" }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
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
            description: "Starts a workflow from a host application domain event.".into(),
            version: 1,
            input_ports: vec![],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": { "event_name": { "type": "string" } }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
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

pub struct SetFieldsNode;
impl AutomationNode for SetFieldsNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "data.set_fields".into(),
            name: "Set Fields".into(),
            category: "data".into(),
            description: "Sets or merges JSON fields using safe {{ ... }} expressions.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "keep_existing": { "type": "boolean" },
                    "fields": { "type": "object" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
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
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let keep = resolved
                .get("keep_existing")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let mut out = if keep {
                input.as_object().cloned().unwrap_or_default()
            } else {
                Map::new()
            };
            if let Some(fields) = resolved.get("fields").and_then(Value::as_object) {
                for (k, v) in fields {
                    out.insert(k.clone(), v.clone());
                }
            }
            Ok(NodeOutput::primary(Value::Object(out)))
        })
    }
}

pub struct JsonTransformNode;
impl AutomationNode for JsonTransformNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "data.json_transform".into(),
            name: "JSON Transform".into(),
            category: "data".into(),
            description: "Builds a new JSON payload from a template using safe expressions.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": { "template": {} }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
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
            let template = config.get("template").cloned().unwrap_or(Value::Null);
            let resolved = resolve_value(&template, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            Ok(NodeOutput::primary(resolved))
        })
    }
}

pub struct IfNode;
impl AutomationNode for IfNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "logic.if".into(),
            name: "IF Condition".into(),
            category: "flow".into(),
            description: "Routes execution to `true` or `false` branch based on an expression."
                .into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![
                PortDescriptor::new("true", "True"),
                PortDescriptor::new("false", "False"),
            ],
            config_schema: json!({
                "type": "object",
                "properties": { "condition": { "type": "string" } }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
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
                .get("condition")
                .and_then(Value::as_str)
                .unwrap_or("false");
            let evaluated = eval_expression(expr, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let matched = is_truthy(&evaluated);
            let port = if matched { "true" } else { "false" };
            Ok(NodeOutput::on_port(
                port,
                json!({ "matched": matched, "input": input }),
            ))
        })
    }
}

pub struct MergeNode;
impl AutomationNode for MergeNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "flow.merge".into(),
            name: "Merge Branches".into(),
            category: "flow".into(),
            description: "Merges outputs from multiple upstream branches.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({ "type": "object" }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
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
