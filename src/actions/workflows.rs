//! Tenant-scoped workflow lifecycle actions: create, update draft, validate,
//! immutable version publish, execution dispatch, and cancellation.

use laravel::db;
use laravel::model::create;
use laravel::workflow;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::automation::graph::validator::{ValidationIssue, validate_for_organization};
use crate::automation::graph::{ExecutionStatus, WorkflowDefinition, WorkflowStatus};
use crate::automation::runtime::NodeRegistry;
use crate::models::{Workflow, WorkflowExecution, WorkflowVersion};
use crate::workflows::ExecuteAutomation;

pub fn default_draft_definition() -> WorkflowDefinition {
    WorkflowDefinition {
        schema_version: 1,
        nodes: vec![crate::automation::graph::NodeSpec {
            id: "trigger_1".into(),
            node_type: "trigger.manual".into(),
            version: 1,
            label: Some("Manual Trigger".into()),
            config: json!({}),
            credential_id: None,
            retry: None,
            timeout_seconds: None,
            position: Some(crate::automation::graph::NodePosition { x: 100.0, y: 100.0 }),
        }],
        edges: vec![],
        policies: Default::default(),
    }
}

pub async fn create_workflow(
    organization_id: i64,
    actor_user_id: i64,
    name: &str,
    description: Option<&str>,
    definition_json: Option<&str>,
) -> laravel::Result<Workflow> {
    let raw_def = match definition_json {
        Some(raw) if !raw.trim().is_empty() => raw.trim().to_string(),
        _ => serde_json::to_string_pretty(&default_draft_definition())?,
    };

    let wf = create!(Workflow {
        organization_id: organization_id,
        name: name.trim().to_string(),
        description: description.map(|d| d.trim().to_string()),
        status: WorkflowStatus::Draft.as_str().to_string(),
        draft_definition_json: raw_def,
        created_by_user_id: actor_user_id,
    })
    .await?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "workflow.created",
        "workflow",
        Some(wf.id),
        Some(json!({ "name": wf.name })),
    )
    .await?;

    Ok(wf)
}

pub async fn update_draft(
    organization_id: i64,
    workflow_id: i64,
    actor_user_id: i64,
    name: &str,
    description: Option<&str>,
    definition_json: &str,
) -> laravel::Result<Option<Workflow>> {
    let now = laravel::now().timestamp();
    let trimmed_name = name.trim();
    let desc = description.map(|d| d.trim().to_string());

    let updated = db::query!(
        "UPDATE workflows
         SET name = {trimmed_name}, description = {desc}, draft_definition_json = {definition_json}, updated_at = {now}
         WHERE id = {workflow_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    if updated == 0 {
        return Ok(None);
    }

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "workflow.draft_updated",
        "workflow",
        Some(workflow_id),
        Some(json!({ "name": trimmed_name })),
    )
    .await?;

    Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await
}

pub enum PublishOutcome {
    NotFound,
    ValidationFailed(Vec<ValidationIssue>),
    Published(WorkflowVersion),
}

pub async fn publish_workflow(
    organization_id: i64,
    workflow_id: i64,
    actor_user_id: i64,
) -> laravel::Result<PublishOutcome> {
    let Some(wf) = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await?
    else {
        return Ok(PublishOutcome::NotFound);
    };

    let definition: WorkflowDefinition = match serde_json::from_str(&wf.draft_definition_json) {
        Ok(def) => def,
        Err(err) => {
            return Ok(PublishOutcome::ValidationFailed(vec![ValidationIssue {
                code: "invalid_json".into(),
                path: "$".into(),
                message: format!("Workflow definition is not valid JSON: {err}"),
            }]));
        }
    };

    let registry = NodeRegistry::with_builtin_nodes();
    if let Err(issues) = validate_for_organization(organization_id, &definition, &registry).await? {
        return Ok(PublishOutcome::ValidationFailed(issues));
    }

    let canonical_json = serde_json::to_string(&definition)?;
    let sha256 = hex::encode(Sha256::digest(canonical_json.as_bytes()));
    let schema_version = i32::try_from(definition.schema_version).unwrap_or(1);
    let now = laravel::now().timestamp();
    let published_status = WorkflowStatus::Published.as_str();

    let version = db::transaction(async move |tx| {
        let row = db::query!(
            tx,
            "SELECT COALESCE(MAX(version_number), 0)::int AS max_ver
             FROM workflow_versions
             WHERE workflow_id = {workflow_id} AND organization_id = {organization_id}"
        )
        .select_one()
        .await?;

        let next_ver: i32 = row
            .map(|r| r.try_get::<i32>("max_ver"))
            .transpose()?
            .unwrap_or(0)
            + 1;

        let version_row = db::query!(
            tx,
            "INSERT INTO workflow_versions (organization_id, workflow_id, version_number, schema_version, definition_json, definition_sha256, published_by_user_id, created_at)
             VALUES ({organization_id}, {workflow_id}, {next_ver}, {schema_version}, {canonical_json}, {sha256}, {actor_user_id}, {now})
             RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("failed to insert workflow_version"))?;

        let version_id: i64 = version_row.try_get("id")?;

        db::query!(
            tx,
            "UPDATE workflows
             SET published_version_id = {version_id}, status = {published_status}, updated_at = {now}
             WHERE id = {workflow_id} AND organization_id = {organization_id}"
        )
        .update()
        .await?;

        let ver = WorkflowVersion::find(version_id)
            .await?
            .ok_or_else(|| laravel::Error::msg("published workflow version missing"))?;

        Ok(ver)
    })
    .await?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "workflow.published",
        "workflow_version",
        Some(version.id),
        Some(json!({
            "workflow_id": workflow_id,
            "version_number": version.version_number,
        })),
    )
    .await?;

    Ok(PublishOutcome::Published(version))
}

pub enum ExecuteOutcome {
    NotFound,
    NotPublished,
    Started(Box<WorkflowExecution>),
}

pub async fn execute_workflow(
    organization_id: i64,
    workflow_id: i64,
    actor_user_id: i64,
    input: Value,
) -> laravel::Result<ExecuteOutcome> {
    let Some(wf) = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await?
    else {
        return Ok(ExecuteOutcome::NotFound);
    };

    let Some(version_id) = wf.published_version_id else {
        return Ok(ExecuteOutcome::NotPublished);
    };

    let input_json = serde_json::to_string(&input)?;

    let execution = create!(WorkflowExecution {
        organization_id: organization_id,
        workflow_id: workflow_id,
        workflow_version_id: version_id,
        trigger_kind: "manual".to_string(),
        status: ExecutionStatus::Queued.as_str().to_string(),
        triggered_by_user_id: Some(actor_user_id),
        input_json: input_json.clone(),
    })
    .await?;

    let run_id = ExecuteAutomation {
        organization_id,
        workflow_id,
        workflow_version_id: version_id,
        execution_id: execution.id,
        input_json,
    }
    .start()
    .attribute("organization_id", organization_id.to_string())
    .attribute("workflow_id", workflow_id.to_string())
    .attribute("execution_id", execution.id.to_string())
    .await?;

    let now = laravel::now().timestamp();
    let exec_id = execution.id;
    db::query!(
        "UPDATE workflow_executions
         SET workflow_run_id = {run_id}, updated_at = {now}
         WHERE id = {exec_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "workflow.executed",
        "workflow_execution",
        Some(execution.id),
        Some(json!({
            "workflow_id": workflow_id,
            "workflow_version_id": version_id,
            "run_id": run_id.to_string(),
        })),
    )
    .await?;

    let refreshed = WorkflowExecution::find(execution.id)
        .await?
        .unwrap_or(execution);

    Ok(ExecuteOutcome::Started(Box::new(refreshed)))
}

pub async fn cancel_execution(
    organization_id: i64,
    execution_id: i64,
    actor_user_id: i64,
    reason: &str,
) -> laravel::Result<bool> {
    let Some(execution) = WorkflowExecution::first_where(
        WorkflowExecution::id.eq(execution_id)
            & WorkflowExecution::organization_id.eq(organization_id),
    )
    .await?
    else {
        return Ok(false);
    };

    if let Some(run_id) = execution.workflow_run_id {
        workflow::cancel(run_id).reason(reason).await?;
    }

    let now = laravel::now().timestamp();
    let cancelled = ExecutionStatus::Cancelled.as_str();
    db::query!(
        "UPDATE workflow_executions
         SET status = {cancelled}, error_message = {reason}, finished_at = COALESCE(finished_at, {now}), updated_at = {now}
         WHERE id = {execution_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "execution.cancelled",
        "workflow_execution",
        Some(execution_id),
        Some(json!({ "reason": reason })),
    )
    .await?;

    Ok(true)
}
