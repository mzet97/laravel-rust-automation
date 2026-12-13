use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsRead)?;

    let templates = crate::actions::workflows::builtin_templates();

    Ok(inertia::render(
        "Templates/Index",
        props! {
            "templates" => templates,
            "canInstall" => ctx.allows(Permission::WorkflowsCreate),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(slug): Params<String>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsCreate)?;

    let Some(wf) =
        crate::actions::workflows::install_template(ctx.organization.id, user.id, &slug).await?
    else {
        laravel::abort!(404);
    };

    Ok(Redirect::to(format!("/workflows/{}", wf.id))
        .with("status", "Template installed as draft workflow."))
}
