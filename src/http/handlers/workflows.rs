use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::automation::runtime::NodeRegistry;
use crate::models::{
    Credential, DomainEventSubscription, NodeExecution, User, WebhookEndpoint, Workflow,
    WorkflowExecution, WorkflowSchedule, WorkflowVersion,
};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;
use crate::support::vault;

#[laravel::input]
#[validate(authenticated)]
pub struct CreateWorkflowInput {
    #[validate(required, max_length(160))]
    pub name: String,
    #[serde(default)]
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[serde(default)]
    pub draft_definition_json: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateWorkflowInput {
    #[validate(required, max_length(160))]
    pub name: String,
    #[serde(default)]
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(required)]
    pub draft_definition_json: String,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsRead)?;

    let workflows = Workflow::query()
        .filter(Workflow::organization_id.eq(ctx.organization.id))
        .order_by(Workflow::id.desc())
        .get()
        .await?;

    Ok(inertia::render(
        "Workflows/Index",
        props! {
            "workflows" => workflows,
            "canCreate" => ctx.allows(Permission::WorkflowsCreate),
            "canDelete" => ctx.allows(Permission::WorkflowsDelete),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<CreateWorkflowInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsCreate)?;

    let wf = crate::actions::workflows::create_workflow(
        ctx.organization.id,
        user.id,
        &form.name,
        form.description.as_deref(),
        form.draft_definition_json.as_deref(),
    )
    .await?;

    Ok(Redirect::to(format!("/workflows/{}", wf.id)).with("status", "Workflow draft created."))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsRead)?;

    let Some(workflow) = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(ctx.organization.id),
    )
    .await?
    else {
        laravel::abort!(404);
    };

    let (versions, executions, credentials, webhooks, schedules, domain_events) = tokio::try_join!(
        WorkflowVersion::query()
            .filter(
                WorkflowVersion::organization_id.eq(ctx.organization.id)
                    & WorkflowVersion::workflow_id.eq(workflow.id),
            )
            .order_by(WorkflowVersion::version_number.desc())
            .get(),
        WorkflowExecution::query()
            .filter(
                WorkflowExecution::organization_id.eq(ctx.organization.id)
                    & WorkflowExecution::workflow_id.eq(workflow.id),
            )
            .order_by(WorkflowExecution::id.desc())
            .limit(20)
            .get(),
        Credential::query()
            .filter(
                Credential::organization_id.eq(ctx.organization.id)
                    & Credential::revoked_at.is_null(),
            )
            .order_by(Credential::name.asc())
            .get(),
        WebhookEndpoint::query()
            .filter(
                WebhookEndpoint::organization_id.eq(ctx.organization.id)
                    & WebhookEndpoint::workflow_id.eq(workflow.id),
            )
            .order_by(WebhookEndpoint::id.desc())
            .get(),
        WorkflowSchedule::query()
            .filter(
                WorkflowSchedule::organization_id.eq(ctx.organization.id)
                    & WorkflowSchedule::workflow_id.eq(workflow.id),
            )
            .order_by(WorkflowSchedule::id.desc())
            .get(),
        DomainEventSubscription::query()
            .filter(
                DomainEventSubscription::organization_id.eq(ctx.organization.id)
                    & DomainEventSubscription::workflow_id.eq(workflow.id),
            )
            .order_by(DomainEventSubscription::id.desc())
            .get(),
    )?;

    let latest_execution = executions.first().cloned();
    let latest_node_executions = if let Some(ref latest) = latest_execution {
        NodeExecution::query()
            .filter(
                NodeExecution::organization_id.eq(ctx.organization.id)
                    & NodeExecution::execution_id.eq(latest.id),
            )
            .order_by(NodeExecution::id.asc())
            .get()
            .await?
    } else {
        Vec::new()
    };

    let credential_summaries: Vec<serde_json::Value> = credentials
        .iter()
        .map(vault::summarize_credential)
        .collect();
    let catalog = NodeRegistry::with_builtin_nodes().catalog();

    Ok(inertia::render(
        "Workflows/Show",
        props! {
            "workflow" => workflow,
            "versions" => versions,
            "executions" => executions,
            "latestExecution" => latest_execution,
            "latestNodeExecutions" => latest_node_executions,
            "credentials" => credential_summaries,
            "nodeCatalog" => catalog,
            "webhooks" => webhooks,
            "schedules" => schedules,
            "domainEvents" => domain_events,
            "canUpdate" => ctx.allows(Permission::WorkflowsUpdate),
            "canPublish" => ctx.allows(Permission::WorkflowsPublish),
            "canExecute" => ctx.allows(Permission::WorkflowsExecute),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
    Valid(form): Valid<UpdateWorkflowInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsUpdate)?;

    let updated = crate::actions::workflows::update_draft(
        ctx.organization.id,
        workflow_id,
        user.id,
        &form.name,
        form.description.as_deref(),
        &form.draft_definition_json,
    )
    .await?;

    if updated.is_none() {
        laravel::abort!(404);
    }

    Ok(Redirect::to(format!("/workflows/{workflow_id}")).with("status", "Workflow draft saved."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsDelete)?;

    let org_id = ctx.organization.id;
    let deleted =
        db::query!("DELETE FROM workflows WHERE id = {workflow_id} AND organization_id = {org_id}")
            .delete()
            .await?;

    if deleted == 0 {
        laravel::abort!(404);
    }

    crate::actions::audit::record(
        Some(user.id),
        Some(org_id),
        "workflow.deleted",
        "workflow",
        Some(workflow_id),
        None,
    )
    .await?;

    Ok(Redirect::to("/workflows").with("status", "Workflow deleted."))
}
