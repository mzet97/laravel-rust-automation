use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::triggers::{create_schedule, create_webhook_endpoint, subscribe_domain_event};
use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct CreateWebhookInput {
    #[serde(default)]
    pub environment: Option<String>,
    #[serde(default)]
    pub require_signature: Option<bool>,
    #[serde(default)]
    pub response_mode: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateScheduleInput {
    #[validate(required, max_length(120))]
    pub cron_expression: String,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub overlap_policy: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateDomainEventInput {
    #[validate(required, max_length(120))]
    pub event_name: String,
}

pub async fn store_webhook(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
    Valid(form): Valid<CreateWebhookInput>,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsUpdate)?;

    let Some((endpoint, raw_secret)) = create_webhook_endpoint(
        ctx.organization.id,
        workflow_id,
        user.id,
        form.environment.as_deref().unwrap_or("production"),
        form.require_signature.unwrap_or(true),
        form.response_mode.as_deref().unwrap_or("async"),
    )
    .await?
    else {
        laravel::abort!(404);
    };

    Ok(Response::new((
        StatusCode::CREATED,
        Json(json!({
            "id": endpoint.id,
            "workflow_id": endpoint.workflow_id,
            "path_token": endpoint.path_token,
            "webhook_path": format!("/api/webhooks/{}", endpoint.path_token),
            "environment": endpoint.environment,
            "require_signature": endpoint.require_signature,
            "signing_secret": raw_secret,
        })),
    )))
}

pub async fn store_schedule(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
    Valid(form): Valid<CreateScheduleInput>,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsUpdate)?;

    match create_schedule(
        ctx.organization.id,
        workflow_id,
        user.id,
        &form.cron_expression,
        form.timezone.as_deref().unwrap_or("UTC"),
        form.overlap_policy.as_deref().unwrap_or("skip"),
    )
    .await?
    {
        Ok(Some(schedule)) => Ok(Response::new((
            StatusCode::CREATED,
            Json(json!({
                "id": schedule.id,
                "workflow_id": schedule.workflow_id,
                "cron_expression": schedule.cron_expression,
                "timezone": schedule.timezone,
                "overlap_policy": schedule.overlap_policy,
                "next_run_at": schedule.next_run_at,
            })),
        ))),
        Ok(None) => laravel::abort!(404),
        Err(msg) => Ok(Response::new((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "invalid_schedule",
                "message": msg,
            })),
        ))),
    }
}

pub async fn store_domain_event(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
    Valid(form): Valid<CreateDomainEventInput>,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsUpdate)?;

    let Some(sub) =
        subscribe_domain_event(ctx.organization.id, workflow_id, user.id, &form.event_name).await?
    else {
        laravel::abort!(404);
    };

    Ok(Response::new((
        StatusCode::CREATED,
        Json(json!({
            "id": sub.id,
            "workflow_id": sub.workflow_id,
            "event_name": sub.event_name,
            "is_active": sub.is_active,
        })),
    )))
}
