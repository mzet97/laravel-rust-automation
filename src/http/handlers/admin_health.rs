use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::automation::runtime::NodeRegistry;
use crate::automation::sdk::registered_extension_names;
use crate::automation::security::ssrf::allowlist_from_env;
use crate::models::{
    AuditLog, Credential, HumanApproval, User, WebhookEndpoint, Workflow, WorkflowExecution,
    WorkflowSchedule,
};
use crate::support::authorization::Permission;
use crate::support::rls::{TENANT_RLS_TABLE_COUNT, count_rls_protected_tables};
use crate::support::tenancy::TenantContext;

pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::AuditRead)?;

    let org_id = ctx.organization.id;
    let db_ok = db::query!("SELECT 1 AS ok")
        .select_one()
        .await
        .map(|row| row.is_some())
        .unwrap_or(false);
    let rls_count = count_rls_protected_tables().await.unwrap_or(0);

    let (
        workflow_count,
        execution_count,
        pending_approvals,
        active_credentials,
        webhook_count,
        schedule_count,
        audit_count,
    ) = tokio::try_join!(
        Workflow::query()
            .filter(Workflow::organization_id.eq(org_id))
            .count(),
        WorkflowExecution::query()
            .filter(WorkflowExecution::organization_id.eq(org_id))
            .count(),
        HumanApproval::query()
            .filter(HumanApproval::organization_id.eq(org_id) & HumanApproval::status.eq("pending"))
            .count(),
        Credential::query()
            .filter(Credential::organization_id.eq(org_id) & Credential::revoked_at.is_null())
            .count(),
        WebhookEndpoint::query()
            .filter(WebhookEndpoint::organization_id.eq(org_id))
            .count(),
        WorkflowSchedule::query()
            .filter(WorkflowSchedule::organization_id.eq(org_id))
            .count(),
        AuditLog::query()
            .filter(AuditLog::organization_id.eq(org_id))
            .count(),
    )?;

    let ai_row = db::query!(
        "SELECT
            COALESCE(SUM(total_tokens), 0)::bigint AS tokens,
            COALESCE(SUM(cost_micro_cents), 0)::bigint AS micro_cents,
            COUNT(*)::bigint AS calls
         FROM ai_usage_logs
         WHERE organization_id = {org_id}"
    )
    .select_one()
    .await?;

    let ai_tokens = ai_row
        .as_ref()
        .and_then(|r| r.try_get::<i64>("tokens").ok())
        .unwrap_or(0);
    let ai_cost_micro_cents = ai_row
        .as_ref()
        .and_then(|r| r.try_get::<i64>("micro_cents").ok())
        .unwrap_or(0);
    let ai_calls = ai_row
        .as_ref()
        .and_then(|r| r.try_get::<i64>("calls").ok())
        .unwrap_or(0);

    let node_count = NodeRegistry::with_builtin_nodes().catalog().len();
    let extensions = registered_extension_names();
    let allowlist_entries = allowlist_from_env().len();

    Ok(inertia::render(
        "Admin/Health",
        props! {
            "health" => json!({
                "version": env!("CARGO_PKG_VERSION"),
                "license": "MIT",
                "database_connected": db_ok,
                "rls_forced_tables": rls_count,
                "rls_expected_tables": TENANT_RLS_TABLE_COUNT,
                "registered_nodes": node_count,
                "registered_extensions": extensions,
                "ssrf_allowlist_entries": allowlist_entries,
            }),
            "metrics" => json!({
                "workflows": workflow_count,
                "executions": execution_count,
                "pending_approvals": pending_approvals,
                "active_credentials": active_credentials,
                "webhooks": webhook_count,
                "schedules": schedule_count,
                "audit_events": audit_count,
                "ai_calls": ai_calls,
                "ai_total_tokens": ai_tokens,
                "ai_cost_micro_cents": ai_cost_micro_cents,
            }),
        },
    ))
}
