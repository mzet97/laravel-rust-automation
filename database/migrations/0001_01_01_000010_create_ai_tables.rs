//! Migration: M7 AI token/cost metering (`ai_usage_logs`) and tenant-scoped
//! agent memory (`agent_memory_entries`). Forward-only.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ai_usage_logs", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table.big_integer("workflow_id").nullable();
            table.big_integer("execution_id").nullable();
            table.string("provider").length(40);
            table.string("model").length(120);
            table.big_integer("prompt_tokens").default(0);
            table.big_integer("completion_tokens").default(0);
            table.big_integer("total_tokens").default(0);
            table.big_integer("cost_micro_cents").default(0);
            table.string("currency").length(8).default("USD");
            table.timestamp("created_at");

            table.index(["organization_id", "created_at"]);
            table.index(["organization_id", "execution_id"]);
        })
        .await?;

    tx.schema()
        .create("agent_memory_entries", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table.string("namespace").length(80);
            table.string("entry_key").length(120);
            table.text("content_text");
            table.text("metadata_json").default("{}");
            table.timestamps();

            table.unique(["organization_id", "namespace", "entry_key"]);
            table.index(["organization_id", "namespace"]);
        })
        .await
}
