//! PostgreSQL Row-Level Security (RLS) Integration & Negative Isolation Tests (`Constitution VI`).
//!
//! Proves against real PostgreSQL 17:
//! 1. All 14 tenant tables have `ENABLE ROW LEVEL SECURITY` and `FORCE ROW LEVEL SECURITY`.
//! 2. Inside `with_tenant_rls(org_a)`, a raw `SELECT id FROM workflows` with NO `WHERE` clause
//!    returns ONLY Org A's rows and ZERO Org B rows.
//! 3. Inside `with_tenant_rls(org_a)`, attempting a cross-tenant `INSERT` with `organization_id = org_b`
//!    is REJECTED by PostgreSQL's `WITH CHECK` RLS policy.
//! 4. After the transaction commits, the pooled connection's `app.current_organization_id` resets
//!    automatically to empty, proving zero tenant context bleed across pooled connections.

use app::actions::tenancy::create_organization;
use app::actions::workflows::create_workflow;
use app::models::User;
use app::support::rls::{TENANT_RLS_TABLE_COUNT, count_rls_protected_tables, with_tenant_rls};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn make_user_and_org(email: &str, org_name: &str) -> laravel::Result<(User, i64)> {
    let user = create!(User {
        name: org_name.to_string(),
        email: email.to_string(),
        email_verified_at: laravel::now(),
        password: "StrongPass123!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    let org = create_organization(&user, org_name, None).await?;
    Ok((user, org.id))
}

#[laravel::test]
async fn postgresql_rls_enforces_cross_tenant_isolation_and_resets_pool_context(
    _app: Application,
) -> laravel::Result<()> {
    let protected = count_rls_protected_tables().await?;
    assert_eq!(
        protected as usize, TENANT_RLS_TABLE_COUNT,
        "all {TENANT_RLS_TABLE_COUNT} tenant tables must have RLS enabled and forced"
    );

    let (owner_a, org_a) = make_user_and_org("rls-a@example.com", "RLS Org A").await?;
    let (owner_b, org_b) = make_user_and_org("rls-b@example.com", "RLS Org B").await?;

    let wf_a = create_workflow(org_a, owner_a.id, "Org A Secret Workflow", None, None).await?;
    let wf_b = create_workflow(org_b, owner_b.id, "Org B Secret Workflow", None, None).await?;

    // 1. Raw SELECT with NO WHERE clause inside `with_tenant_rls(org_a)` must ONLY see Org A!
    let visible_in_a: Vec<i64> = with_tenant_rls(org_a, async move |tx| {
        let rows = db::query!(tx, "SELECT id FROM workflows ORDER BY id ASC")
            .select()
            .await?;
        let mut ids = Vec::with_capacity(rows.len());
        for row in rows {
            ids.push(row.try_get::<i64>("id")?);
        }
        Ok(ids)
    })
    .await?;

    assert!(visible_in_a.contains(&wf_a.id));
    assert!(
        !visible_in_a.contains(&wf_b.id),
        "PostgreSQL RLS must hide Org B's workflows from Org A even with no WHERE clause"
    );

    // 2. Cross-tenant INSERT inside `with_tenant_rls(org_a)` targeting `org_b` MUST fail!
    let now = laravel::now();
    let owner_a_id = owner_a.id;
    let empty_json = "{}";
    let cross_insert = with_tenant_rls(org_a, async move |tx| {
        db::query!(
            tx,
            "INSERT INTO workflows (organization_id, name, status, draft_definition_json, created_by_user_id, created_at, updated_at)
             VALUES ({org_b}, 'RLS Attack', 'draft', {empty_json}, {owner_a_id}, {now}, {now})"
        )
        .insert()
        .await
    })
    .await;

    assert!(
        cross_insert.is_err(),
        "PostgreSQL RLS WITH CHECK policy must reject cross-tenant INSERT"
    );

    // 3. Connection-pool safety: after transaction completes, `app.current_organization_id` is cleared!
    let leaked_setting = db::query!(
        "SELECT COALESCE(current_setting('app.current_organization_id', true), '') AS val"
    )
    .select_one()
    .await?
    .and_then(|r| r.try_get::<String>("val").ok())
    .unwrap_or_default();

    assert!(
        leaked_setting.is_empty(),
        "SET LOCAL tenant context must never bleed after transaction exit; got `{leaked_setting}`"
    );

    Ok(())
}
