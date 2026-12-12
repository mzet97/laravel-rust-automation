//! Migration: immutable tenant-scoped `audit_logs`.
//! Forward-only; never edit after release.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.big_integer("organization_id").nullable().index();
            table.big_integer("actor_user_id").nullable().index();
            table.string("action").length(128);
            table.string("target_type").length(64);
            table.big_integer("target_id").nullable();
            table.text("metadata_json").nullable();
            table.timestamp("created_at");

            table.index(["organization_id", "created_at"]);
        })
        .await
}
