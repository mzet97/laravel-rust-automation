use laravel::http::{HeaderValue, IntoResponse};
use laravel::prelude::*;

use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsRead)?;

    let Some(bundle) =
        crate::actions::workflows::export_workflow(ctx.organization.id, workflow_id).await?
    else {
        laravel::abort!(404);
    };

    let mut response = Json(bundle).into_response();
    if let Ok(disposition) = HeaderValue::from_str(&format!(
        "attachment; filename=\"workflow-{workflow_id}.json\""
    )) {
        response
            .headers_mut()
            .insert("content-disposition", disposition);
    }
    response.headers_mut().insert(
        "cache-control",
        HeaderValue::from_static("no-store, private"),
    );

    Ok(response)
}
