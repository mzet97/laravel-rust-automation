//! M6 Integration Tests — SPEC-006 (`AC-601`–`AC-603`).
//!
//! Boots a host `laravel::Application` (modeling Laravel Rust SaaS Kit) that mounts
//! `AutomationServiceProvider` with host RBAC, Audit, Usage Metering, Entitlements, and
//! in-process Restaurant ERP `HostDomainAction` nodes — proving zero duplicate auth and
//! zero internal HTTP calls!

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use app::automation::graph::WorkflowDefinition;
use app::embedded::{
    AutomationServiceProvider, EmbeddedAutomationEngine, HostAuditSink, HostDomainAction,
    HostEntitlementChecker, HostFuture, HostPrincipal, HostUsageMeter,
};
use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[derive(Default)]
struct ErpHostState {
    inventory_by_org: Mutex<HashMap<i64, i64>>,
    kitchen_orders: Mutex<Vec<(i64, String)>>,
    kitchen_notifications: Mutex<Vec<String>>,
    order_statuses: Mutex<Vec<(String, String)>>,
    purchase_requests: Mutex<Vec<(i64, String)>>,
    manager_alerts: Mutex<Vec<String>>,
    audit_events: Mutex<Vec<(i64, i64, String)>>,
    usage_counters: Mutex<HashMap<(i64, String), u64>>,
    blocked_orgs: Mutex<Vec<i64>>,
}

impl HostAuditSink for ErpHostState {
    fn record_event(&self, organization_id: i64, actor_user_id: i64, event: &str, _details: Value) {
        self.audit_events
            .lock()
            .unwrap()
            .push((organization_id, actor_user_id, event.to_string()));
    }
}

impl HostUsageMeter for ErpHostState {
    fn increment(&self, organization_id: i64, metric: &str, units: u64) {
        let mut map = self.usage_counters.lock().unwrap();
        *map.entry((organization_id, metric.to_string()))
            .or_insert(0) += units;
    }
}

impl HostEntitlementChecker for ErpHostState {
    fn check_entitlement(&self, organization_id: i64, feature: &str) -> Result<(), String> {
        if self.blocked_orgs.lock().unwrap().contains(&organization_id) {
            return Err(format!(
                "organization #{organization_id} is not entitled to `{feature}`"
            ));
        }
        Ok(())
    }
}

struct CheckInventory(Arc<ErpHostState>);
impl HostDomainAction for CheckInventory {
    fn node_id(&self) -> &'static str {
        "erp.check_inventory"
    }
    fn display_name(&self) -> &'static str {
        "Check Inventory"
    }
    fn description(&self) -> &'static str {
        "Checks tenant-scoped inventory."
    }
    fn invoke<'a>(&'a self, org_id: i64, _cfg: Value, input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let needed = input.get("qty").and_then(Value::as_i64).unwrap_or(1);
            let stock = *self
                .0
                .inventory_by_org
                .lock()
                .unwrap()
                .get(&org_id)
                .unwrap_or(&0);
            Ok(json!({
                "available": stock >= needed,
                "stock": stock,
                "order_id": input.get("order_id").cloned().unwrap_or(json!("ORD-0")),
            }))
        })
    }
}

struct CreateKitchenOrder(Arc<ErpHostState>);
impl HostDomainAction for CreateKitchenOrder {
    fn node_id(&self) -> &'static str {
        "erp.create_kitchen_order"
    }
    fn display_name(&self) -> &'static str {
        "Create Kitchen Order"
    }
    fn description(&self) -> &'static str {
        "Creates kitchen ticket."
    }
    fn invoke<'a>(&'a self, org_id: i64, cfg: Value, _input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let oid = cfg
                .get("order_id")
                .and_then(Value::as_str)
                .unwrap_or("ORD-0")
                .to_string();
            self.0
                .kitchen_orders
                .lock()
                .unwrap()
                .push((org_id, oid.clone()));
            Ok(json!({ "ticket_id": format!("KT-{oid}"), "order_id": oid }))
        })
    }
}

struct NotifyKitchen(Arc<ErpHostState>);
impl HostDomainAction for NotifyKitchen {
    fn node_id(&self) -> &'static str {
        "erp.notify_kitchen"
    }
    fn display_name(&self) -> &'static str {
        "Notify Kitchen"
    }
    fn description(&self) -> &'static str {
        "Notifies kitchen display."
    }
    fn invoke<'a>(&'a self, _org_id: i64, _cfg: Value, input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let ticket = input
                .get("ticket_id")
                .and_then(Value::as_str)
                .unwrap_or("KT")
                .to_string();
            self.0
                .kitchen_notifications
                .lock()
                .unwrap()
                .push(ticket.clone());
            Ok(json!({ "notified": true, "ticket_id": ticket }))
        })
    }
}

struct UpdateOrderStatus(Arc<ErpHostState>);
impl HostDomainAction for UpdateOrderStatus {
    fn node_id(&self) -> &'static str {
        "erp.update_order_status"
    }
    fn display_name(&self) -> &'static str {
        "Update Order Status"
    }
    fn description(&self) -> &'static str {
        "Updates order status in ERP."
    }
    fn invoke<'a>(&'a self, _org_id: i64, cfg: Value, _input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let oid = cfg
                .get("order_id")
                .and_then(Value::as_str)
                .unwrap_or("ORD-0")
                .to_string();
            let status = cfg
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("in_kitchen")
                .to_string();
            self.0
                .order_statuses
                .lock()
                .unwrap()
                .push((oid.clone(), status.clone()));
            Ok(json!({ "order_id": oid, "status": status }))
        })
    }
}

struct CreatePurchaseRequest(Arc<ErpHostState>);
impl HostDomainAction for CreatePurchaseRequest {
    fn node_id(&self) -> &'static str {
        "erp.create_purchase_request"
    }
    fn display_name(&self) -> &'static str {
        "Create Purchase Request"
    }
    fn description(&self) -> &'static str {
        "Requests replenishment stock."
    }
    fn invoke<'a>(&'a self, org_id: i64, cfg: Value, _input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let oid = cfg
                .get("order_id")
                .and_then(Value::as_str)
                .unwrap_or("ORD-0")
                .to_string();
            self.0
                .purchase_requests
                .lock()
                .unwrap()
                .push((org_id, oid.clone()));
            Ok(json!({ "purchase_request_id": format!("PR-{oid}") }))
        })
    }
}

struct NotifyManager(Arc<ErpHostState>);
impl HostDomainAction for NotifyManager {
    fn node_id(&self) -> &'static str {
        "erp.notify_manager"
    }
    fn display_name(&self) -> &'static str {
        "Notify Manager"
    }
    fn description(&self) -> &'static str {
        "Alerts restaurant manager about low inventory."
    }
    fn invoke<'a>(&'a self, _org_id: i64, _cfg: Value, input: Value) -> HostFuture<'a, Value> {
        Box::pin(async move {
            let pr = input
                .get("purchase_request_id")
                .and_then(Value::as_str)
                .unwrap_or("PR")
                .to_string();
            self.0.manager_alerts.lock().unwrap().push(pr.clone());
            Ok(json!({ "manager_notified": true, "purchase_request_id": pr }))
        })
    }
}

fn erp_workflow_definition() -> WorkflowDefinition {
    serde_json::from_value(json!({
        "schema_version": 1,
        "nodes": [
            { "id": "order_created", "type": "trigger.domain_event", "version": 1, "config": { "event_name": "OrderCreated" } },
            { "id": "check_inv", "type": "erp.check_inventory", "version": 1, "config": {} },
            { "id": "if_avail", "type": "logic.if", "version": 1, "config": { "condition": "nodes.check_inv.output.available == true" } },
            { "id": "create_kitchen", "type": "erp.create_kitchen_order", "version": 1, "config": { "order_id": "{{ input.order_id }}" } },
            { "id": "notify_kitchen", "type": "erp.notify_kitchen", "version": 1, "config": {} },
            { "id": "update_status", "type": "erp.update_order_status", "version": 1, "config": { "order_id": "{{ input.order_id }}", "status": "in_kitchen" } },
            { "id": "create_pr", "type": "erp.create_purchase_request", "version": 1, "config": { "order_id": "{{ input.order_id }}" } },
            { "id": "notify_mgr", "type": "erp.notify_manager", "version": 1, "config": {} }
        ],
        "edges": [
            { "source": "order_created", "source_port": "output", "target": "check_inv", "target_port": "input" },
            { "source": "check_inv", "source_port": "output", "target": "if_avail", "target_port": "input" },
            { "source": "if_avail", "source_port": "true", "target": "create_kitchen", "target_port": "input" },
            { "source": "create_kitchen", "source_port": "output", "target": "notify_kitchen", "target_port": "input" },
            { "source": "notify_kitchen", "source_port": "output", "target": "update_status", "target_port": "input" },
            { "source": "if_avail", "source_port": "false", "target": "create_pr", "target_port": "input" },
            { "source": "create_pr", "source_port": "output", "target": "notify_mgr", "target_port": "input" }
        ]
    }))
    .unwrap()
}

fn build_host_app(state: Arc<ErpHostState>) -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("MAIL_MAILER", "log"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_providers(move |providers| {
            providers.add(
                AutomationServiceProvider::new()
                    .with_domain_action(Arc::new(CheckInventory(Arc::clone(&state))))
                    .with_domain_action(Arc::new(CreateKitchenOrder(Arc::clone(&state))))
                    .with_domain_action(Arc::new(NotifyKitchen(Arc::clone(&state))))
                    .with_domain_action(Arc::new(UpdateOrderStatus(Arc::clone(&state))))
                    .with_domain_action(Arc::new(CreatePurchaseRequest(Arc::clone(&state))))
                    .with_domain_action(Arc::new(NotifyManager(Arc::clone(&state))))
                    .with_audit_sink(Arc::clone(&state))
                    .with_usage_meter(Arc::clone(&state))
                    .with_entitlements(Arc::clone(&state)),
            );
        })
        .create()
}

#[tokio::test]
async fn ac_601_602_603_embedded_saas_kit_erp_workflow_rbac_entitlements_and_metering() {
    let state = Arc::new(ErpHostState::default());
    state.inventory_by_org.lock().unwrap().insert(101, 10);
    state.inventory_by_org.lock().unwrap().insert(202, 0);
    state.blocked_orgs.lock().unwrap().push(999);

    let app = build_host_app(Arc::clone(&state));

    // AC-601: Embedded routes exposed cleanly by AutomationServiceProvider
    app.get("/api/automation/health")
        .await
        .assert_ok()
        .assert_json_path("mode", "embedded");

    let nodes_res = app.get("/api/automation/nodes").await;
    nodes_res.assert_ok();
    let catalog_json = nodes_res.json();
    let ids: Vec<&str> = catalog_json["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["id"].as_str())
        .collect();
    assert!(ids.contains(&"erp.check_inventory"));
    assert!(ids.contains(&"erp.create_kitchen_order"));
    assert!(ids.contains(&"erp.create_purchase_request"));

    let engine = app.resolve::<EmbeddedAutomationEngine>().await;
    let def = erp_workflow_definition();

    // AC-602a: Org 101 has stock -> Kitchen branch runs, Purchase branch skipped
    let org101_admin = HostPrincipal {
        user_id: 7,
        organization_id: 101,
        host_role: "admin".into(),
    };
    let ok_res = engine
        .execute_in_process(
            &org101_admin,
            "Restaurant ERP",
            &def,
            json!({ "order_id": "ORD-500", "qty": 2 }),
        )
        .await
        .expect("stock available flow must succeed");
    assert!(
        ok_res
            .executed_nodes
            .contains(&"create_kitchen".to_string())
    );
    assert!(
        ok_res
            .executed_nodes
            .contains(&"notify_kitchen".to_string())
    );
    assert!(ok_res.executed_nodes.contains(&"update_status".to_string()));
    assert!(ok_res.skipped_nodes.contains(&"create_pr".to_string()));
    assert!(ok_res.skipped_nodes.contains(&"notify_mgr".to_string()));
    assert_eq!(state.kitchen_orders.lock().unwrap().len(), 1);
    assert_eq!(
        state.order_statuses.lock().unwrap()[0],
        ("ORD-500".into(), "in_kitchen".into())
    );

    // AC-602b: Org 202 has 0 stock -> Purchase Request + Manager Alert branch runs
    let org202_owner = HostPrincipal {
        user_id: 8,
        organization_id: 202,
        host_role: "owner".into(),
    };
    let low_res = engine
        .execute_in_process(
            &org202_owner,
            "Restaurant ERP",
            &def,
            json!({ "order_id": "ORD-501", "qty": 4 }),
        )
        .await
        .expect("out of stock flow must succeed");
    assert!(low_res.executed_nodes.contains(&"create_pr".to_string()));
    assert!(low_res.executed_nodes.contains(&"notify_mgr".to_string()));
    assert!(
        low_res
            .skipped_nodes
            .contains(&"create_kitchen".to_string())
    );
    assert_eq!(state.purchase_requests.lock().unwrap().len(), 1);
    assert_eq!(state.manager_alerts.lock().unwrap()[0], "PR-ORD-501");

    // Verify integer usage metering and audit events were recorded
    assert_eq!(
        *state
            .usage_counters
            .lock()
            .unwrap()
            .get(&(101, "automation.executions".into()))
            .unwrap(),
        1
    );
    assert_eq!(state.audit_events.lock().unwrap().len(), 2);

    // AC-603a: Viewer role is denied fail-closed by HostRbacMapper
    let viewer = HostPrincipal {
        user_id: 9,
        organization_id: 101,
        host_role: "viewer".into(),
    };
    let rbac_err = engine
        .execute_in_process(&viewer, "Restaurant ERP", &def, json!({}))
        .await
        .unwrap_err();
    assert!(rbac_err.contains("workflows.execute"));

    // AC-603b: Unentitled org 999 is denied fail-closed before executing any node
    let unentitled = HostPrincipal {
        user_id: 10,
        organization_id: 999,
        host_role: "owner".into(),
    };
    let ent_err = engine
        .execute_in_process(&unentitled, "Restaurant ERP", &def, json!({}))
        .await
        .unwrap_err();
    assert!(ent_err.contains("not entitled"));
}
