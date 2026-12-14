//! In-process embedded execution engine for host Rust applications (such as
//! **Laravel Rust SaaS Kit**). Reuses host auth, tenant context, RBAC, audit trail,
//! usage metering, entitlements, and in-process domain actions with zero internal HTTP.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::expressions::{EvalScope, resolve_value};
use crate::graph::{RetryPolicy, WorkflowDefinition, validate_graph};
use crate::rbac::{Permission, Role};
use crate::runtime::{
    AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture, NodeOutput,
    NodeRegistry, PortDescriptor, SideEffectClass,
};

pub type HostFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostPrincipal {
    pub user_id: i64,
    pub organization_id: i64,
    pub host_role: String,
}

pub trait HostRbacMapper: Send + Sync {
    fn map_role(&self, host_role: &str) -> Option<Role>;
}

pub struct DefaultHostRbacMapper;
impl HostRbacMapper for DefaultHostRbacMapper {
    fn map_role(&self, host_role: &str) -> Option<Role> {
        Role::parse(host_role)
    }
}

pub trait HostAuditSink: Send + Sync {
    fn record_event(&self, organization_id: i64, actor_user_id: i64, event: &str, details: Value);
}

pub trait HostUsageMeter: Send + Sync {
    fn increment(&self, organization_id: i64, metric: &str, units: u64);
}

pub trait HostEntitlementChecker: Send + Sync {
    fn check_entitlement(&self, organization_id: i64, feature: &str) -> Result<(), String>;
}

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
            let resolved_cfg = resolve_value(&config, &ctx.scope)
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddedExecutionResult {
    pub organization_id: i64,
    pub executed_nodes: Vec<String>,
    pub skipped_nodes: Vec<String>,
    pub output: Value,
    pub nodes: Map<String, Value>,
}

#[derive(Clone)]
pub struct EmbeddedEngine {
    registry: Arc<NodeRegistry>,
    rbac: Arc<dyn HostRbacMapper>,
    audit: Arc<dyn HostAuditSink>,
    meter: Arc<dyn HostUsageMeter>,
    entitlements: Arc<dyn HostEntitlementChecker>,
}

impl EmbeddedEngine {
    pub fn catalog(&self) -> Vec<NodeDescriptor> {
        self.registry.catalog()
    }

    pub fn registry(&self) -> &NodeRegistry {
        &self.registry
    }

    pub async fn execute_in_process(
        &self,
        principal: &HostPrincipal,
        workflow_name: &str,
        definition: &WorkflowDefinition,
        trigger_input: Value,
    ) -> Result<EmbeddedExecutionResult, String> {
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

        self.entitlements
            .check_entitlement(principal.organization_id, "automation.execute")?;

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
                node_id: node_id.clone(),
                credential_id: node_spec.credential_id,
                idempotency_key: format!(
                    "embedded:org-{}:{}:{}",
                    principal.organization_id, workflow_name, node_id
                ),
                timeout_seconds: node_spec.timeout_seconds.unwrap_or(15),
                scope,
            };

            let out = executor
                .execute(&ctx, node_spec.config.clone(), node_input)
                .await
                .map_err(|e| format!("node `{node_id}` failed: {e}"))?;

            active_ports.insert(node_id.clone(), out.port.clone());
            node_outputs.insert(
                node_id.clone(),
                json!({ "output": out.data.clone(), "port": out.port }),
            );
            last_output = out.data;
            executed_nodes.push(node_id.clone());
        }

        self.meter
            .increment(principal.organization_id, "automation.executions", 1);
        self.meter.increment(
            principal.organization_id,
            "automation.nodes_executed",
            executed_nodes.len() as u64,
        );
        self.audit.record_event(
            principal.organization_id,
            principal.user_id,
            "automation.embedded.executed",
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

pub struct EmbeddedEngineBuilder {
    registry: NodeRegistry,
    rbac: Arc<dyn HostRbacMapper>,
    audit: Arc<dyn HostAuditSink>,
    meter: Arc<dyn HostUsageMeter>,
    entitlements: Arc<dyn HostEntitlementChecker>,
}

impl Default for EmbeddedEngineBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddedEngineBuilder {
    pub fn new() -> Self {
        Self {
            registry: NodeRegistry::with_core_nodes(),
            rbac: Arc::new(DefaultHostRbacMapper),
            audit: Arc::new(NoopHostAdapters),
            meter: Arc::new(NoopHostAdapters),
            entitlements: Arc::new(NoopHostAdapters),
        }
    }

    pub fn with_node<N: AutomationNode + 'static>(mut self, node: N) -> Self {
        self.registry.register(node);
        self
    }

    pub fn with_domain_action<A: HostDomainAction + 'static>(mut self, action: Arc<A>) -> Self {
        self.registry.register(DomainActionNode::new(action));
        self
    }

    pub fn with_rbac_mapper(mut self, rbac: Arc<dyn HostRbacMapper>) -> Self {
        self.rbac = rbac;
        self
    }

    pub fn with_audit_sink(mut self, audit: Arc<dyn HostAuditSink>) -> Self {
        self.audit = audit;
        self
    }

    pub fn with_usage_meter(mut self, meter: Arc<dyn HostUsageMeter>) -> Self {
        self.meter = meter;
        self
    }

    pub fn with_entitlement_checker(
        mut self,
        entitlements: Arc<dyn HostEntitlementChecker>,
    ) -> Self {
        self.entitlements = entitlements;
        self
    }

    pub fn build(self) -> EmbeddedEngine {
        EmbeddedEngine {
            registry: Arc::new(self.registry),
            rbac: self.rbac,
            audit: self.audit,
            meter: self.meter,
            entitlements: self.entitlements,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::graph::{CURRENT_SCHEMA_VERSION, EdgeSpec, NodeSpec};

    struct CreateTicketAction;
    impl HostDomainAction for CreateTicketAction {
        fn node_id(&self) -> &'static str {
            "saas.create_ticket"
        }
        fn display_name(&self) -> &'static str {
            "Create Support Ticket"
        }
        fn description(&self) -> &'static str {
            "Creates a tenant-scoped ticket in-process."
        }
        fn invoke<'a>(
            &'a self,
            organization_id: i64,
            config: Value,
            _input: Value,
        ) -> HostFuture<'a, Value> {
            Box::pin(async move {
                Ok(json!({
                    "organization_id": organization_id,
                    "title": config["title"],
                    "status": "created",
                }))
            })
        }
    }

    #[derive(Default)]
    struct RecordingAdapters {
        audits: Mutex<Vec<String>>,
        metrics: Mutex<Vec<(String, u64)>>,
    }

    impl HostAuditSink for RecordingAdapters {
        fn record_event(&self, org_id: i64, user_id: i64, event: &str, _details: Value) {
            self.audits
                .lock()
                .unwrap()
                .push(format!("{org_id}:{user_id}:{event}"));
        }
    }

    impl HostUsageMeter for RecordingAdapters {
        fn increment(&self, _org_id: i64, metric: &str, units: u64) {
            self.metrics
                .lock()
                .unwrap()
                .push((metric.to_string(), units));
        }
    }

    #[tokio::test]
    async fn embedded_engine_runs_domain_action_and_enforces_rbac() {
        let recorder = Arc::new(RecordingAdapters::default());
        let engine = EmbeddedEngineBuilder::new()
            .with_domain_action(Arc::new(CreateTicketAction))
            .with_audit_sink(recorder.clone())
            .with_usage_meter(recorder.clone())
            .build();

        let def = WorkflowDefinition {
            schema_version: CURRENT_SCHEMA_VERSION,
            nodes: vec![
                NodeSpec {
                    id: "start".into(),
                    node_type: "trigger.manual".into(),
                    version: 1,
                    label: None,
                    config: json!({}),
                    credential_id: None,
                    retry: None,
                    timeout_seconds: None,
                    position: None,
                },
                NodeSpec {
                    id: "ticket".into(),
                    node_type: "saas.create_ticket".into(),
                    version: 1,
                    label: None,
                    config: json!({ "title": "Order {{ input.order_id }}" }),
                    credential_id: None,
                    retry: None,
                    timeout_seconds: None,
                    position: None,
                },
            ],
            edges: vec![EdgeSpec {
                source: "start".into(),
                source_port: "output".into(),
                target: "ticket".into(),
                target_port: "input".into(),
            }],
            policies: Default::default(),
        };

        // Viewer must be denied
        let viewer = HostPrincipal {
            user_id: 2,
            organization_id: 99,
            host_role: "viewer".into(),
        };
        assert!(
            engine
                .execute_in_process(&viewer, "Test", &def, json!({ "order_id": 7 }))
                .await
                .is_err()
        );

        // Owner executes cleanly in-process
        let owner = HostPrincipal {
            user_id: 1,
            organization_id: 99,
            host_role: "owner".into(),
        };
        let res = engine
            .execute_in_process(&owner, "Test", &def, json!({ "order_id": 7 }))
            .await
            .expect("owner execution succeeds");
        assert_eq!(res.organization_id, 99);
        assert_eq!(res.output["title"], "Order 7");
        assert_eq!(recorder.audits.lock().unwrap().len(), 1);
        assert_eq!(recorder.metrics.lock().unwrap().len(), 2);
    }
}
