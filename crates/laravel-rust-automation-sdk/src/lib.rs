//! Framework-agnostic Rust SDK for **Laravel Rust Automation** (`MIT`).
//!
//! Designed to embed directly into **Laravel Rust SaaS Kit** (compatible with any
//! `laravel-rust` version) or any standalone Rust backend with zero framework version
//! conflicts and zero internal HTTP loopback overhead.

pub mod embedded;
pub mod expressions;
pub mod graph;
pub mod importers;
pub mod rbac;
pub mod runtime;

pub mod prelude {
    pub use crate::embedded::{
        DefaultHostRbacMapper, DomainActionNode, EmbeddedEngine, EmbeddedEngineBuilder,
        EmbeddedExecutionResult, HostAuditSink, HostDomainAction, HostEntitlementChecker,
        HostFuture, HostPrincipal, HostRbacMapper, HostUsageMeter, NoopHostAdapters,
    };
    pub use crate::expressions::{
        EvalScope, ExpressionError, eval_expression, is_truthy, resolve_value,
        validate_value_expressions,
    };
    pub use crate::graph::{
        CURRENT_SCHEMA_VERSION, EdgeSpec, ExecutionPolicies, MAX_EDGES_PER_WORKFLOW,
        MAX_NODES_PER_WORKFLOW, NodePosition, NodeSpec, RetryPolicy, ValidatedGraph,
        ValidationIssue, WorkflowDefinition, WorkflowStatus, validate_graph,
    };
    pub use crate::importers::{N8nConversionReport, N8nImportResult, convert_n8n_workflow};
    pub use crate::rbac::{Permission, Role};
    pub use crate::runtime::{
        AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture,
        NodeOutput, NodeRegistry, PortDescriptor, SideEffectClass,
    };
}
