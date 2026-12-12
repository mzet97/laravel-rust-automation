//! Migration: add MFA & locale fields to users, plus recovery codes & password reset tokens.
//! Forward-only; never edit after release.

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.text("mfa_secret_encrypted").nullable();
            table.boolean("mfa_enabled").default(false);
            table.big_integer("mfa_last_step").nullable();
            table.string("locale").length(16).default("en-US");
        })
        .await?;

    tx.schema()
        .create("mfa_recovery_codes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("code_hash").length(64);
            table.timestamp("used_at").nullable();
            table.timestamps();

            table.index(["user_id", "used_at"]);
        })
        .await?;

    tx.schema()
        .create("password_reset_tokens", |table| {
            table.string("email").primary();
            table.string("token");
            table.timestamp("created_at").nullable();
        })
        .await
}
