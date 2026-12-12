//! Migration: M2 automation runtime tables (`workflows`, `workflow_versions`,
//! `workflow_executions`, `node_executions`). Forward-only; never edit after release.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workflows", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table.string("name").length(160);
            table.text("description").nullable();
            table.string("status").length(24).default("draft");
            table.long_text("draft_definition_json");
            table.big_integer("published_version_id").nullable();
            table
                .foreign_id("created_by_user_id")
                .references("users")
                .cascade_on_delete();
            table.timestamps();

            table.index(["organization_id", "status"]);
            table.index(["organization_id", "id"]);
        })
        .await?;

    tx.schema()
        .create("workflow_versions", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("workflow_id")
                .constrained()
                .cascade_on_delete();
            table.integer("version_number");
            table.integer("schema_version").default(1);
            table.long_text("definition_json");
            table.string("definition_sha256").length(64);
            table
                .foreign_id("published_by_user_id")
                .references("users")
                .cascade_on_delete();
            table.timestamp("created_at");

            table.unique(["workflow_id", "version_number"]);
            table.index(["organization_id", "workflow_id"]);
        })
        .await?;

    tx.schema()
        .create("workflow_executions", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("workflow_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("workflow_version_id")
                .constrained()
                .cascade_on_delete();
            table.uuid("workflow_run_id").nullable();
            table.string("trigger_kind").length(32).default("manual");
            table.string("status").length(24).default("queued");
            table.big_integer("triggered_by_user_id").nullable();
            table.long_text("input_json");
            table.long_text("output_json").nullable();
            table.text("error_message").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();

            table.index(["organization_id", "created_at"]);
            table.index(["organization_id", "workflow_id", "id"]);
        })
        .await?;

    tx.schema()
        .create("node_executions", |table| {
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
            table.string("node_type").length(120);
            table.string("step_key").length(200);
            table.string("status").length(24).default("pending");
            table.integer("attempts").default(0);
            table.string("output_port").length(64).nullable();
            table.long_text("input_json").nullable();
            table.long_text("output_json").nullable();
            table.text("error_message").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();

            table.unique(["execution_id", "step_key"]);
            table.index(["organization_id", "execution_id"]);
        })
        .await
}
