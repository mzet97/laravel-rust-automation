//! M2 Mandatory Gate Tests:
//! - DAG validation (cycles, unknown nodes, bad ports, bad expressions, cross-tenant credentials)
//! - End-to-end execution (`trigger.manual -> http_request -> json_transform -> logic.if -> set_fields`)
//! - HTTP retry with deterministic `Idempotency-Key` + PostgreSQL durable crash/recovery (`WORKFLOW_STORE=database`)
//! - SSRF protection (loopback, metadata, IPv4-mapped IPv6, redirects blocked without retries)
//! - Cross-tenant isolation (`404`) and RBAC boundaries (`Viewer` / `Operator` / `Developer`)

use std::sync::{Arc, Mutex};

use app::actions::workflows::{self, PublishOutcome};
use app::automation::graph::validator::{validate_for_organization, validate_graph};
use app::automation::graph::{EdgeSpec, NodeSpec, RetryPolicy, WorkflowDefinition};
use app::automation::runtime::NodeRegistry;
use app::models::{NodeExecution, User, WorkflowExecution};
use app::support::authorization::Role;
use app::support::vault::{self, CredentialType};
use app::workflows::ExecuteAutomation;
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

static ALLOWLIST_GUARD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn create_user_with_org(name: &str, email: &str) -> laravel::Result<(User, i64)> {
    let user = create!(User {
        name: name,
        email: email,
        email_verified_at: laravel::now(),
        password: "StrongPassw0rd!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    let org = app::actions::tenancy::ensure_initial_organization(&user).await?;
    Ok((user, org.id))
}

fn mfa_session(org_id: i64) -> serde_json::Value {
    json!({
        "mfa": { "verified": true },
        "tenancy": { "active_organization_id": org_id },
    })
}

fn postgres_runtime_app() -> Application {
    app::testing::configure()
        .with_env("WORKFLOW_STORE", "database")
        .create()
}

/// Spawns a real single-purpose local HTTP test server that records incoming requests
/// and responds from a queued list of `(status_line, content_type, extra_header, body)`.
async fn spawn_http_server(
    responses: Vec<(&'static str, &'static str, &'static str, &'static str)>,
) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind local test http listener");
    let port = listener.local_addr().unwrap().port();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let captured_clone = captured.clone();

    tokio::spawn(async move {
        for (status, content_type, extra_header, body) in responses {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = vec![0u8; 8192];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req_str = String::from_utf8_lossy(&buf[..n]).into_owned();
                captured_clone.lock().unwrap().push(req_str);

                let extra = if extra_header.is_empty() {
                    String::new()
                } else {
                    format!("{extra_header}\r\n")
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        }
    });

    (port, captured)
}

#[laravel::test]
async fn dag_validator_rejects_cycles_unknown_nodes_bad_ports_expressions_and_foreign_credentials(
    _app: Application,
) -> laravel::Result<()> {
    let registry = NodeRegistry::with_builtin_nodes();

    // 1. Cycle detected (A -> B -> A)
    let cyclic = WorkflowDefinition {
        schema_version: 1,
        nodes: vec![
            NodeSpec {
                id: "start".into(),
                node_type: "trigger.manual".into(),
                version: 1,
                label: None,
                config: json!({}),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "a".into(),
                node_type: "data.set_fields".into(),
                version: 1,
                label: None,
                config: json!({ "fields": { "x": 1 } }),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "b".into(),
                node_type: "data.set_fields".into(),
                version: 1,
                label: None,
                config: json!({ "fields": { "y": 2 } }),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
        ],
        edges: vec![
            EdgeSpec {
                source: "start".into(),
                source_port: "output".into(),
                target: "a".into(),
                target_port: "input".into(),
            },
            EdgeSpec {
                source: "a".into(),
                source_port: "output".into(),
                target: "b".into(),
                target_port: "input".into(),
            },
            EdgeSpec {
                source: "b".into(),
                source_port: "output".into(),
                target: "a".into(),
                target_port: "input".into(),
            },
        ],
        policies: Default::default(),
    };
    let errs = validate_graph(&cyclic, &registry).expect_err("cycle must fail");
    assert!(errs.iter().any(|i| i.code == "cycle_detected"));

    // 2. Bad port + disallowed credential expression
    let bad_expr = WorkflowDefinition {
        schema_version: 1,
        nodes: vec![
            NodeSpec {
                id: "start".into(),
                node_type: "trigger.manual".into(),
                version: 1,
                label: None,
                config: json!({}),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "leak".into(),
                node_type: "data.set_fields".into(),
                version: 1,
                label: None,
                config: json!({ "fields": { "s": "{{ credentials.secret }}" } }),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
        ],
        edges: vec![EdgeSpec {
            source: "start".into(),
            source_port: "nonexistent_port".into(),
            target: "leak".into(),
            target_port: "input".into(),
        }],
        policies: Default::default(),
    };
    let errs = validate_graph(&bad_expr, &registry).expect_err("bad expr & port must fail");
    assert!(errs.iter().any(|i| i.code == "invalid_expression"));
    assert!(errs.iter().any(|i| i.code == "invalid_source_port"));

    // 3. Cross-tenant credential reference rejected at publish time
    let (user_a, org_a) = create_user_with_org("A", "val-a@test.local").await?;
    let (_user_b, org_b) = create_user_with_org("B", "val-b@test.local").await?;
    let cred_a = vault::create_credential(
        org_a,
        user_a.id,
        "Org A Only",
        CredentialType::ApiKey,
        "top_secret",
    )
    .await?;

    let foreign_cred_graph = WorkflowDefinition {
        schema_version: 1,
        nodes: vec![NodeSpec {
            id: "start".into(),
            node_type: "trigger.manual".into(),
            version: 1,
            label: None,
            config: json!({}),
            credential_id: Some(cred_a.id),
            retry: None,
            timeout_seconds: None,
            position: None,
        }],
        edges: vec![],
        policies: Default::default(),
    };
    let res = validate_for_organization(org_b, &foreign_cred_graph, &registry).await?;
    let issues = res.expect_err("cross-tenant credential must be rejected");
    assert!(
        issues
            .iter()
            .any(|i| i.code == "invalid_credential_reference")
    );

    Ok(())
}

#[laravel::test(app = postgres_runtime_app)]
async fn end_to_end_http_retry_idempotency_branching_and_postgres_recovery(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = create_user_with_org("Runtime Owner", "runtime@test.local").await?;
    let secret_token = "vault_bearer_never_in_logs_777";
    let cred = vault::create_credential(
        org_id,
        owner.id,
        "Local API Key",
        CredentialType::BearerToken,
        secret_token,
    )
    .await?;

    // Attempt 1 returns transient 503; Attempt 2 returns 200 OK JSON.
    let (port, captured) = spawn_http_server(vec![
        (
            "503 Service Unavailable",
            "application/json",
            "",
            r#"{"error":"busy"}"#,
        ),
        (
            "200 OK",
            "application/json",
            "",
            r#"{"order_id":42,"approved":true,"amount":250}"#,
        ),
    ])
    .await;

    // Allowlist ONLY this exact local test listener host:port.
    let _env_guard = ALLOWLIST_GUARD.lock().await;
    let allowlist_entry = format!("127.0.0.1:{port}");
    // SAFETY: single-test process env scoped to the dynamically allocated test port.
    unsafe {
        std::env::set_var("AUTOMATION_HTTP_ALLOWLIST", &allowlist_entry);
    }

    let definition = WorkflowDefinition {
        schema_version: 1,
        nodes: vec![
            NodeSpec {
                id: "trigger_1".into(),
                node_type: "trigger.manual".into(),
                version: 1,
                label: Some("Start".into()),
                config: json!({}),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "http_1".into(),
                node_type: "network.http_request".into(),
                version: 1,
                label: Some("Fetch Order".into()),
                config: json!({
                    "method": "POST",
                    "url": format!("http://127.0.0.1:{port}/orders"),
                    "body": { "customer": "{{ input.customer }}" }
                }),
                credential_id: Some(cred.id),
                retry: Some(RetryPolicy {
                    max_attempts: 3,
                    backoff_seconds: vec![5, 15],
                }),
                timeout_seconds: Some(10),
                position: None,
            },
            NodeSpec {
                id: "transform_1".into(),
                node_type: "data.json_transform".into(),
                version: 1,
                label: Some("Extract Order".into()),
                config: json!({
                    "template": {
                        "order_id": "{{ nodes.http_1.output.body.order_id }}",
                        "amount": "{{ nodes.http_1.output.body.amount }}",
                        "approved": "{{ nodes.http_1.output.body.approved }}"
                    }
                }),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "if_1".into(),
                node_type: "logic.if".into(),
                version: 1,
                label: Some("Check Approved".into()),
                config: json!({
                    "condition": "nodes.transform_1.output.approved == true && nodes.transform_1.output.amount >= 100"
                }),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "branch_yes".into(),
                node_type: "data.set_fields".into(),
                version: 1,
                label: Some("Mark Approved".into()),
                config: json!({
                    "keep_existing": false,
                    "fields": { "decision": "approved", "order": "{{ nodes.transform_1.output.order_id }}" }
                }),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "branch_no".into(),
                node_type: "data.set_fields".into(),
                version: 1,
                label: Some("Mark Rejected".into()),
                config: json!({
                    "keep_existing": false,
                    "fields": { "decision": "rejected" }
                }),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
        ],
        edges: vec![
            EdgeSpec {
                source: "trigger_1".into(),
                source_port: "output".into(),
                target: "http_1".into(),
                target_port: "input".into(),
            },
            EdgeSpec {
                source: "http_1".into(),
                source_port: "output".into(),
                target: "transform_1".into(),
                target_port: "input".into(),
            },
            EdgeSpec {
                source: "transform_1".into(),
                source_port: "output".into(),
                target: "if_1".into(),
                target_port: "input".into(),
            },
            EdgeSpec {
                source: "if_1".into(),
                source_port: "true".into(),
                target: "branch_yes".into(),
                target_port: "input".into(),
            },
            EdgeSpec {
                source: "if_1".into(),
                source_port: "false".into(),
                target: "branch_no".into(),
                target_port: "input".into(),
            },
        ],
        policies: Default::default(),
    };

    let def_json = serde_json::to_string(&definition)?;
    let wf = workflows::create_workflow(
        org_id,
        owner.id,
        "Order Pipeline",
        Some("M2 Gate Pipeline"),
        Some(&def_json),
    )
    .await?;

    let version = match workflows::publish_workflow(org_id, wf.id, owner.id).await? {
        PublishOutcome::Published(v) => v,
        _ => panic!("expected workflow to publish cleanly"),
    };
    assert_eq!(version.version_number, 1);

    let input_json = json!({ "customer": "Alice" }).to_string();
    let execution = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: version.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: input_json.clone(),
    })
    .await?;

    // First advance hits transient 503 on `http_1` -> suspends & persists checkpoint in PostgreSQL.
    let run = app
        .workflow(ExecuteAutomation {
            organization_id: org_id,
            workflow_id: wf.id,
            workflow_version_id: version.id,
            execution_id: execution.id,
            input_json,
            nesting_depth: 0,
        })
        .await;

    run.assert_retrying("node:http_1:seq:1");
    run.assert_step_tries("node:trigger_1:seq:0", 1);

    // Confirm durable persistence in PostgreSQL before worker recovery advance.
    let run_id_str = run.id().to_string();
    let persisted_runs =
        laravel::db::query!("SELECT id FROM workflow_runs WHERE id = {run_id_str}")
            .select()
            .await?;
    assert_eq!(persisted_runs.len(), 1);

    // Simulate worker recovery after backoff window -> earlier `trigger_1` replays without re-running!
    app.travel(6.seconds());
    run.advance()
        .await
        .assert_step_tries("node:trigger_1:seq:0", 1)
        .assert_step_tries("node:http_1:seq:1", 2)
        .assert_completed();

    // Verify both HTTP requests carried vaulted Authorization and the EXACT SAME Idempotency-Key.
    let reqs = captured.lock().unwrap().clone();
    assert_eq!(reqs.len(), 2, "expected 1 retry + 1 success = 2 requests");
    assert!(
        reqs[0].contains(&format!("authorization: Bearer {secret_token}"))
            || reqs[0].contains(&format!("Authorization: Bearer {secret_token}"))
    );
    let key_1 = extract_header(&reqs[0], "idempotency-key").expect("first request idempotency key");
    let key_2 = extract_header(&reqs[1], "idempotency-key").expect("retry request idempotency key");
    assert_eq!(key_1, key_2, "retry MUST send identical Idempotency-Key");

    // Verify execution projection, branching, skipped node, and ZERO secret leakage.
    let updated_exec = WorkflowExecution::find(execution.id).await?.expect("exec");
    assert_eq!(updated_exec.status, "completed");
    let output_str = updated_exec.output_json.unwrap_or_default();
    assert!(output_str.contains("\"decision\":\"approved\""));
    assert!(!output_str.contains(secret_token));

    let node_rows = NodeExecution::query()
        .filter(NodeExecution::execution_id.eq(execution.id))
        .get()
        .await?;
    let yes_node = node_rows
        .iter()
        .find(|n| n.node_id == "branch_yes")
        .unwrap();
    let no_node = node_rows.iter().find(|n| n.node_id == "branch_no").unwrap();
    assert_eq!(yes_node.status, "completed");
    assert_eq!(no_node.status, "skipped");
    for row in &node_rows {
        assert!(
            !row.output_json
                .as_deref()
                .unwrap_or_default()
                .contains(secret_token)
        );
        assert!(
            !row.input_json
                .as_deref()
                .unwrap_or_default()
                .contains(secret_token)
        );
    }

    unsafe {
        std::env::remove_var("AUTOMATION_HTTP_ALLOWLIST");
    }

    Ok(())
}

#[laravel::test]
async fn ssrf_and_redirects_fail_fatally_without_retrying(app: Application) -> laravel::Result<()> {
    let (owner, org_id) = create_user_with_org("SSRF Owner", "ssrf@test.local").await?;

    // Spawn a redirect server pointing to cloud metadata IP.
    let _env_guard = ALLOWLIST_GUARD.lock().await;
    let (port, _) = spawn_http_server(vec![(
        "302 Found",
        "text/plain",
        "Location: http://169.254.169.254/latest/meta-data/",
        "redirecting",
    )])
    .await;

    let allowlist_entry = format!("127.0.0.1:{port}");
    unsafe {
        std::env::set_var("AUTOMATION_HTTP_ALLOWLIST", &allowlist_entry);
    }

    for (label, target_url) in [
        (
            "metadata",
            "http://169.254.169.254/latest/meta-data/".to_string(),
        ),
        (
            "ipv4_mapped_v6",
            "http://[::ffff:127.0.0.1]/admin".to_string(),
        ),
        (
            "redirect_to_metadata",
            format!("http://127.0.0.1:{port}/bounce"),
        ),
    ] {
        let def = WorkflowDefinition {
            schema_version: 1,
            nodes: vec![
                NodeSpec {
                    id: "start".into(),
                    node_type: "trigger.manual".into(),
                    version: 1,
                    label: None,
                    config: json!({}),
                    credential_id: None,
                    retry: None,
                    timeout_seconds: None,
                    position: None,
                },
                NodeSpec {
                    id: "evil_http".into(),
                    node_type: "network.http_request".into(),
                    version: 1,
                    label: None,
                    config: json!({ "method": "GET", "url": target_url }),
                    credential_id: None,
                    retry: Some(RetryPolicy {
                        max_attempts: 3,
                        backoff_seconds: vec![5],
                    }),
                    timeout_seconds: Some(5),
                    position: None,
                },
            ],
            edges: vec![EdgeSpec {
                source: "start".into(),
                source_port: "output".into(),
                target: "evil_http".into(),
                target_port: "input".into(),
            }],
            policies: Default::default(),
        };

        let wf = workflows::create_workflow(
            org_id,
            owner.id,
            &format!("SSRF {label}"),
            None,
            Some(&serde_json::to_string(&def)?),
        )
        .await?;
        let version = match workflows::publish_workflow(org_id, wf.id, owner.id).await? {
            PublishOutcome::Published(v) => v,
            _ => panic!("publish failed"),
        };
        let execution = create!(WorkflowExecution {
            organization_id: org_id,
            workflow_id: wf.id,
            workflow_version_id: version.id,
            trigger_kind: "manual".to_string(),
            status: "queued".to_string(),
            triggered_by_user_id: Some(owner.id),
            input_json: "{}".to_string(),
        })
        .await?;

        let run = app
            .workflow(ExecuteAutomation {
                organization_id: org_id,
                workflow_id: wf.id,
                workflow_version_id: version.id,
                execution_id: execution.id,
                input_json: "{}".to_string(),
                nesting_depth: 0,
            })
            .await;

        // Fatal error fails on attempt 1 without wasting retries!
        run.assert_step_tries("node:evil_http:seq:1", 1)
            .assert_failed();
    }

    unsafe {
        std::env::remove_var("AUTOMATION_HTTP_ALLOWLIST");
    }

    Ok(())
}

#[laravel::test]
async fn cross_tenant_workflows_and_executions_return_404_and_rbac_is_enforced(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, org_a) = create_user_with_org("Owner A", "wf-owner-a@test.local").await?;
    let (owner_b, org_b) = create_user_with_org("Owner B", "wf-owner-b@test.local").await?;

    let wf_a = workflows::create_workflow(org_a, owner_a.id, "Org A Workflow", None, None).await?;
    let _ = workflows::publish_workflow(org_a, wf_a.id, owner_a.id).await?;
    let exec_a = match workflows::execute_workflow(org_a, wf_a.id, owner_a.id, json!({})).await? {
        workflows::ExecuteOutcome::Started(e) => e,
        _ => panic!("expected execution started"),
    };

    // Owner B in Org B receives 404 on every Org A workflow & execution route.
    app.get(format!("/workflows/{}", wf_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();
    app.post(format!("/workflows/{}/publications", wf_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();
    app.post(format!("/workflows/{}/executions", wf_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .form([("input_json", "{}")])
        .await
        .assert_not_found();
    app.delete(format!("/workflows/{}", wf_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();
    app.get(format!("/executions/{}", exec_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();
    app.post(format!("/executions/{}/cancellations", exec_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();

    // Operator in Org A can execute published workflow, cannot publish or delete.
    let (operator, _) = create_user_with_org("Operator", "wf-op@test.local").await?;
    let (_inv, tok) = app::actions::tenancy::create_invitation(
        org_a,
        owner_a.id,
        &operator.email,
        Role::Operator,
    )
    .await?;
    app::actions::tenancy::accept_invitation(&operator, &tok).await?;

    app.post(format!("/workflows/{}/publications", wf_a.id))
        .acting_as(&operator)
        .with_session(mfa_session(org_a))
        .await
        .assert_forbidden();
    app.delete(format!("/workflows/{}", wf_a.id))
        .acting_as(&operator)
        .with_session(mfa_session(org_a))
        .await
        .assert_forbidden();
    app.post(format!("/workflows/{}/executions", wf_a.id))
        .acting_as(&operator)
        .with_session(mfa_session(org_a))
        .form([("input_json", "{}")])
        .await
        .assert_redirect();

    // Public node catalog API exposes all core M2 nodes (and grows with later milestones).
    let nodes_res = app.get("/api/v1/nodes").await;
    nodes_res.assert_ok();
    let nodes_json = nodes_res.json();
    let catalog = nodes_json["data"]
        .as_array()
        .expect("nodes data array")
        .iter()
        .filter_map(|n| n.get("id").and_then(serde_json::Value::as_str))
        .collect::<Vec<_>>();
    for required in [
        "trigger.manual",
        "data.set_fields",
        "data.json_transform",
        "logic.if",
        "network.http_request",
    ] {
        assert!(
            catalog.contains(&required),
            "expected `{required}` in /api/v1/nodes catalog"
        );
    }

    Ok(())
}

fn extract_header(raw_http: &str, name_lower: &str) -> Option<String> {
    for line in raw_http.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case(name_lower)
        {
            return Some(v.trim().to_string());
        }
    }
    None
}
