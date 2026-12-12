//! Migration: encrypted credential vault (`credentials`, `credential_versions`).
//! Forward-only; never edit after release.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("credentials", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table.string("name").length(120);
            table.string("credential_type").length(64);
            table.integer("current_version").default(1);
            table
                .foreign_id("created_by_user_id")
                .references("users")
                .cascade_on_delete();
            table.timestamp("revoked_at").nullable();
            table.timestamps();

            table.unique(["organization_id", "name"]);
            table.index(["organization_id", "credential_type"]);
        })
        .await?;

    tx.schema()
        .create("credential_versions", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("credential_id")
                .constrained()
                .cascade_on_delete();
            table.integer("version");
            table.string("key_version").length(32).default("v1");
            table.text("encrypted_payload");
            table
                .foreign_id("created_by_user_id")
                .references("users")
                .cascade_on_delete();
            table.timestamp("created_at");

            table.unique(["credential_id", "version"]);
            table.index(["organization_id", "credential_id"]);
        })
        .await
}
