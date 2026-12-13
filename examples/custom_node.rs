//! Example: Authoring and registering a custom Rust `AutomationNode` via the SDK
//! without modifying any core platform files (`AC-501`).

use app::automation::sdk::prelude::*;
use serde_json::{Value, json};

pub struct ReverseTextNode;

impl AutomationNode for ReverseTextNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "example.reverse_text".into(),
            name: "Reverse Text".into(),
            category: "custom".into(),
            description: "Reverses a string expression deterministically.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["text"],
                "properties": { "text": { "type": "string" } }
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
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let text = resolved
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let reversed: String = text.chars().rev().collect();
            Ok(NodeOutput::primary(json!({ "reversed": reversed })))
        })
    }
}

pub struct ExampleExtension;

impl AutomationExtension for ExampleExtension {
    fn name(&self) -> &'static str {
        "example-custom-node"
    }

    fn register_nodes(&self, registry: &mut NodeRegistry) {
        registry.register(ReverseTextNode);
    }
}

fn main() {
    register_extension(ExampleExtension);
    let registry = NodeRegistry::with_builtin_nodes();
    let desc = registry
        .descriptor("example.reverse_text", 1)
        .expect("custom node registered through SDK");
    println!(
        "Registered custom node `{}` ({}) — total catalog size: {}",
        desc.id,
        desc.name,
        registry.catalog().len()
    );
}
