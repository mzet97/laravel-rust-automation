use laravel::prelude::*;

use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(execution_id): Params<i64>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::ExecutionsCancel)?;

    let cancelled = crate::actions::workflows::cancel_execution(
        ctx.organization.id,
        execution_id,
        user.id,
        "Cancelled by operator",
    )
    .await?;

    if !cancelled {
        laravel::abort!(404);
    }

    Ok(Redirect::to(format!("/executions/{execution_id}")).with("status", "Execution cancelled."))
}
