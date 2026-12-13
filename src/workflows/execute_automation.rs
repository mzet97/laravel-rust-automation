//! Native `laravel-rust 0.3.0` durable workflow interpreting versioned DAGs (ADR-003).
//!
//! All I/O executes strictly inside `run.step(...)` so workflow replays remain
//! deterministic across retries, sleeps, human approvals, and worker restarts.

use std::collections::HashMap;

use laravel::db;
use laravel::model::create;
use laravel::queue::Queueable;
use laravel::time::ToSpan;
use laravel::workflow::{self, Run, workflow};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::actions::triggers::{ApprovalDecision, create_human_approval};
use crate::automation::expressions::{EvalScope, resolve_value};
use crate::automation::graph::validator::validate_graph;
use crate::automation::graph::{ExecutionStatus, NodeExecutionStatus, WorkflowDefinition};
use crate::automation::runtime::flow_nodes::{MAX_APPROVAL_TIMEOUT_SECONDS, MAX_WAIT_SECONDS};
use crate::automation::runtime::{NodeExecError, NodeExecutionContext, NodeOutput, NodeRegistry};
use crate::models::{Workflow, WorkflowExecution, WorkflowVersion};

pub const MAX_SUBWORKFLOW_DEPTH: u8 = 5;

#[derive(Debug, Clone, Queueable)]
pub struct ExecuteAutomation {
    pub organization_id: i64,
    pub workflow_id: i64,
    pub workflow_version_id: i64,
    pub execution_id: i64,
    pub input_json: String,
    #[serde(default)]
    pub nesting_depth: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LoadedExecutionPlan {
    workflow_name: String,
    definition: WorkflowDefinition,
    topological_order: Vec<String>,
}

#[workflow(name = "automation.execute")]
impl ExecuteAutomation {
    async fn handle(self, run: &Run) -> laravel::Result<Value> {
        let org_id = self.organization_id;
        let workflow_id = self.workflow_id;
        let version_id = self.workflow_version_id;
        let execution_id = self.execution_id;
        let nesting_depth = self.nesting_depth;

        let plan: LoadedExecutionPlan = run
            .step("load:definition", async move {
                load_and_mark_running(org_id, workflow_id, version_id, execution_id).await
            })
            .tries(1)
            .await?;

        let trigger_input: Value =
            serde_json::from_str(&self.input_json).unwrap_or_else(|_| json!({}));

        let nodes_by_id: HashMap<&str, _> = plan
            .definition
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n))
            .collect();

        let mut incoming_by_target: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
        for edge in &plan.definition.edges {
            incoming_by_target
                .entry(edge.target.as_str())
                .or_default()
                .push((edge.source.as_str(), edge.source_port.as_str()));
        }

        let registry = NodeRegistry::with_builtin_nodes();
        let mut active_ports: HashMap<String, String> = HashMap::new();
        let mut node_outputs: Map<String, Value> = Map::new();
        let mut last_output = trigger_input.clone();

        for (seq, node_id) in plan.topological_order.iter().enumerate() {
            let Some(node_spec) = nodes_by_id.get(node_id.as_str()).copied() else {
                continue;
            };

            let incoming = incoming_by_target.get(node_id.as_str());
            let mut active_source_input: Option<Value> = None;
            let mut active_branches = Map::new();
            let mut active_items = Vec::new();

            let is_eligible = match incoming {
                None => true,
                Some(edges) => {
                    let mut matched = false;
                    for (src_id, required_port) in edges {
                        if active_ports.get(*src_id).map(String::as_str) == Some(*required_port) {
                            matched = true;
                            if let Some(src_record) = node_outputs.get(*src_id)
                                && let Some(out) = src_record.get("output")
                            {
                                active_source_input = Some(out.clone());
                                active_branches.insert((*src_id).to_string(), out.clone());
                                active_items.push(out.clone());
                            }
                        }
                    }
                    matched
                }
            };

            let step_key = format!("node:{node_id}:seq:{seq}");

            if !is_eligible {
                let nid = node_id.clone();
                let ntype = node_spec.node_type.clone();
                let skey = step_key.clone();
                run.step(format!("skip:{step_key}"), async move {
                    record_node_skipped(org_id, execution_id, &nid, &ntype, &skey).await
                })
                .tries(1)
                .await?;
                continue;
            }

            let descriptor = registry
                .descriptor(&node_spec.node_type, node_spec.version)
                .ok_or_else(|| {
                    workflow::fatal(laravel::Error::msg(format!(
                        "node type `{}` v{} not registered",
                        node_spec.node_type, node_spec.version
                    )))
                })?;

            let node_input = if node_spec.node_type == "flow.merge" {
                json!({
                    "branches": active_branches,
                    "items": active_items,
                })
            } else {
                active_source_input.unwrap_or_else(|| trigger_input.clone())
            };

            let scope = EvalScope {
                input: trigger_input.clone(),
                nodes: node_outputs.clone(),
                execution: json!({
                    "id": execution_id,
                    "run_id": run.id().to_string(),
                }),
                workflow: json!({
                    "id": workflow_id,
                    "version_id": version_id,
                    "name": plan.workflow_name,
                }),
                variables: json!({}),
            };

            // Durable native `flow.wait` using `run.sleep(...)`
            if node_spec.node_type == "flow.wait" {
                let wait_seconds = node_spec
                    .config
                    .get("seconds")
                    .and_then(Value::as_u64)
                    .unwrap_or(1)
                    .clamp(1, u64::from(MAX_WAIT_SECONDS));
                let nid = node_spec.id.clone();
                let ntype = node_spec.node_type.clone();
                let skey = step_key.clone();
                let input_clone = node_input.clone();

                run.step(format!("wait:enter:{step_key}"), async move {
                    mark_waiting_node(org_id, execution_id, &nid, &ntype, &skey, &input_clone).await
                })
                .tries(1)
                .await?;

                let dur_secs = i64::try_from(wait_seconds).unwrap_or(1);
                run.sleep(dur_secs.seconds()).await?;

                let skey_done = step_key.clone();
                let output_payload = json!({
                    "waited_seconds": wait_seconds,
                    "input": node_input,
                });
                let out_clone = output_payload.clone();
                let output: NodeOutput = run
                    .step(format!("wait:complete:{step_key}"), async move {
                        complete_waiting_node(org_id, execution_id, &skey_done, "output", out_clone)
                            .await
                    })
                    .tries(1)
                    .await?;

                active_ports.insert(node_id.clone(), output.port.clone());
                last_output = output.data.clone();
                node_outputs.insert(
                    node_id.clone(),
                    json!({ "port": output.port, "output": output.data }),
                );
                continue;
            }

            // Durable native `flow.human_approval` using `run.wait_for(...)`
            if node_spec.node_type == "flow.human_approval" {
                let wait_token = format!("approval:{org_id}:{execution_id}:{step_key}");
                let raw_prompt = node_spec
                    .config
                    .get("prompt")
                    .cloned()
                    .unwrap_or_else(|| Value::String("Approval required".into()));
                let prompt = match resolve_value(&raw_prompt, &scope) {
                    Ok(Value::String(s)) => s,
                    Ok(other) => other.to_string(),
                    Err(e) => return Err(workflow::fatal(laravel::Error::msg(e.to_string()))),
                };
                let timeout_secs = node_spec
                    .config
                    .get("timeout_seconds")
                    .and_then(Value::as_u64)
                    .map(|v| u32::try_from(v).unwrap_or(3600))
                    .unwrap_or(3600)
                    .clamp(60, MAX_APPROVAL_TIMEOUT_SECONDS);

                let nid = node_spec.id.clone();
                let ntype = node_spec.node_type.clone();
                let skey = step_key.clone();
                let token_clone = wait_token.clone();
                let prompt_clone = prompt.clone();
                let input_clone = node_input.clone();

                let approval_id: i64 = run
                    .step(format!("approval:create:{step_key}"), async move {
                        mark_waiting_node(org_id, execution_id, &nid, &ntype, &skey, &input_clone)
                            .await?;
                        let rec = create_human_approval(
                            org_id,
                            execution_id,
                            &nid,
                            &token_clone,
                            &prompt_clone,
                        )
                        .await?;
                        Ok::<i64, laravel::Error>(rec.id)
                    })
                    .tries(1)
                    .await?;

                let decision = run
                    .wait_for::<ApprovalDecision>(&wait_token)
                    .timeout(i64::from(timeout_secs).seconds())
                    .await?;

                let skey_done = step_key.clone();
                let output: NodeOutput = run
                    .step(format!("approval:complete:{step_key}"), async move {
                        let (port, data) = match decision {
                            Some(d) if d.approved => (
                                "approved",
                                json!({
                                    "approval_id": approval_id,
                                    "status": "approved",
                                    "decided_by_user_id": d.decided_by_user_id,
                                    "note": d.note,
                                }),
                            ),
                            Some(d) => (
                                "rejected",
                                json!({
                                    "approval_id": approval_id,
                                    "status": "rejected",
                                    "decided_by_user_id": d.decided_by_user_id,
                                    "note": d.note,
                                }),
                            ),
                            None => {
                                let now = laravel::now().timestamp();
                                db::query!(
                                    "UPDATE human_approvals
                                     SET status = 'timed_out', decided_at = {now}, updated_at = {now}
                                     WHERE id = {approval_id} AND organization_id = {org_id} AND status = 'pending'"
                                )
                                .update()
                                .await?;
                                (
                                    "timed_out",
                                    json!({
                                        "approval_id": approval_id,
                                        "status": "timed_out",
                                    }),
                                )
                            }
                        };
                        complete_waiting_node(org_id, execution_id, &skey_done, port, data).await
                    })
                    .tries(1)
                    .await?;

                active_ports.insert(node_id.clone(), output.port.clone());
                last_output = output.data.clone();
                node_outputs.insert(
                    node_id.clone(),
                    json!({ "port": output.port, "output": output.data }),
                );
                continue;
            }

            // Tenant-scoped bounded `flow.sub_workflow`
            if node_spec.node_type == "flow.sub_workflow" {
                let spec_owned = node_spec.clone();
                let skey = step_key.clone();
                let output: NodeOutput = run
                    .step(step_key, async move {
                        execute_sub_workflow_step(
                            org_id,
                            execution_id,
                            &spec_owned,
                            &skey,
                            scope,
                            node_input,
                            nesting_depth,
                        )
                        .await
                    })
                    .tries(1)
                    .await?;

                active_ports.insert(node_id.clone(), output.port.clone());
                last_output = output.data.clone();
                node_outputs.insert(
                    node_id.clone(),
                    json!({ "port": output.port, "output": output.data }),
                );
                continue;
            }

            let retry = node_spec.retry.clone().unwrap_or(descriptor.default_retry);
            let max_attempts = retry.max_attempts.clamp(1, 10);
            let timeout_secs = node_spec
                .timeout_seconds
                .unwrap_or(descriptor.default_timeout_seconds)
                .clamp(1, 300);
            let backoffs: Vec<_> = if retry.backoff_seconds.is_empty() {
                vec![5.seconds()]
            } else {
                retry
                    .backoff_seconds
                    .iter()
                    .map(|s| i64::from(*s).seconds())
                    .collect()
            };

            let spec_owned = node_spec.clone();
            let skey = step_key.clone();
            let output: NodeOutput = run
                .step(step_key, async move {
                    execute_single_node(
                        org_id,
                        workflow_id,
                        execution_id,
                        &spec_owned,
                        &skey,
                        max_attempts,
                        timeout_secs,
                        scope,
                        node_input,
                    )
                    .await
                })
                .tries(max_attempts)
                .backoff(backoffs)
                .timeout(i64::from(timeout_secs).seconds())
                .await?;

            active_ports.insert(node_id.clone(), output.port.clone());
            last_output = output.data.clone();
            node_outputs.insert(
                node_id.clone(),
                json!({
                    "port": output.port,
                    "output": output.data,
                }),
            );
        }

        let final_summary = json!({
            "output": last_output,
            "nodes": node_outputs,
        });
        let summary_clone = final_summary.clone();

        run.step("finalize:completed", async move {
            mark_execution_completed(org_id, execution_id, &summary_clone).await
        })
        .tries(1)
        .await?;

        Ok(final_summary)
    }

    async fn failed(self, error: &laravel::Error) {
        let _ = mark_execution_failed(self.organization_id, self.execution_id, &error.to_string())
            .await;
    }
}

async fn mark_waiting_node(
    organization_id: i64,
    execution_id: i64,
    node_id: &str,
    node_type: &str,
    step_key: &str,
    node_input: &Value,
) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let waiting = ExecutionStatus::Waiting.as_str();
    let running = NodeExecutionStatus::Running.as_str();
    let input_str = node_input.to_string();

    db::query!(
        "UPDATE workflow_executions
         SET status = {waiting}, updated_at = {now}
         WHERE id = {execution_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    db::query!(
        "INSERT INTO node_executions (organization_id, execution_id, node_id, node_type, step_key, status, attempts, input_json, started_at, created_at, updated_at)
         VALUES ({organization_id}, {execution_id}, {node_id}, {node_type}, {step_key}, {running}, 1, {input_str}, {now}, {now}, {now})
         ON CONFLICT (execution_id, step_key)
         DO UPDATE SET status = {running}, input_json = {input_str}, updated_at = {now}"
    )
    .insert()
    .await?;

    Ok(())
}

async fn complete_waiting_node(
    organization_id: i64,
    execution_id: i64,
    step_key: &str,
    port: &str,
    data: Value,
) -> laravel::Result<NodeOutput> {
    let now = laravel::now().timestamp();
    let running = ExecutionStatus::Running.as_str();
    let completed = NodeExecutionStatus::Completed.as_str();
    let output_str = data.to_string();

    db::query!(
        "UPDATE workflow_executions
         SET status = {running}, updated_at = {now}
         WHERE id = {execution_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    db::query!(
        "UPDATE node_executions
         SET status = {completed}, output_port = {port}, output_json = {output_str},
             error_message = NULL, finished_at = {now}, updated_at = {now}
         WHERE execution_id = {execution_id} AND step_key = {step_key} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    Ok(NodeOutput::on_port(port, data))
}

async fn execute_sub_workflow_step(
    organization_id: i64,
    parent_execution_id: i64,
    node_spec: &crate::automation::graph::NodeSpec,
    step_key: &str,
    scope: EvalScope,
    node_input: Value,
    current_depth: u8,
) -> laravel::Result<NodeOutput> {
    if current_depth >= MAX_SUBWORKFLOW_DEPTH {
        return Err(workflow::fatal(laravel::Error::msg(format!(
            "sub-workflow maximum nesting depth ({MAX_SUBWORKFLOW_DEPTH}) exceeded"
        ))));
    }

    let target_workflow_id = node_spec
        .config
        .get("workflow_id")
        .and_then(Value::as_i64)
        .ok_or_else(|| {
            workflow::fatal(laravel::Error::msg(
                "`flow.sub_workflow` requires an integer `workflow_id`",
            ))
        })?;

    // Strict tenant isolation: child workflow MUST belong to the exact same organization.
    let target = Workflow::first_where(
        Workflow::id.eq(target_workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await?
    .ok_or_else(|| {
        workflow::fatal(laravel::Error::msg(format!(
            "sub-workflow #{target_workflow_id} not found in this organization"
        )))
    })?;

    let child_version_id = target.published_version_id.ok_or_else(|| {
        workflow::fatal(laravel::Error::msg(format!(
            "sub-workflow #{target_workflow_id} has no published version"
        )))
    })?;

    let child_input = if let Some(tpl) = node_spec.config.get("input_template") {
        resolve_value(tpl, &scope)
            .map_err(|e| workflow::fatal(laravel::Error::msg(e.to_string())))?
    } else {
        node_input.clone()
    };

    mark_waiting_node(
        organization_id,
        parent_execution_id,
        &node_spec.id,
        &node_spec.node_type,
        step_key,
        &child_input,
    )
    .await?;

    let child_exec = create!(WorkflowExecution {
        organization_id: organization_id,
        workflow_id: target_workflow_id,
        workflow_version_id: child_version_id,
        trigger_kind: "sub_workflow".to_string(),
        status: ExecutionStatus::Running.as_str().to_string(),
        triggered_by_user_id: None,
        input_json: child_input.to_string(),
    })
    .await?;

    let child_plan = load_and_mark_running(
        organization_id,
        target_workflow_id,
        child_version_id,
        child_exec.id,
    )
    .await?;

    let child_result = run_dag_inline(
        organization_id,
        target_workflow_id,
        child_version_id,
        child_exec.id,
        &child_plan,
        child_input,
        current_depth + 1,
    )
    .await;

    match child_result {
        Ok(summary) => {
            mark_execution_completed(organization_id, child_exec.id, &summary).await?;
            complete_waiting_node(
                organization_id,
                parent_execution_id,
                step_key,
                "output",
                json!({
                    "child_execution_id": child_exec.id,
                    "workflow_id": target_workflow_id,
                    "output": summary.get("output").cloned().unwrap_or(Value::Null),
                }),
            )
            .await
        }
        Err(err) => {
            let msg = err.to_string();
            let _ = mark_execution_failed(organization_id, child_exec.id, &msg).await;
            let now = laravel::now().timestamp();
            let failed = NodeExecutionStatus::Failed.as_str();
            db::query!(
                "UPDATE node_executions
                 SET status = {failed}, error_message = {msg}, finished_at = {now}, updated_at = {now}
                 WHERE execution_id = {parent_execution_id} AND step_key = {step_key} AND organization_id = {organization_id}"
            )
            .update()
            .await?;
            Err(workflow::fatal(laravel::Error::msg(format!(
                "sub-workflow #{target_workflow_id} failed: {msg}"
            ))))
        }
    }
}

fn run_dag_inline<'a>(
    organization_id: i64,
    workflow_id: i64,
    version_id: i64,
    execution_id: i64,
    plan: &'a LoadedExecutionPlan,
    trigger_input: Value,
    nesting_depth: u8,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = laravel::Result<Value>> + Send + 'a>> {
    Box::pin(async move {
        let nodes_by_id: HashMap<&str, _> = plan
            .definition
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n))
            .collect();

        let mut incoming_by_target: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
        for edge in &plan.definition.edges {
            incoming_by_target
                .entry(edge.target.as_str())
                .or_default()
                .push((edge.source.as_str(), edge.source_port.as_str()));
        }

        let registry = NodeRegistry::with_builtin_nodes();
        let mut active_ports: HashMap<String, String> = HashMap::new();
        let mut node_outputs: Map<String, Value> = Map::new();
        let mut last_output = trigger_input.clone();

        for (seq, node_id) in plan.topological_order.iter().enumerate() {
            let Some(node_spec) = nodes_by_id.get(node_id.as_str()).copied() else {
                continue;
            };

            let incoming = incoming_by_target.get(node_id.as_str());
            let mut active_source_input: Option<Value> = None;
            let mut active_branches = Map::new();
            let mut active_items = Vec::new();
            let is_eligible = match incoming {
                None => true,
                Some(edges) => {
                    let mut matched = false;
                    for (src_id, required_port) in edges {
                        if active_ports.get(*src_id).map(String::as_str) == Some(*required_port) {
                            matched = true;
                            if let Some(src_record) = node_outputs.get(*src_id)
                                && let Some(out) = src_record.get("output")
                            {
                                active_source_input = Some(out.clone());
                                active_branches.insert((*src_id).to_string(), out.clone());
                                active_items.push(out.clone());
                            }
                        }
                    }
                    matched
                }
            };

            let step_key = format!("sub:d{nesting_depth}:node:{node_id}:seq:{seq}");
            if !is_eligible {
                record_node_skipped(
                    organization_id,
                    execution_id,
                    node_id,
                    &node_spec.node_type,
                    &step_key,
                )
                .await?;
                continue;
            }

            let node_input = if node_spec.node_type == "flow.merge" {
                json!({ "branches": active_branches, "items": active_items })
            } else {
                active_source_input.unwrap_or_else(|| trigger_input.clone())
            };

            let scope = EvalScope {
                input: trigger_input.clone(),
                nodes: node_outputs.clone(),
                execution: json!({ "id": execution_id }),
                workflow: json!({
                    "id": workflow_id,
                    "version_id": version_id,
                    "name": plan.workflow_name,
                }),
                variables: json!({}),
            };

            let output = if node_spec.node_type == "flow.sub_workflow" {
                execute_sub_workflow_step(
                    organization_id,
                    execution_id,
                    node_spec,
                    &step_key,
                    scope,
                    node_input,
                    nesting_depth,
                )
                .await?
            } else {
                let Some(executor) = registry.get(&node_spec.node_type, node_spec.version) else {
                    return Err(laravel::Error::msg(format!(
                        "unregistered node `{}` v{}",
                        node_spec.node_type, node_spec.version
                    )));
                };
                let ctx = NodeExecutionContext {
                    organization_id,
                    workflow_id,
                    execution_id,
                    node_id: node_spec.id.clone(),
                    credential_id: node_spec.credential_id,
                    idempotency_key: step_key.clone(),
                    timeout_seconds: node_spec.timeout_seconds.unwrap_or(15),
                    scope,
                };
                executor
                    .execute(&ctx, node_spec.config.clone(), node_input)
                    .await
                    .map_err(|e| laravel::Error::msg(e.to_string()))?
            };

            active_ports.insert(node_id.clone(), output.port.clone());
            last_output = output.data.clone();
            node_outputs.insert(
                node_id.clone(),
                json!({ "port": output.port, "output": output.data }),
            );
        }

        Ok(json!({
            "output": last_output,
            "nodes": node_outputs,
        }))
    })
}

async fn load_and_mark_running(
    organization_id: i64,
    workflow_id: i64,
    version_id: i64,
    execution_id: i64,
) -> laravel::Result<LoadedExecutionPlan> {
    let version = WorkflowVersion::first_where(
        WorkflowVersion::id.eq(version_id)
            & WorkflowVersion::organization_id.eq(organization_id)
            & WorkflowVersion::workflow_id.eq(workflow_id),
    )
    .await?
    .ok_or_else(|| workflow::fatal(laravel::Error::msg("workflow version not found")))?;

    let wf = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await?
    .ok_or_else(|| workflow::fatal(laravel::Error::msg("workflow not found")))?;

    let definition: WorkflowDefinition =
        serde_json::from_str(&version.definition_json).map_err(|e| {
            workflow::fatal(laravel::Error::msg(format!("invalid definition JSON: {e}")))
        })?;

    let registry = NodeRegistry::with_builtin_nodes();
    let validated = validate_graph(&definition, &registry).map_err(|issues| {
        let msg = issues
            .into_iter()
            .map(|i| i.message)
            .collect::<Vec<_>>()
            .join("; ");
        workflow::fatal(laravel::Error::msg(format!(
            "workflow graph validation failed: {msg}"
        )))
    })?;

    let now = laravel::now().timestamp();
    let running = ExecutionStatus::Running.as_str();
    db::query!(
        "UPDATE workflow_executions
         SET status = {running}, started_at = COALESCE(started_at, {now}), updated_at = {now}
         WHERE id = {execution_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    Ok(LoadedExecutionPlan {
        workflow_name: wf.name,
        definition,
        topological_order: validated.topological_order,
    })
}

#[allow(clippy::too_many_arguments)]
async fn execute_single_node(
    organization_id: i64,
    workflow_id: i64,
    execution_id: i64,
    node_spec: &crate::automation::graph::NodeSpec,
    step_key: &str,
    max_attempts: u32,
    timeout_seconds: u32,
    scope: EvalScope,
    node_input: Value,
) -> laravel::Result<NodeOutput> {
    let step = workflow::current_step();
    let attempt = i32::try_from(step.attempt()).unwrap_or(1);
    let idempotency_key = step.key().to_owned();

    let now = laravel::now().timestamp();
    let input_str = node_input.to_string();
    let running = NodeExecutionStatus::Running.as_str();
    let node_id = &node_spec.id;
    let node_type = &node_spec.node_type;

    db::query!(
        "INSERT INTO node_executions (organization_id, execution_id, node_id, node_type, step_key, status, attempts, input_json, started_at, created_at, updated_at)
         VALUES ({organization_id}, {execution_id}, {node_id}, {node_type}, {step_key}, {running}, {attempt}, {input_str}, {now}, {now}, {now})
         ON CONFLICT (execution_id, step_key)
         DO UPDATE SET status = {running}, attempts = {attempt}, input_json = {input_str}, updated_at = {now}"
    )
    .insert()
    .await?;

    let registry = NodeRegistry::with_builtin_nodes();
    let Some(executor) = registry.get(&node_spec.node_type, node_spec.version) else {
        return Err(workflow::fatal(laravel::Error::msg(format!(
            "unregistered node `{}` v{}",
            node_spec.node_type, node_spec.version
        ))));
    };

    let ctx = NodeExecutionContext {
        organization_id,
        workflow_id,
        execution_id,
        node_id: node_spec.id.clone(),
        credential_id: node_spec.credential_id,
        idempotency_key,
        timeout_seconds,
        scope,
    };

    match executor
        .execute(&ctx, node_spec.config.clone(), node_input)
        .await
    {
        Ok(output) => {
            let finished = laravel::now().timestamp();
            let completed = NodeExecutionStatus::Completed.as_str();
            let port = &output.port;
            let output_str = output.data.to_string();
            db::query!(
                "UPDATE node_executions
                 SET status = {completed}, output_port = {port}, output_json = {output_str},
                     error_message = NULL, finished_at = {finished}, updated_at = {finished}
                 WHERE execution_id = {execution_id} AND step_key = {step_key} AND organization_id = {organization_id}"
            )
            .update()
            .await?;
            Ok(output)
        }
        Err(NodeExecError::Fatal(msg)) => {
            let finished = laravel::now().timestamp();
            let failed = NodeExecutionStatus::Failed.as_str();
            db::query!(
                "UPDATE node_executions
                 SET status = {failed}, error_message = {msg}, finished_at = {finished}, updated_at = {finished}
                 WHERE execution_id = {execution_id} AND step_key = {step_key} AND organization_id = {organization_id}"
            )
            .update()
            .await?;
            Err(workflow::fatal(laravel::Error::msg(msg)))
        }
        Err(NodeExecError::Retryable(msg)) => {
            let finished = laravel::now().timestamp();
            let next_status = if step.attempt() >= max_attempts {
                NodeExecutionStatus::Failed.as_str()
            } else {
                NodeExecutionStatus::Retrying.as_str()
            };
            db::query!(
                "UPDATE node_executions
                 SET status = {next_status}, error_message = {msg}, updated_at = {finished}
                 WHERE execution_id = {execution_id} AND step_key = {step_key} AND organization_id = {organization_id}"
            )
            .update()
            .await?;
            Err(laravel::Error::msg(msg))
        }
    }
}

async fn record_node_skipped(
    organization_id: i64,
    execution_id: i64,
    node_id: &str,
    node_type: &str,
    step_key: &str,
) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let skipped = NodeExecutionStatus::Skipped.as_str();
    db::query!(
        "INSERT INTO node_executions (organization_id, execution_id, node_id, node_type, step_key, status, attempts, started_at, finished_at, created_at, updated_at)
         VALUES ({organization_id}, {execution_id}, {node_id}, {node_type}, {step_key}, {skipped}, 0, {now}, {now}, {now}, {now})
         ON CONFLICT (execution_id, step_key)
         DO UPDATE SET status = {skipped}, finished_at = {now}, updated_at = {now}"
    )
    .insert()
    .await?;

    Ok(())
}

async fn mark_execution_completed(
    organization_id: i64,
    execution_id: i64,
    output: &Value,
) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let completed = ExecutionStatus::Completed.as_str();
    let output_str = output.to_string();
    db::query!(
        "UPDATE workflow_executions
         SET status = {completed}, output_json = {output_str}, error_message = NULL,
             finished_at = {now}, updated_at = {now}
         WHERE id = {execution_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    Ok(())
}

async fn mark_execution_failed(
    organization_id: i64,
    execution_id: i64,
    error_message: &str,
) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let failed = ExecutionStatus::Failed.as_str();
    db::query!(
        "UPDATE workflow_executions
         SET status = {failed}, error_message = {error_message}, finished_at = {now}, updated_at = {now}
         WHERE id = {execution_id} AND organization_id = {organization_id}"
    )
    .update()
    .await?;

    Ok(())
}
