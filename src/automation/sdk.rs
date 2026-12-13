//! Public Rust Integration SDK for **Laravel Rust Automation** (`FR-501`).
//!
//! Developers and host applications implement [`AutomationNode`] and optionally bundle
//! multiple nodes behind an [`AutomationExtension`], registering them via
//! [`register_extension`] without modifying any platform core code.

use std::sync::{Arc, OnceLock, RwLock};

use crate::automation::runtime::NodeRegistry;

/// Convenient re-exports for building custom nodes, triggers, and extensions.
pub mod prelude {
    pub use crate::automation::expressions::{EvalScope, eval_expression, resolve_value};
    pub use crate::automation::graph::validator::{
        ValidatedGraph, ValidationIssue, validate_graph,
    };
    pub use crate::automation::graph::{EdgeSpec, NodeSpec, RetryPolicy, WorkflowDefinition};
    pub use crate::automation::runtime::{
        AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture,
        NodeOutput, NodeRegistry, PortDescriptor, SideEffectClass,
    };
    pub use crate::automation::sdk::{AutomationExtension, register_extension};
}

/// Extensibility contract for bundling custom nodes and triggers without editing core.
pub trait AutomationExtension: Send + Sync {
    /// Stable human/machine identifier for the extension package.
    fn name(&self) -> &'static str;

    /// Registers custom [`AutomationNode`](crate::automation::runtime::AutomationNode)
    /// implementations into the active registry.
    fn register_nodes(&self, registry: &mut NodeRegistry);
}

static EXTENSIONS: OnceLock<RwLock<Vec<Arc<dyn AutomationExtension>>>> = OnceLock::new();

fn extensions_store() -> &'static RwLock<Vec<Arc<dyn AutomationExtension>>> {
    EXTENSIONS.get_or_init(|| RwLock::new(Vec::new()))
}

/// Registers an [`AutomationExtension`] globally so its nodes are automatically
/// available to graph validation, `/api/v1/nodes`, and `ExecuteAutomation`.
/// Duplicate registrations with the same `name()` replace the prior entry.
pub fn register_extension<E: AutomationExtension + 'static>(extension: E) {
    let mut guard = extensions_store()
        .write()
        .expect("extension registry lock poisoned");
    let name = extension.name();
    guard.retain(|existing| existing.name() != name);
    guard.push(Arc::new(extension));
}

/// Applies all globally registered extensions to a [`NodeRegistry`].
pub fn apply_registered_extensions(registry: &mut NodeRegistry) {
    let guard = extensions_store()
        .read()
        .expect("extension registry lock poisoned");
    for ext in guard.iter() {
        ext.register_nodes(registry);
    }
}

/// Lists names of all currently registered extensions.
pub fn registered_extension_names() -> Vec<&'static str> {
    let guard = extensions_store()
        .read()
        .expect("extension registry lock poisoned");
    guard.iter().map(|e| e.name()).collect()
}
