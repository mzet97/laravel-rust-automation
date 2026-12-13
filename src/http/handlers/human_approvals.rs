use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::triggers::{ApprovalDecisionOutcome, decide_human_approval};
use crate::models::{HumanApproval, User};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct ApprovalDecisionInput {
    pub approved: bool,
    #[serde(default)]
    #[validate(max_length(500))]
    pub note: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::ExecutionsRead)?;

    let approvals = HumanApproval::query()
        .filter(HumanApproval::organization_id.eq(ctx.organization.id))
        .order_by(HumanApproval::id.desc())
        .limit(50)
        .get()
        .await?;

    Ok(Response::new(Json(json!({ "data": approvals }))))
}

pub async fn decide(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(approval_id): Params<i64>,
    Valid(form): Valid<ApprovalDecisionInput>,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsExecute)?;

    match decide_human_approval(
        ctx.organization.id,
        approval_id,
        user.id,
        form.approved,
        form.note.as_deref(),
    )
    .await?
    {
        ApprovalDecisionOutcome::NotFound => laravel::abort!(404),
        ApprovalDecisionOutcome::AlreadyDecided => Ok(Response::new((
            StatusCode::CONFLICT,
            Json(json!({
                "error": "already_decided",
                "message": "Approval has already been decided."
            })),
        ))),
        ApprovalDecisionOutcome::Decided(approval) => Ok(Response::new(Json(json!({
            "id": approval.id,
            "status": approval.status,
            "execution_id": approval.execution_id,
            "decided_by_user_id": approval.decided_by_user_id,
        })))),
    }
}
