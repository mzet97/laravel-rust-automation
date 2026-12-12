use laravel::prelude::*;

use crate::actions::workflows::PublishOutcome;
use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsPublish)?;

    match crate::actions::workflows::publish_workflow(ctx.organization.id, workflow_id, user.id)
        .await?
    {
        PublishOutcome::NotFound => laravel::abort!(404),
        PublishOutcome::ValidationFailed(issues) => {
            let summary = issues
                .into_iter()
                .map(|i| format!("{}: {}", i.path, i.message))
                .collect::<Vec<_>>()
                .join(" | ");
            laravel::validation::invalid!(draft_definition_json => summary);
        }
        PublishOutcome::Published(version) => Ok(Redirect::to(format!("/workflows/{workflow_id}"))
            .with(
                "status",
                format!("Published immutable version v{}.", version.version_number),
            )),
    }
}
