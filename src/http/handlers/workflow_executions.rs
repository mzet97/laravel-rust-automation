use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::workflows::ExecuteOutcome;
use crate::models::{NodeExecution, User, WorkflowExecution};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct ExecuteWorkflowInput {
    #[serde(default)]
    pub input_json: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::ExecutionsRead)?;

    let executions = WorkflowExecution::query()
        .filter(WorkflowExecution::organization_id.eq(ctx.organization.id))
        .order_by(WorkflowExecution::id.desc())
        .limit(50)
        .get()
        .await?;

    Ok(inertia::render(
        "Executions/Index",
        props! { "executions" => executions },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
    Valid(form): Valid<ExecuteWorkflowInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsExecute)?;

    let input: Value = match form.input_json.as_deref() {
        Some(raw) if !raw.trim().is_empty() => match serde_json::from_str(raw) {
            Ok(val) => val,
            Err(_) => {
                laravel::validation::invalid!(input_json => "Execution input must be valid JSON.");
            }
        },
        _ => json!({}),
    };

    match crate::actions::workflows::execute_workflow(
        ctx.organization.id,
        workflow_id,
        user.id,
        input,
    )
    .await?
    {
        ExecuteOutcome::NotFound => laravel::abort!(404),
        ExecuteOutcome::NotPublished => {
            laravel::validation::invalid!(
                input_json => "Publish the workflow before executing it."
            );
        }
        ExecuteOutcome::Started(execution) => {
            Ok(Redirect::to(format!("/executions/{}", execution.id))
                .with("status", "Workflow execution started."))
        }
    }
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(execution_id): Params<i64>,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::ExecutionsRead)?;

    let Some(execution) = WorkflowExecution::first_where(
        WorkflowExecution::id.eq(execution_id)
            & WorkflowExecution::organization_id.eq(ctx.organization.id),
    )
    .await?
    else {
        laravel::abort!(404);
    };

    let nodes = NodeExecution::query()
        .filter(
            NodeExecution::organization_id.eq(ctx.organization.id)
                & NodeExecution::execution_id.eq(execution.id),
        )
        .order_by(NodeExecution::id.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "Executions/Show",
        props! {
            "execution" => execution,
            "nodeExecutions" => nodes,
            "canCancel" => ctx.allows(Permission::ExecutionsCancel),
        },
    ))
}
