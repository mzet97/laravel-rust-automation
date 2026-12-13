//! Example: Embedding Laravel Rust Automation into a SaaS Kit Restaurant ERP Host (`FR-604`).
//!
//! Workflow (Master Prompt §27):
//! `OrderCreated -> CheckInventory -> IF InventoryAvailable -> CreateKitchenOrder -> NotifyKitchen -> UpdateOrderStatus`
//! `ELSE -> CreatePurchaseRequest -> NotifyManager`

use std::sync::{Arc, Mutex};

use app::automation::graph::WorkflowDefinition;
use app::embedded::{
    AutomationServiceProvider, EmbeddedAutomationEngine, HostDomainAction, HostFuture,
    HostPrincipal,
};
use serde_json::{Value, json};

#[derive(Default)]
struct RestaurantErpState {
    stock_units: Mutex<i64>,
    kitchen_orders: Mutex<Vec<String>>,
    purchase_requests: Mutex<Vec<String>>,
}

struct CheckInventory(Arc<RestaurantErpState>);
impl HostDomainAction for CheckInventory {
    fn node_id(&self) -> &'static str {
        "erp.check_inventory"
    }
    fn display_name(&self) -> &'static str {
        "Check Inventory"
    }
    fn description(&self) -> &'static str {
        "Checks available restaurant stock in-process."
    }
    fn invoke<'a>(&'a self, org_id: i64, _cfg: Value, input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let needed = input.get("qty").and_then(Value::as_i64).unwrap_or(1);
            let available = *self.0.stock_units.lock().unwrap();
            Ok(json!({
                "organization_id": org_id,
                "available": available >= needed,
                "stock": available,
                "needed": needed,
            }))
        })
    }
}

struct CreateKitchenOrder(Arc<RestaurantErpState>);
impl HostDomainAction for CreateKitchenOrder {
    fn node_id(&self) -> &'static str {
        "erp.create_kitchen_order"
    }
    fn display_name(&self) -> &'static str {
        "Create Kitchen Order"
    }
    fn description(&self) -> &'static str {
        "Creates a kitchen ticket in-process."
    }
    fn invoke<'a>(&'a self, org_id: i64, _cfg: Value, input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let order_id = input
                .get("order_id")
                .and_then(Value::as_str)
                .unwrap_or("ORD-1");
            self.0
                .kitchen_orders
                .lock()
                .unwrap()
                .push(format!("org:{org_id}:{order_id}"));
            Ok(json!({ "kitchen_ticket": format!("KT-{order_id}"), "status": "preparing" }))
        })
    }
}

struct CreatePurchaseRequest(Arc<RestaurantErpState>);
impl HostDomainAction for CreatePurchaseRequest {
    fn node_id(&self) -> &'static str {
        "erp.create_purchase_request"
    }
    fn display_name(&self) -> &'static str {
        "Create Purchase Request"
    }
    fn description(&self) -> &'static str {
        "Creates a supplier purchase request when stock is insufficient."
    }
    fn invoke<'a>(&'a self, org_id: i64, _cfg: Value, input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let order_id = input
                .get("order_id")
                .and_then(Value::as_str)
                .unwrap_or("ORD-1");
            self.0
                .purchase_requests
                .lock()
                .unwrap()
                .push(format!("org:{org_id}:{order_id}"));
            Ok(json!({ "purchase_request": format!("PR-{order_id}"), "notified_manager": true }))
        })
    }
}

#[tokio::main]
async fn main() {
    let state = Arc::new(RestaurantErpState {
        stock_units: Mutex::new(10),
        ..Default::default()
    });

    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("MAIL_MAILER", "log"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_providers({
            let state = Arc::clone(&state);
            move |providers| {
                providers.add(
                    AutomationServiceProvider::new()
                        .with_domain_action(Arc::new(CheckInventory(Arc::clone(&state))))
                        .with_domain_action(Arc::new(CreateKitchenOrder(Arc::clone(&state))))
                        .with_domain_action(Arc::new(CreatePurchaseRequest(Arc::clone(&state)))),
                );
            }
        })
        .create();

    let engine = app.resolve::<EmbeddedAutomationEngine>().await;
    let def: WorkflowDefinition = serde_json::from_value(json!({
        "schema_version": 1,
        "nodes": [
            { "id": "order_created", "type": "trigger.domain_event", "version": 1, "config": { "event_name": "OrderCreated" } },
            { "id": "check_inv", "type": "erp.check_inventory", "version": 1, "config": {} },
            { "id": "if_avail", "type": "logic.if", "version": 1, "config": { "condition": "nodes.check_inv.output.available == true" } },
            { "id": "kitchen", "type": "erp.create_kitchen_order", "version": 1, "config": {} },
            { "id": "purchase", "type": "erp.create_purchase_request", "version": 1, "config": {} }
        ],
        "edges": [
            { "source": "order_created", "source_port": "output", "target": "check_inv", "target_port": "input" },
            { "source": "check_inv", "source_port": "output", "target": "if_avail", "target_port": "input" },
            { "source": "if_avail", "source_port": "true", "target": "kitchen", "target_port": "input" },
            { "source": "if_avail", "source_port": "false", "target": "purchase", "target_port": "input" }
        ]
    }))
    .unwrap();

    let principal = HostPrincipal {
        user_id: 1,
        organization_id: 42,
        host_role: "admin".into(),
    };
    let result = engine
        .execute_in_process(
            &principal,
            "Restaurant ERP Order Flow",
            &def,
            json!({ "order_id": "ORD-100", "qty": 3 }),
        )
        .await
        .unwrap();
    println!(
        "Executed embedded ERP workflow: {:?}",
        result.executed_nodes
    );
}
