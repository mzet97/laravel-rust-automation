use laravel::prelude::*;

use crate::actions::workflows::ImportOutcome;
use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct ImportWorkflowInput {
    #[validate(required)]
    pub bundle_json: String,
    #[serde(default)]
    #[validate(max_length(160))]
    pub name: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ImportWorkflowInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsCreate)?;

    match crate::actions::workflows::import_workflow(
        ctx.organization.id,
        user.id,
        &form.bundle_json,
        form.name.as_deref(),
    )
    .await?
    {
        ImportOutcome::ValidationFailed(issues) => {
            let msg = issues
                .into_iter()
                .map(|i| format!("{}: {}", i.path, i.message))
                .collect::<Vec<_>>()
                .join(" | ");
            laravel::validation::invalid!(bundle_json => msg);
        }
        ImportOutcome::Imported(wf) => Ok(Redirect::to(format!("/workflows/{}", wf.id))
            .with("status", "Workflow imported as draft.")),
    }
}
