//! M6 Embedded Automation Mode & Laravel Rust SaaS Kit Integration (`SPEC-006`).
//!
//! Allows any host Laravel for Rust application (such as `laravel-rust-saas-kit`)
//! to embed Automation via [`AutomationServiceProvider`], reusing the host's
//! authentication, tenant context, RBAC, domain services, audit logs, usage metering,
//! and billing entitlements directly in-process — with zero duplicate authentication
//! and zero internal HTTP loopback calls.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::config::{Config, Env, Section};
use laravel::container::{Container, Inject, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::automation::expressions::EvalScope;
use crate::automation::graph::validator::validate_graph;
use crate::automation::graph::{RetryPolicy, WorkflowDefinition};
use crate::automation::runtime::{
    AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture, NodeOutput,
    NodeRegistry, PortDescriptor, SideEffectClass,
};
use crate::support::authorization::{Permission, Role};

pub type HostFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

#[derive(Debug, Clone, Section)]
pub struct EmbeddedAutomationConfig {
    #[env("AUTOMATION_EMBEDDED_PREFIX", default = "/automation")]
    pub route_prefix: String,
    #[env("AUTOMATION_EMBEDDED_ENABLED", default = true)]
    pub enabled: bool,
}

/// Authenticated tenant-scoped principal supplied by the host application.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostPrincipal {
    pub user_id: i64,
    pub organization_id: i64,
    pub host_role: String,
}

/// Maps host application roles to Laravel Rust Automation RBAC roles.
pub trait HostRbacMapper: Send + Sync {
    fn map_role(&self, host_role: &str) -> Option<Role>;
}

/// Default RBAC mapper supporting standard SaaS Kit roles (`owner`, `admin`, `developer`,
/// `operator`, `member`, `viewer`).
pub struct DefaultHostRbacMapper;

impl HostRbacMapper for DefaultHostRbacMapper {
    fn map_role(&self, host_role: &str) -> Option<Role> {
        match host_role.trim().to_ascii_lowercase().as_str() {
            "owner" => Some(Role::Owner),
            "admin" | "administrator" => Some(Role::Administrator),
            "developer" | "builder" => Some(Role::Developer),
            "operator" | "member" => Some(Role::Operator),
            "viewer" | "readonly" => Some(Role::Viewer),
            _ => None,
        }
    }
}

/// Receives immutable automation audit events into the host's audit trail.
pub trait HostAuditSink: Send + Sync {
    fn record_event(&self, organization_id: i64, actor_user_id: i64, event: &str, details: Value);
}

/// Records integer usage units (executions, nodes, AI tokens) in the host metering ledger.
pub trait HostUsageMeter: Send + Sync {
    fn increment(&self, organization_id: i64, metric: &str, units: u64);
}

/// Checks whether a host organization is entitled to execute an automation feature.
pub trait HostEntitlementChecker: Send + Sync {
    fn check_entitlement(&self, organization_id: i64, feature: &str) -> Result<(), String>;
}

/// No-op host adapters for standalone/minimal embedding.
pub struct NoopHostAdapters;

impl HostAuditSink for NoopHostAdapters {
    fn record_event(&self, _: i64, _: i64, _: &str, _: Value) {}
}

impl HostUsageMeter for NoopHostAdapters {
    fn increment(&self, _: i64, _: &str, _: u64) {}
}

impl HostEntitlementChecker for NoopHostAdapters {
    fn check_entitlement(&self, _: i64, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// In-process domain action implemented by the host SaaS application and exposed as a
/// native workflow node with full tenant context (no internal HTTP calls required).
pub trait HostDomainAction: Send + Sync {
    fn node_id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn invoke<'a>(
        &'a self,
        organization_id: i64,
        config: Value,
        input: Value,
    ) -> HostFuture<'a, Value>;
}

/// Adapts any [`HostDomainAction`] into an [`AutomationNode`].
pub struct DomainActionNode<A: HostDomainAction> {
    action: Arc<A>,
}

impl<A: HostDomainAction> DomainActionNode<A> {
    pub fn new(action: Arc<A>) -> Self {
        Self { action }
    }
}

impl<A: HostDomainAction + 'static> AutomationNode for DomainActionNode<A> {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: self.action.node_id().to_string(),
            name: self.action.display_name().to_string(),
            category: "domain".into(),
            description: self.action.description().to_string(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({ "type": "object" }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: RetryPolicy::default(),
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
            let resolved_cfg = crate::automation::expressions::resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let data = self
                .action
                .invoke(ctx.organization_id, resolved_cfg, input)
                .await
                .map_err(NodeExecError::Fatal)?;
            Ok(NodeOutput::primary(data))
        })
    }
}

/// Outcome of an in-process embedded workflow execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddedExecutionResult {
    pub organization_id: i64,
    pub executed_nodes: Vec<String>,
    pub skipped_nodes: Vec<String>,
    pub output: Value,
    pub nodes: Map<String, Value>,
}

/// Host-embedded execution engine registered into the Laravel container by
/// [`AutomationServiceProvider`].
#[derive(Clone)]
pub struct EmbeddedAutomationEngine {
    registry: Arc<NodeRegistry>,
    rbac: Arc<dyn HostRbacMapper>,
    audit: Arc<dyn HostAuditSink>,
    meter: Arc<dyn HostUsageMeter>,
    entitlements: Arc<dyn HostEntitlementChecker>,
}

impl EmbeddedAutomationEngine {
    pub fn catalog(&self) -> Vec<NodeDescriptor> {
        self.registry.catalog()
    }

    /// Executes a declarative workflow definition in-process on behalf of a host
    /// [`HostPrincipal`], enforcing host RBAC, host entitlements, DAG validation,
    /// audit recording, and integer usage metering.
    pub async fn execute_in_process(
        &self,
        principal: &HostPrincipal,
        workflow_name: &str,
        definition: &WorkflowDefinition,
        trigger_input: Value,
    ) -> Result<EmbeddedExecutionResult, String> {
        // 1. Fail-closed host RBAC authorization
        let role = self.rbac.map_role(&principal.host_role).ok_or_else(|| {
            format!(
                "host role `{}` is not authorized to execute automations",
                principal.host_role
            )
        })?;
        if !role.grants(Permission::WorkflowsExecute) {
            return Err(format!(
                "role `{}` lacks `workflows.execute` permission",
                role.as_str()
            ));
        }

        // 2. Fail-closed host billing entitlement check
        self.entitlements
            .check_entitlement(principal.organization_id, "automation.execute")?;

        // 3. Strict DAG validation against embedded + built-in node registry
        let validated = validate_graph(definition, &self.registry).map_err(|issues| {
            issues
                .into_iter()
                .map(|i| format!("[{}] {}", i.code, i.message))
                .collect::<Vec<_>>()
                .join("; ")
        })?;

        let nodes_by_id: HashMap<&str, _> = definition
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n))
            .collect();
        let mut incoming_by_target: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
        for edge in &definition.edges {
            incoming_by_target
                .entry(edge.target.as_str())
                .or_default()
                .push((edge.source.as_str(), edge.source_port.as_str()));
        }

        let mut active_ports: HashMap<String, String> = HashMap::new();
        let mut node_outputs: Map<String, Value> = Map::new();
        let mut executed_nodes = Vec::new();
        let mut skipped_nodes = Vec::new();
        let mut last_output = trigger_input.clone();

        for (seq, node_id) in validated.topological_order.iter().enumerate() {
            let Some(node_spec) = nodes_by_id.get(node_id.as_str()).copied() else {
                continue;
            };

            let mut active_source_input = None;
            let mut active_branches = Map::new();
            let mut active_items = Vec::new();

            let is_eligible = match incoming_by_target.get(node_id.as_str()) {
                None => true,
                Some(edges) => {
                    let mut matched = false;
                    for (src_id, required_port) in edges {
                        if active_ports.get(*src_id).map(String::as_str) == Some(*required_port) {
                            matched = true;
                            if let Some(out) =
                                node_outputs.get(*src_id).and_then(|r| r.get("output"))
                            {
                                active_source_input = Some(out.clone());
                                active_branches.insert((*src_id).to_string(), out.clone());
                                active_items.push(out.clone());
                            }
                        }
                    }
                    matched
                }
            };

            if !is_eligible {
                skipped_nodes.push(node_id.clone());
                continue;
            }

            let executor = self
                .registry
                .get(&node_spec.node_type, node_spec.version)
                .ok_or_else(|| {
                    format!(
                        "node `{}` v{} not registered",
                        node_spec.node_type, node_spec.version
                    )
                })?;

            let node_input = if node_spec.node_type == "flow.merge" {
                json!({ "branches": active_branches, "items": active_items })
            } else {
                active_source_input.unwrap_or_else(|| trigger_input.clone())
            };

            let scope = EvalScope {
                input: trigger_input.clone(),
                nodes: node_outputs.clone(),
                execution: json!({ "mode": "embedded", "seq": seq }),
                workflow: json!({ "name": workflow_name }),
                variables: json!({}),
            };

            let ctx = NodeExecutionContext {
                organization_id: principal.organization_id,
                workflow_id: 0,
                execution_id: 0,
                node_id: node_spec.id.clone(),
                credential_id: node_spec.credential_id,
                idempotency_key: format!(
                    "embedded:{}:{}:{seq}",
                    principal.organization_id, node_id
                ),
                timeout_seconds: node_spec.timeout_seconds.unwrap_or(15),
                scope,
            };

            let output = executor
                .execute(&ctx, node_spec.config.clone(), node_input)
                .await
                .map_err(|e| e.to_string())?;

            executed_nodes.push(node_id.clone());
            active_ports.insert(node_id.clone(), output.port.clone());
            last_output = output.data.clone();
            node_outputs.insert(
                node_id.clone(),
                json!({ "port": output.port, "output": output.data }),
            );
        }

        // 4. Record integer usage metrics and audit event in host adapters
        self.meter
            .increment(principal.organization_id, "automation.executions", 1);
        self.meter.increment(
            principal.organization_id,
            "automation.nodes_executed",
            u64::try_from(executed_nodes.len()).unwrap_or(0),
        );
        self.audit.record_event(
            principal.organization_id,
            principal.user_id,
            "embedded.workflow.executed",
            json!({
                "workflow_name": workflow_name,
                "executed_nodes": executed_nodes,
                "skipped_nodes": skipped_nodes,
            }),
        );

        Ok(EmbeddedExecutionResult {
            organization_id: principal.organization_id,
            executed_nodes,
            skipped_nodes,
            output: last_output,
            nodes: node_outputs,
        })
    }
}

/// Official `laravel::foundation::ServiceProvider` for embedding Automation inside a
/// host Laravel for Rust application (e.g., Laravel Rust SaaS Kit).
pub struct AutomationServiceProvider {
    extra_nodes: Vec<Arc<dyn AutomationNode>>,
    rbac: Arc<dyn HostRbacMapper>,
    audit: Arc<dyn HostAuditSink>,
    meter: Arc<dyn HostUsageMeter>,
    entitlements: Arc<dyn HostEntitlementChecker>,
}

impl Default for AutomationServiceProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AutomationServiceProvider {
    pub fn new() -> Self {
        Self {
            extra_nodes: Vec::new(),
            rbac: Arc::new(DefaultHostRbacMapper),
            audit: Arc::new(NoopHostAdapters),
            meter: Arc::new(NoopHostAdapters),
            entitlements: Arc::new(NoopHostAdapters),
        }
    }

    pub fn with_node<N: AutomationNode + 'static>(mut self, node: N) -> Self {
        self.extra_nodes.push(Arc::new(node));
        self
    }

    pub fn with_domain_action<A: HostDomainAction + 'static>(self, action: Arc<A>) -> Self {
        self.with_node(DomainActionNode::new(action))
    }

    pub fn with_rbac<R: HostRbacMapper + 'static>(mut self, rbac: Arc<R>) -> Self {
        self.rbac = rbac;
        self
    }

    pub fn with_audit_sink<S: HostAuditSink + 'static>(mut self, audit: Arc<S>) -> Self {
        self.audit = audit;
        self
    }

    pub fn with_usage_meter<M: HostUsageMeter + 'static>(mut self, meter: Arc<M>) -> Self {
        self.meter = meter;
        self
    }

    pub fn with_entitlements<E: HostEntitlementChecker + 'static>(
        mut self,
        entitlements: Arc<E>,
    ) -> Self {
        self.entitlements = entitlements;
        self
    }
}

impl ServiceProvider for AutomationServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(EmbeddedAutomationConfig {
            route_prefix: env
                .get::<String>("AUTOMATION_EMBEDDED_PREFIX")
                .unwrap_or_else(|| "/automation".to_string()),
            enabled: env
                .get::<bool>("AUTOMATION_EMBEDDED_ENABLED")
                .unwrap_or(true),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let mut registry = NodeRegistry::with_builtin_nodes();
        for node in &self.extra_nodes {
            registry.register_arc(Arc::clone(node));
        }

        let engine = EmbeddedAutomationEngine {
            registry: Arc::new(registry),
            rbac: Arc::clone(&self.rbac),
            audit: Arc::clone(&self.audit),
            meter: Arc::clone(&self.meter),
            entitlements: Arc::clone(&self.entitlements),
        };

        app.instance(engine);

        app.routing().api(|route| {
            route.get(
                "/automation/nodes",
                async |engine: Inject<EmbeddedAutomationEngine>| {
                    Json(json!({ "data": engine.catalog() }))
                },
            );
            route.get("/automation/health", async || {
                Json(json!({ "status": "ok", "mode": "embedded" }))
            });
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let cfg = app.config().section::<EmbeddedAutomationConfig>();
        if !cfg.enabled {
            return Err(laravel::Error::msg("embedded automation is disabled"));
        }
        Ok(())
    }
}
