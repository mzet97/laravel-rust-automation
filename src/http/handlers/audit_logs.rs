use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{AuditLog, User};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::AuditRead)?;

    let logs = AuditLog::query()
        .filter(AuditLog::organization_id.eq(ctx.organization.id))
        .order_by(AuditLog::id.desc())
        .limit(100)
        .get()
        .await?;

    Ok(inertia::render(
        "AuditLogs/Index",
        props! { "logs" => logs },
    ))
}
