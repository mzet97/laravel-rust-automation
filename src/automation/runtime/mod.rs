pub mod data_nodes;
pub mod flow_nodes;
pub mod nodes;

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::automation::expressions::EvalScope;
use crate::automation::graph::RetryPolicy;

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
    pub fn with_builtin_nodes() -> Self {
        let mut registry = Self::default();
        registry.register(nodes::ManualTriggerNode);
        registry.register(nodes::SetFieldsNode);
        registry.register(nodes::JsonTransformNode);
        registry.register(nodes::IfNode);
        registry.register(nodes::HttpRequestNode);
        registry.register(flow_nodes::WebhookTriggerNode);
        registry.register(flow_nodes::ScheduleTriggerNode);
        registry.register(flow_nodes::DomainEventTriggerNode);
        registry.register(flow_nodes::SwitchNode);
        registry.register(flow_nodes::FilterNode);
        registry.register(flow_nodes::SplitNode);
        registry.register(flow_nodes::MergeNode);
        registry.register(flow_nodes::WaitNode);
        registry.register(flow_nodes::HumanApprovalNode);
        registry.register(flow_nodes::LoopNode);
        registry.register(flow_nodes::SubWorkflowNode);
        registry.register(flow_nodes::StopErrorNode);
        registry.register(crate::automation::integrations::EmailNode);
        registry.register(crate::automation::integrations::PostgresQueryNode);
        registry.register(crate::automation::integrations::RedisCommandNode);
        registry.register(crate::automation::integrations::GitHubNode);
        registry.register(crate::automation::integrations::SlackNode);
        registry.register(crate::automation::integrations::GoogleSheetsNode);
        registry.register(crate::automation::ai::nodes::LlmCompletionNode);
        registry.register(crate::automation::ai::nodes::StructuredOutputNode);
        registry.register(crate::automation::ai::nodes::EmbeddingsNode);
        registry.register(crate::automation::ai::nodes::ClassifyNode);
        registry.register(crate::automation::ai::nodes::SummarizeNode);
        registry.register(crate::automation::ai::nodes::ExtractNode);
        registry.register(crate::automation::ai::nodes::RagQueryNode);
        registry.register(crate::automation::ai::nodes::AiAgentNode);
        data_nodes::register_data_nodes(&mut registry);
        registry.register(crate::automation::sandbox::wasm::WasmSandboxNode);
        crate::automation::sdk::apply_registered_extensions(&mut registry);
        registry
    }

    pub fn register<N: AutomationNode + 'static>(&mut self, node: N) {
        self.register_arc(Arc::new(node));
    }

    pub fn register_arc(&mut self, node: Arc<dyn AutomationNode>) {
        let desc = node.descriptor();
        self.nodes.insert((desc.id, desc.version), node);
    }

    pub fn get(&self, node_type: &str, version: u32) -> Option<Arc<dyn AutomationNode>> {
        self.nodes.get(&(node_type.to_string(), version)).cloned()
    }

    pub fn descriptor(&self, node_type: &str, version: u32) -> Option<NodeDescriptor> {
        self.get(node_type, version).map(|n| n.descriptor())
    }

    pub fn catalog(&self) -> Vec<NodeDescriptor> {
        self.nodes.values().map(|node| node.descriptor()).collect()
    }
}
