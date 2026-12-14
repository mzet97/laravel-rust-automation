//! Migration: Enable PostgreSQL Row-Level Security (RLS) on all tenant-owned tables
//! with a non-bypassrls enforcement role (`automation_tenant_guard`) for connection-pool-safe
//! `SET LOCAL` tenant isolation (`Constitution VI`). Forward-only.

use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Non-superuser, non-bypassrls role used via `SET LOCAL ROLE automation_tenant_guard`
    // inside `src/support/rls.rs::with_tenant_rls` so RLS is strictly enforced even when
    // the connection pool authenticates as the database owner/superuser.
    db::query!(
        tx,
        "DO $$
         DECLARE
             tbl TEXT;
             tenant_tables TEXT[] := ARRAY[
                 'workflows',
                 'workflow_versions',
                 'workflow_executions',
                 'node_executions',
                 'credentials',
                 'credential_versions',
                 'audit_logs',
                 'webhook_endpoints',
                 'webhook_events',
                 'workflow_schedules',
                 'domain_event_subscriptions',
                 'human_approvals',
                 'ai_usage_logs',
                 'agent_memory_entries'
             ];
         BEGIN
             IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'automation_tenant_guard') THEN
                 CREATE ROLE automation_tenant_guard NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;
             END IF;

             GRANT USAGE ON SCHEMA public TO automation_tenant_guard;

             FOREACH tbl IN ARRAY tenant_tables LOOP
                 EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', tbl);
                 EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', tbl);
                 EXECUTE format('DROP POLICY IF EXISTS tenant_isolation ON %I', tbl);
                 EXECUTE format(
                     'CREATE POLICY tenant_isolation ON %I
                      USING (
                          NULLIF(current_setting(''app.current_organization_id'', true), '''') IS NULL
                          OR organization_id = NULLIF(current_setting(''app.current_organization_id'', true), '''')::bigint
                      )
                      WITH CHECK (
                          NULLIF(current_setting(''app.current_organization_id'', true), '''') IS NULL
                          OR organization_id = NULLIF(current_setting(''app.current_organization_id'', true), '''')::bigint
                      )',
                     tbl
                 );
                 EXECUTE format('GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE %I TO automation_tenant_guard', tbl);
             END LOOP;

             GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO automation_tenant_guard;
         END
         $$;"
    )
    .unprepared()
    .await?;

    Ok(())
}
