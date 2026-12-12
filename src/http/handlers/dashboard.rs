use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{AuditLog, Credential, OrganizationMember, User};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    let org_id = ctx.organization.id;

    let (member_count, credential_count) = tokio::try_join!(
        OrganizationMember::query()
            .filter(OrganizationMember::organization_id.eq(org_id))
            .count(),
        Credential::query()
            .filter(Credential::organization_id.eq(org_id) & Credential::revoked_at.is_null())
            .count(),
    )?;

    let recent_audit = if ctx.allows(Permission::AuditRead) {
        AuditLog::query()
            .filter(AuditLog::organization_id.eq(org_id))
            .order_by(AuditLog::id.desc())
            .limit(8)
            .get()
            .await?
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Dashboard",
        props! {
            "stats" => json!({
                "members": member_count,
                "credentials": credential_count,
                "workflows": 0,
                "executions": 0,
            }),
            "recentAudit" => recent_audit,
        },
    ))
}
