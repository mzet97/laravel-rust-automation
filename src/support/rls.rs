//! Connection-pool-safe PostgreSQL Row-Level Security (RLS) transaction helper (`Constitution VI`).
//!
//! Uses `set_config('app.current_organization_id', ..., true)` (`SET LOCAL`) together with
//! `SET LOCAL ROLE automation_tenant_guard` (`NOBYPASSRLS`) so PostgreSQL strictly enforces
//! per-tenant row visibility and write checks inside the transaction and automatically
//! resets both settings when the transaction commits or rolls back — preventing any
//! tenant bleed across pooled connections.

use laravel::db::{self, Transaction};

pub const TENANT_RLS_TABLE_COUNT: usize = 14;

/// Runs `operation` inside a PostgreSQL transaction with `SET LOCAL` RLS tenant context
/// and `SET LOCAL ROLE automation_tenant_guard` (`NOBYPASSRLS`) active.
pub async fn with_tenant_rls<T, F>(organization_id: i64, operation: F) -> laravel::Result<T>
where
    T: Send,
    F: AsyncFnOnce(&mut Transaction<'_>) -> laravel::Result<T>,
{
    let org_str = organization_id.to_string();
    db::transaction(async move |tx| {
        db::query!(
            tx,
            "SELECT set_config('app.current_organization_id', {org_str}, true)"
        )
        .select_one()
        .await?;

        db::query!(tx, "SET LOCAL ROLE automation_tenant_guard")
            .statement()
            .await?;

        let outcome = operation(tx).await;

        // Explicitly reset role and tenant setting on success so even nested savepoint
        // transactions never leak tenant context to subsequent statements in the outer tx.
        // On `Err`, `db::transaction` rolls back the transaction/savepoint automatically.
        if outcome.is_ok() {
            db::query!(tx, "RESET ROLE").statement().await?;
            db::query!(
                tx,
                "SELECT set_config('app.current_organization_id', '', true)"
            )
            .select_one()
            .await?;
        }

        outcome
    })
    .await
}

/// Counts how many tables in schema `public` currently have PostgreSQL RLS enabled & forced.
pub async fn count_rls_protected_tables() -> laravel::Result<i64> {
    let row = db::query!(
        "SELECT COUNT(*)::bigint AS cnt
         FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = 'public'
           AND c.relkind = 'r'
           AND c.relrowsecurity = true
           AND c.relforcerowsecurity = true"
    )
    .select_one()
    .await?;

    Ok(row.and_then(|r| r.try_get::<i64>("cnt").ok()).unwrap_or(0))
}
