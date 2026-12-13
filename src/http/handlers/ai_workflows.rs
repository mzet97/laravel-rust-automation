use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::workflows::create_workflow;
use crate::automation::ai::builder::generate_workflow_preview;
use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct AiDraftWorkflowInput {
    #[validate(required, max_length(2000))]
    pub prompt: String,
    #[serde(default)]
    pub save_draft: bool,
}

/// Generates a validated declarative workflow preview from natural language.
/// When `save_draft = true`, persists strictly as `status = "draft"` (`published_version_id = None`)
/// — NEVER auto-publishing or auto-activating (`FR-705`, `AC-704`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<AiDraftWorkflowInput>,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsCreate)?;

    let preview = generate_workflow_preview(&form.prompt);

    if !form.save_draft {
        return Ok(Response::new((
            StatusCode::OK,
            Json(json!({ "preview": preview })),
        )));
    }

    if !preview.valid {
        return Ok(Response::new((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "invalid_generated_workflow",
                "preview": preview,
            })),
        )));
    }

    let def_json = serde_json::to_string_pretty(&preview.definition)?;
    let wf = create_workflow(
        ctx.organization.id,
        user.id,
        &preview.name,
        Some(&preview.description),
        Some(&def_json),
    )
    .await?;

    Ok(Response::new((
        StatusCode::CREATED,
        Json(json!({
            "workflow_id": wf.id,
            "status": wf.status,
            "published_version_id": wf.published_version_id,
            "draft_only": true,
            "preview": preview,
        })),
    )))
}
