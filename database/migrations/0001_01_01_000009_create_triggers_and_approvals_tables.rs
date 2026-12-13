//! Migration: M4 triggers (`webhook_endpoints`, `webhook_events`, `workflow_schedules`,
//! `domain_event_subscriptions`) and durable `human_approvals`. Forward-only.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("webhook_endpoints", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("workflow_id")
                .constrained()
                .cascade_on_delete();
            table.string("path_token").length(64).unique();
            table.string("environment").length(24).default("production");
            table.text("hmac_secret_encrypted");
            table.boolean("require_signature").default(true);
            table.string("response_mode").length(16).default("async");
            table.boolean("is_active").default(true);
            table.timestamps();

            table.index(["organization_id", "workflow_id"]);
        })
        .await?;

    tx.schema()
        .create("webhook_events", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("webhook_endpoint_id")
                .constrained()
                .cascade_on_delete();
            table.string("idempotency_key").length(128);
            table.big_integer("execution_id").nullable();
            table.timestamp("received_at");

            table.unique(["webhook_endpoint_id", "idempotency_key"]);
            table.index(["organization_id", "received_at"]);
        })
        .await?;

    tx.schema()
        .create("workflow_schedules", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("workflow_id")
                .constrained()
                .cascade_on_delete();
            table.string("cron_expression").length(120);
            table.string("timezone").length(64).default("UTC");
            table.string("overlap_policy").length(16).default("skip");
            table.boolean("is_active").default(true);
            table.timestamp("last_run_at").nullable();
            table.timestamp("next_run_at");
            table.timestamps();

            table.index(["is_active", "next_run_at"]);
            table.index(["organization_id", "workflow_id"]);
        })
        .await?;

    tx.schema()
        .create("domain_event_subscriptions", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("workflow_id")
                .constrained()
                .cascade_on_delete();
            table.string("event_name").length(120);
            table.boolean("is_active").default(true);
            table.timestamps();

            table.unique(["organization_id", "workflow_id", "event_name"]);
            table.index(["organization_id", "event_name", "is_active"]);
        })
        .await?;

    tx.schema()
        .create("human_approvals", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("execution_id")
                .references("workflow_executions")
                .cascade_on_delete();
            table.string("node_id").length(120);
            table.string("wait_token").length(200).unique();
            table.text("prompt");
            table.string("status").length(24).default("pending");
            table.big_integer("decided_by_user_id").nullable();
            table.text("decision_note").nullable();
            table.timestamp("decided_at").nullable();
            table.timestamps();

            table.index(["organization_id", "status"]);
        })
        .await
}
