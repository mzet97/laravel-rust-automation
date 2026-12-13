# Rust Node & Trigger SDK Guide

Developers can author custom nodes and triggers in idiomatic Rust without modifying the Laravel Rust Automation core (`Constitution VIII`, `SPEC-005`).

## 1. Scaffold a Node or Trigger
```bash
laravel-rust-automation automation:make-node EnrichCustomerNode
laravel-rust-automation automation:make-trigger OrderPaidTrigger
```

## 2. Implement `AutomationNode` & `AutomationExtension`
See the complete runnable example in [examples/custom_node.rs](../../examples/custom_node.rs):

```rust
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
            let text = resolved.get("text").and_then(Value::as_str).unwrap_or_default();
            Ok(NodeOutput::primary(json!({ "reversed": text.chars().rev().collect::<String>() })))
        })
    }
}

pub struct MyExtension;

impl AutomationExtension for MyExtension {
    fn name(&self) -> &'static str { "my-extension" }
    fn register_nodes(&self, registry: &mut NodeRegistry) {
        registry.register(ReverseTextNode);
    }
}
```

Register once at startup via `register_extension(MyExtension);`. Your node immediately appears in `/api/v1/nodes`, the visual studio palette, DAG validation, and `ExecuteAutomation`.

## 3. Trigger SDK Patterns
- **Webhooks**: Create signed endpoints via `POST /workflows/{id}/webhooks`; deliver payloads to `POST /api/webhooks/{path_token}` with `X-Automation-Timestamp`, `X-Automation-Signature` (`sha256=<hmac>`), and `Idempotency-Key`.
- **Cron Schedules**: Register via `POST /workflows/{id}/schedules` (`cronexpr` syntax + IANA timezone + `skip`/`allow` overlap policy); dispatched every minute by `workflow:dispatch-schedules`.
- **Domain Events**: Subscribe via `POST /workflows/{id}/events` and emit in Rust via `app::actions::triggers::dispatch_domain_event(org_id, "OrderCreated", payload)`.
