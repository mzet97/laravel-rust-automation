//! M4 Integration Tests — SPEC-004 (`AC-401`–`AC-405`).
//!
//! Verifies HMAC/replay/idempotency webhooks, `FOR UPDATE SKIP LOCKED` cron schedules
//! with overlap protection, tenant-scoped domain events, durable `flow.wait` &
//! `flow.human_approval` with cross-tenant 404 isolation, plus `flow.switch`,
//! `flow.filter`, `flow.merge`, bounded `flow.loop`, tenant-scoped `flow.sub_workflow`,
//! and `flow.stop_error`.

use app::actions::tenancy::create_organization;
use app::actions::triggers::{dispatch_domain_event, dispatch_due_schedules, sign_webhook_payload};
use app::actions::workflows::{PublishOutcome, create_workflow, publish_workflow};
use app::models::{HumanApproval, NodeExecution, User, WorkflowExecution};
use app::workflows::ExecuteAutomation;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

fn authed_session(org_id: i64) -> Value {
    json!({
        "mfa": { "verified": true },
        "tenancy": { "active_organization_id": org_id },
    })
}

async fn make_user_and_org(email: &str, org_name: &str) -> laravel::Result<(User, i64)> {
    let user = create!(User {
        name: org_name.to_string(),
        email: email.to_string(),
        email_verified_at: laravel::now(),
        password: "StrongPass123!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    let org = create_organization(&user, org_name, None).await?;
    Ok((user, org.id))
}

#[laravel::test]
async fn ac_401_webhook_hmac_replay_and_idempotency_deduplication(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("wh-owner@example.com", "Webhook Org").await?;

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "wh", "type": "trigger.webhook", "version": 1, "config": {} },
            {
                "id": "tag",
                "type": "data.set_fields",
                "version": 1,
                "config": { "fields": { "processed": true } }
            }
        ],
        "edges": [
            { "source": "wh", "source_port": "output", "target": "tag", "target_port": "input" }
        ]
    });

    let wf = create_workflow(
        org_id,
        owner.id,
        "Webhook Flow",
        None,
        Some(&def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(_) = publish_workflow(org_id, wf.id, owner.id).await? else {
        panic!("expected publish success");
    };

    let created = app
        .post(format!("/workflows/{}/webhooks", wf.id))
        .acting_as(&owner)
        .with_session(authed_session(org_id))
        .json(json!({ "environment": "production", "require_signature": true }))
        .await;
    created.assert_status(201);
    let created_json: Value = created.json();
    let webhook_path = created_json["webhook_path"].as_str().unwrap().to_string();
    let secret = created_json["signing_secret"].as_str().unwrap().to_string();

    let payload = json!({ "order_id": 99 });
    let raw_body = serde_json::to_string(&payload)?;
    let now_secs = laravel::now().timestamp().as_second();

    // 1. Missing headers -> 401
    app.post(&webhook_path)
        .json(payload.clone())
        .await
        .assert_status(401);

    // 2. Bad HMAC signature -> 401
    app.post(&webhook_path)
        .header("X-Automation-Timestamp", now_secs.to_string())
        .header(
            "X-Automation-Signature",
            "sha256=0000000000000000000000000000000000000000000000000000000000000000",
        )
        .json(payload.clone())
        .await
        .assert_status(401);

    // 3. Expired timestamp (>300s) -> 401
    let stale_ts = now_secs - 600;
    let stale_sig = sign_webhook_payload(&secret, stale_ts, raw_body.as_bytes());
    app.post(&webhook_path)
        .header("X-Automation-Timestamp", stale_ts.to_string())
        .header("X-Automation-Signature", stale_sig)
        .json(payload.clone())
        .await
        .assert_status(401);

    // 4. Valid HMAC + Idempotency-Key -> 202 Accepted
    let valid_sig = sign_webhook_payload(&secret, now_secs, raw_body.as_bytes());
    let accepted = app
        .post(&webhook_path)
        .header("X-Automation-Timestamp", now_secs.to_string())
        .header("X-Automation-Signature", valid_sig.clone())
        .header("Idempotency-Key", "evt-dedup-001")
        .json(payload.clone())
        .await;
    accepted.assert_status(202);
    let first_exec_id = accepted.json()["execution_id"].as_i64().unwrap();

    // 5. Duplicate Idempotency-Key -> 200 duplicate returning same execution_id
    let dup = app
        .post(&webhook_path)
        .header("X-Automation-Timestamp", now_secs.to_string())
        .header("X-Automation-Signature", valid_sig)
        .header("Idempotency-Key", "evt-dedup-001")
        .json(payload)
        .await;
    dup.assert_status(200);
    let dup_json: Value = dup.json();
    assert_eq!(dup_json["status"], "duplicate");
    assert_eq!(dup_json["execution_id"].as_i64(), Some(first_exec_id));

    let total_execs = WorkflowExecution::query()
        .filter(WorkflowExecution::workflow_id.eq(wf.id))
        .get()
        .await?;
    assert_eq!(total_execs.len(), 1);
    assert_eq!(total_execs[0].trigger_kind, "webhook");

    Ok(())
}

#[laravel::test]
async fn ac_402_cron_schedule_dispatch_and_overlap_skip(app: Application) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("sched-owner@example.com", "Schedule Org").await?;

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "s", "type": "trigger.schedule", "version": 1, "config": {} }
        ],
        "edges": []
    });
    let wf = create_workflow(org_id, owner.id, "Cron Flow", None, Some(&def.to_string())).await?;
    let PublishOutcome::Published(version) = publish_workflow(org_id, wf.id, owner.id).await?
    else {
        panic!("expected publish");
    };

    // Invalid cron -> 422
    app.post(format!("/workflows/{}/schedules", wf.id))
        .acting_as(&owner)
        .with_session(authed_session(org_id))
        .json(json!({ "cron_expression": "not a cron", "timezone": "UTC" }))
        .await
        .assert_status(422);

    // Valid cron -> 201
    let res = app
        .post(format!("/workflows/{}/schedules", wf.id))
        .acting_as(&owner)
        .with_session(authed_session(org_id))
        .json(json!({ "cron_expression": "*/5 * * * *", "timezone": "UTC", "overlap_policy": "skip" }))
        .await;
    res.assert_status(201);
    let sched_id = res.json()["id"].as_i64().unwrap();

    // Mark schedule due right now and dispatch
    let now_secs = laravel::now().timestamp().as_second();
    let past_ts = laravel::time::Timestamp::from_second(now_secs - 10).unwrap();
    laravel::db::query!(
        "UPDATE workflow_schedules SET next_run_at = {past_ts} WHERE id = {sched_id}"
    )
    .update()
    .await?;

    let dispatched = dispatch_due_schedules(now_secs).await?;
    assert_eq!(dispatched, 1);

    // Calling again immediately dispatches 0 because next_run_at moved forward
    assert_eq!(dispatch_due_schedules(now_secs).await?, 0);

    // Insert an active waiting execution and force schedule due again -> overlap_policy="skip" skips!
    create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: version.id,
        trigger_kind: "schedule".to_string(),
        status: "waiting".to_string(),
        triggered_by_user_id: None,
        input_json: "{}".to_string(),
    })
    .await?;

    laravel::db::query!(
        "UPDATE workflow_schedules SET next_run_at = {past_ts} WHERE id = {sched_id}"
    )
    .update()
    .await?;

    assert_eq!(dispatch_due_schedules(now_secs).await?, 0);

    Ok(())
}

#[laravel::test]
async fn ac_403_domain_event_triggers_are_strictly_tenant_isolated(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, org_a) = make_user_and_org("ev-a@example.com", "Event Org A").await?;
    let (owner_b, org_b) = make_user_and_org("ev-b@example.com", "Event Org B").await?;

    let def = json!({
        "schema_version": 1,
        "nodes": [{ "id": "ev", "type": "trigger.domain_event", "version": 1, "config": { "event_name": "OrderCreated" } }],
        "edges": []
    });

    let wf_a = create_workflow(
        org_a,
        owner_a.id,
        "Org A Order Flow",
        None,
        Some(&def.to_string()),
    )
    .await?;
    let wf_b = create_workflow(
        org_b,
        owner_b.id,
        "Org B Order Flow",
        None,
        Some(&def.to_string()),
    )
    .await?;
    publish_workflow(org_a, wf_a.id, owner_a.id).await?;
    publish_workflow(org_b, wf_b.id, owner_b.id).await?;

    app.post(format!("/workflows/{}/events", wf_a.id))
        .acting_as(&owner_a)
        .with_session(authed_session(org_a))
        .json(json!({ "event_name": "OrderCreated" }))
        .await
        .assert_status(201);

    app.post(format!("/workflows/{}/events", wf_b.id))
        .acting_as(&owner_b)
        .with_session(authed_session(org_b))
        .json(json!({ "event_name": "OrderCreated" }))
        .await
        .assert_status(201);

    let triggered = dispatch_domain_event(org_a, "OrderCreated", json!({ "order_id": 42 })).await?;
    assert_eq!(triggered.len(), 1);
    assert_eq!(triggered[0].organization_id, org_a);
    assert_eq!(triggered[0].workflow_id, wf_a.id);

    let org_b_execs = WorkflowExecution::query()
        .filter(WorkflowExecution::organization_id.eq(org_b))
        .get()
        .await?;
    assert!(
        org_b_execs.is_empty(),
        "Org B must never be triggered by Org A's event"
    );

    Ok(())
}

#[laravel::test]
async fn ac_404_durable_wait_and_human_approval_with_cross_tenant_isolation(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, org_a) = make_user_and_org("ap-a@example.com", "Approval Org A").await?;
    let (owner_b, org_b) = make_user_and_org("ap-b@example.com", "Approval Org B").await?;

    // 1. Durable flow.wait (300s)
    let wait_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "pause", "type": "flow.wait", "version": 1, "config": { "seconds": 300 } },
            { "id": "done", "type": "data.set_fields", "version": 1, "config": { "fields": { "after_wait": true } } }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "pause", "target_port": "input" },
            { "source": "pause", "source_port": "output", "target": "done", "target_port": "input" }
        ]
    });
    let wait_wf = create_workflow(
        org_a,
        owner_a.id,
        "Wait Flow",
        None,
        Some(&wait_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(wait_ver) =
        publish_workflow(org_a, wait_wf.id, owner_a.id).await?
    else {
        panic!("expected publish");
    };
    let wait_exec = create!(WorkflowExecution {
        organization_id: org_a,
        workflow_id: wait_wf.id,
        workflow_version_id: wait_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner_a.id),
        input_json: "{}".to_string(),
    })
    .await?;

    let wait_run = app
        .workflow(ExecuteAutomation {
            organization_id: org_a,
            workflow_id: wait_wf.id,
            workflow_version_id: wait_ver.id,
            execution_id: wait_exec.id,
            input_json: "{}".to_string(),
            nesting_depth: 0,
        })
        .await;
    wait_run.assert_sleeping();

    let mid = WorkflowExecution::find(wait_exec.id).await?.unwrap();
    assert_eq!(mid.status, "waiting");

    app.travel(6.minutes());
    wait_run.advance().await.assert_completed();
    let done_exec = WorkflowExecution::find(wait_exec.id).await?.unwrap();
    assert_eq!(done_exec.status, "completed");

    // 2. Durable flow.human_approval + cross-tenant 404 isolation
    let approval_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "gate", "type": "flow.human_approval", "version": 1, "config": { "prompt": "Approve deployment?", "timeout_seconds": 3600 } },
            { "id": "yes_branch", "type": "data.set_fields", "version": 1, "config": { "fields": { "outcome": "deployed" } } },
            { "id": "no_branch", "type": "data.set_fields", "version": 1, "config": { "fields": { "outcome": "aborted" } } }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "gate", "target_port": "input" },
            { "source": "gate", "source_port": "approved", "target": "yes_branch", "target_port": "input" },
            { "source": "gate", "source_port": "rejected", "target": "no_branch", "target_port": "input" }
        ]
    });
    let ap_wf = create_workflow(
        org_a,
        owner_a.id,
        "Approval Flow",
        None,
        Some(&approval_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(ap_ver) = publish_workflow(org_a, ap_wf.id, owner_a.id).await?
    else {
        panic!("expected publish");
    };
    let ap_exec = create!(WorkflowExecution {
        organization_id: org_a,
        workflow_id: ap_wf.id,
        workflow_version_id: ap_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner_a.id),
        input_json: "{}".to_string(),
    })
    .await?;

    let ap_run = app
        .workflow(ExecuteAutomation {
            organization_id: org_a,
            workflow_id: ap_wf.id,
            workflow_version_id: ap_ver.id,
            execution_id: ap_exec.id,
            input_json: "{}".to_string(),
            nesting_depth: 0,
        })
        .await;

    let approval = HumanApproval::first_where(HumanApproval::execution_id.eq(ap_exec.id))
        .await?
        .expect("pending human approval must exist");
    assert_eq!(approval.status, "pending");
    ap_run.assert_waiting_for(&approval.wait_token);

    // Cross-tenant attacker (Org B) gets 404
    app.post(format!("/approvals/{}/decisions", approval.id))
        .acting_as(&owner_b)
        .with_session(authed_session(org_b))
        .json(json!({ "approved": true, "note": "cross-tenant attack" }))
        .await
        .assert_status(404);

    // Authorized Org A operator approves -> resumes workflow!
    app.post(format!("/approvals/{}/decisions", approval.id))
        .acting_as(&owner_a)
        .with_session(authed_session(org_a))
        .json(json!({ "approved": true, "note": "LGTM" }))
        .await
        .assert_status(200);

    ap_run.advance().await.assert_completed();

    let node_rows = NodeExecution::query()
        .filter(NodeExecution::execution_id.eq(ap_exec.id))
        .get()
        .await?;
    let yes_node = node_rows
        .iter()
        .find(|n| n.node_id == "yes_branch")
        .unwrap();
    let no_node = node_rows.iter().find(|n| n.node_id == "no_branch").unwrap();
    assert_eq!(yes_node.status, "completed");
    assert_eq!(no_node.status, "skipped");

    Ok(())
}

#[laravel::test]
async fn ac_405_switch_filter_merge_bounded_loop_subworkflow_and_stop_error(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, org_a) = make_user_and_org("flow-a@example.com", "Flow Org A").await?;
    let (owner_b, org_b) = make_user_and_org("flow-b@example.com", "Flow Org B").await?;

    // Child workflow in Org A
    let child_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "calc", "type": "data.set_fields", "version": 1, "config": { "fields": { "child_tag": "ok" } } }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "calc", "target_port": "input" }]
    });
    let child_a = create_workflow(
        org_a,
        owner_a.id,
        "Child A",
        None,
        Some(&child_def.to_string()),
    )
    .await?;
    publish_workflow(org_a, child_a.id, owner_a.id).await?;

    // Child workflow in Org B (for negative cross-tenant sub-workflow test)
    let child_b = create_workflow(
        org_b,
        owner_b.id,
        "Child B",
        None,
        Some(&child_def.to_string()),
    )
    .await?;
    publish_workflow(org_b, child_b.id, owner_b.id).await?;

    // Main DAG testing switch, filter, fan-out -> merge, bounded loop, and same-org sub_workflow
    let main_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "sw", "type": "flow.switch", "version": 1, "config": { "expression": "input.tier", "cases": ["gold", "silver"] } },
            { "id": "flt", "type": "flow.filter", "version": 1, "config": { "condition": "input.active == true" } },
            { "id": "b1", "type": "data.set_fields", "version": 1, "config": { "keep_existing": false, "fields": { "left": 10 } } },
            { "id": "b2", "type": "data.set_fields", "version": 1, "config": { "keep_existing": false, "fields": { "right": 20 } } },
            { "id": "join", "type": "flow.merge", "version": 1, "config": { "mode": "object" } },
            {
                "id": "lp",
                "type": "flow.loop",
                "version": 1,
                "config": {
                    "items_expression": "input.tags",
                    "max_iterations": 5,
                    "strict_limit": true,
                    "item_template": { "idx": "{{ variables.index }}", "tag": "{{ upper(variables.item) }}" }
                }
            },
            { "id": "sub", "type": "flow.sub_workflow", "version": 1, "config": { "workflow_id": child_a.id } }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "sw", "target_port": "input" },
            { "source": "sw", "source_port": "case_0", "target": "flt", "target_port": "input" },
            { "source": "flt", "source_port": "pass", "target": "b1", "target_port": "input" },
            { "source": "flt", "source_port": "pass", "target": "b2", "target_port": "input" },
            { "source": "b1", "source_port": "output", "target": "join", "target_port": "input" },
            { "source": "b2", "source_port": "output", "target": "join", "target_port": "input" },
            { "source": "join", "source_port": "output", "target": "lp", "target_port": "input" },
            { "source": "lp", "source_port": "output", "target": "sub", "target_port": "input" }
        ]
    });

    let main_wf = create_workflow(
        org_a,
        owner_a.id,
        "Advanced DAG",
        None,
        Some(&main_def.to_string()),
    )
    .await?;
    let main_ver = match publish_workflow(org_a, main_wf.id, owner_a.id).await? {
        PublishOutcome::Published(v) => v,
        PublishOutcome::ValidationFailed(issues) => panic!("validation failed: {issues:?}"),
        PublishOutcome::NotFound => panic!("workflow not found"),
    };
    let main_exec = create!(WorkflowExecution {
        organization_id: org_a,
        workflow_id: main_wf.id,
        workflow_version_id: main_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner_a.id),
        input_json: json!({ "tier": "gold", "active": true, "tags": ["rust", "laravel"] })
            .to_string(),
    })
    .await?;

    let main_run = app
        .workflow(ExecuteAutomation {
            organization_id: org_a,
            workflow_id: main_wf.id,
            workflow_version_id: main_ver.id,
            execution_id: main_exec.id,
            input_json: main_exec.input_json.clone(),
            nesting_depth: 0,
        })
        .await;
    main_run.assert_completed();

    let saved = WorkflowExecution::find(main_exec.id).await?.unwrap();
    let out: Value = serde_json::from_str(saved.output_json.as_deref().unwrap())?;
    assert_eq!(out["nodes"]["join"]["output"]["merged"]["left"], 10);
    assert_eq!(out["nodes"]["join"]["output"]["merged"]["right"], 20);
    assert_eq!(out["nodes"]["lp"]["output"]["iterations"], 2);
    assert_eq!(out["nodes"]["lp"]["output"]["results"][0]["tag"], "RUST");
    assert_eq!(out["nodes"]["sub"]["output"]["output"]["child_tag"], "ok");

    // Negative test 1: loop exceeding strict max_iterations fails closed
    let bad_loop_exec = create!(WorkflowExecution {
        organization_id: org_a,
        workflow_id: main_wf.id,
        workflow_version_id: main_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner_a.id),
        input_json: json!({ "tier": "gold", "active": true, "tags": ["1","2","3","4","5","6"] })
            .to_string(),
    })
    .await?;
    app.workflow(ExecuteAutomation {
        organization_id: org_a,
        workflow_id: main_wf.id,
        workflow_version_id: main_ver.id,
        execution_id: bad_loop_exec.id,
        input_json: bad_loop_exec.input_json.clone(),
        nesting_depth: 0,
    })
    .await
    .assert_failed();

    // Negative test 2: cross-tenant sub-workflow call fails closed
    let cross_sub_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "evil_sub", "type": "flow.sub_workflow", "version": 1, "config": { "workflow_id": child_b.id } }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "evil_sub", "target_port": "input" }]
    });
    let cross_wf = create_workflow(
        org_a,
        owner_a.id,
        "Cross Sub",
        None,
        Some(&cross_sub_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(cross_ver) =
        publish_workflow(org_a, cross_wf.id, owner_a.id).await?
    else {
        panic!("expected publish");
    };
    let cross_exec = create!(WorkflowExecution {
        organization_id: org_a,
        workflow_id: cross_wf.id,
        workflow_version_id: cross_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner_a.id),
        input_json: "{}".to_string(),
    })
    .await?;
    app.workflow(ExecuteAutomation {
        organization_id: org_a,
        workflow_id: cross_wf.id,
        workflow_version_id: cross_ver.id,
        execution_id: cross_exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_failed();

    // Negative test 3: flow.stop_error aborts fatally on attempt 1
    let stop_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "halt", "type": "flow.stop_error", "version": 1, "config": { "message": "Invalid state detected" } }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "halt", "target_port": "input" }]
    });
    let stop_wf = create_workflow(
        org_a,
        owner_a.id,
        "Stop Flow",
        None,
        Some(&stop_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(stop_ver) =
        publish_workflow(org_a, stop_wf.id, owner_a.id).await?
    else {
        panic!("expected publish");
    };
    let stop_exec = create!(WorkflowExecution {
        organization_id: org_a,
        workflow_id: stop_wf.id,
        workflow_version_id: stop_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner_a.id),
        input_json: "{}".to_string(),
    })
    .await?;
    app.workflow(ExecuteAutomation {
        organization_id: org_a,
        workflow_id: stop_wf.id,
        workflow_version_id: stop_ver.id,
        execution_id: stop_exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_failed_with("Invalid state detected");

    Ok(())
}
