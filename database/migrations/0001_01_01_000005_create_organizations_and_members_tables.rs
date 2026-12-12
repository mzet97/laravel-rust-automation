//! Migration: organizations, memberships, and hashed expiring invitations.
//! Forward-only; never edit after release.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organizations", |table| {
            table.id();
            table.string("name").length(120);
            table.string("slug").length(140).unique();
            table
                .foreign_id("created_by_user_id")
                .references("users")
                .cascade_on_delete();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("organization_members", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(32);
            table.timestamps();

            table.unique(["organization_id", "user_id"]);
            table.index(["user_id", "organization_id"]);
        })
        .await?;

    tx.schema()
        .create("organization_invitations", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .constrained()
                .cascade_on_delete();
            table.string("email");
            table.string("role").length(32);
            table.string("token_hash").length(64).unique();
            table
                .foreign_id("invited_by_user_id")
                .references("users")
                .cascade_on_delete();
            table.timestamp("expires_at");
            table.timestamp("accepted_at").nullable();
            table.timestamps();

            table.index(["organization_id", "email"]);
        })
        .await
}
