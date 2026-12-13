//! M5 Integration Tests — SPEC-005 (`AC-501`–`AC-506`).
//!
//! Verifies custom Rust SDK extensions without core modifications, `comm.email`
//! via `laravel::mail::fake()`, read-only parameterized `db.postgres_query` (blocking
//! mutations & platform internal DB), allowlisted `db.redis_command` against real Redis,
//! SSRF-safe `integration.github` / `integration.slack` / `integration.google_sheets` +
//! OAuth2 token refresh, and `automation:*` console CLI commands.

use app::actions::tenancy::create_organization;
use app::actions::workflows::{PublishOutcome, create_workflow, publish_workflow};
use app::automation::integrations::validate_readonly_postgres_sql;
use app::automation::sdk::prelude::*;
use app::models::{User, WorkflowExecution};
use app::support::vault::{self, CredentialType, OAuth2TokenBundle};
use app::workflows::ExecuteAutomation;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

static ENV_GUARD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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

async fn spawn_mock_json_server(
    response_body: String,
) -> (String, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let n = socket.read(&mut buf).await.unwrap_or(0);
        let raw_req = String::from_utf8_lossy(&buf[..n]).to_string();
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        let _ = socket.write_all(resp.as_bytes()).await;
        raw_req
    });
    (format!("http://127.0.0.1:{}", addr.port()), handle)
}

// ---------------------------------------------------------------------------
// AC-501: Custom Rust SDK extension without modifying core
// ---------------------------------------------------------------------------

struct MultiplySdkNode;

impl AutomationNode for MultiplySdkNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "sdk_test.multiply".into(),
            name: "SDK Multiply".into(),
            category: "custom".into(),
            description: "Multiplies input.amount by factor.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["factor"],
                "properties": { "factor": { "type": "integer" } }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let factor = resolved.get("factor").and_then(Value::as_i64).unwrap_or(1);
            let amount = input.get("amount").and_then(Value::as_i64).unwrap_or(0);
            Ok(NodeOutput::primary(json!({ "product": amount * factor })))
        })
    }
}

struct TestSdkExtension;

impl AutomationExtension for TestSdkExtension {
    fn name(&self) -> &'static str {
        "test-sdk-multiply-ext"
    }

    fn register_nodes(&self, registry: &mut NodeRegistry) {
        registry.register(MultiplySdkNode);
    }
}

#[laravel::test]
async fn ac_501_custom_sdk_extension_registers_and_executes_without_core_edits(
    app: Application,
) -> laravel::Result<()> {
    register_extension(TestSdkExtension);

    let (owner, org_id) = make_user_and_org("sdk@example.com", "SDK Org").await?;
    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "mul", "type": "sdk_test.multiply", "version": 1, "config": { "factor": 7 } }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "mul", "target_port": "input" }
        ]
    });

    let wf = create_workflow(org_id, owner.id, "SDK Flow", None, Some(&def.to_string())).await?;
    let PublishOutcome::Published(ver) = publish_workflow(org_id, wf.id, owner.id).await? else {
        panic!("custom SDK node must validate & publish cleanly");
    };

    let exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: json!({ "amount": 6 }).to_string(),
    })
    .await?;

    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        execution_id: exec.id,
        input_json: exec.input_json.clone(),
        nesting_depth: 0,
    })
    .await
    .assert_completed();

    let saved = WorkflowExecution::find(exec.id).await?.unwrap();
    let out: Value = serde_json::from_str(saved.output_json.as_deref().unwrap())?;
    assert_eq!(out["output"]["product"], 42);

    Ok(())
}

// ---------------------------------------------------------------------------
// AC-502: comm.email via native laravel::mail
// ---------------------------------------------------------------------------

#[laravel::test]
async fn ac_502_email_connector_sends_through_laravel_mail_fake(
    app: Application,
) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (owner, org_id) = make_user_and_org("mail-node@example.com", "Mail Org").await?;

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "notify",
                "type": "comm.email",
                "version": 1,
                "config": {
                    "to": "{{ input.email }}",
                    "subject": "Order {{ input.order_id }} confirmed",
                    "body": "Hello from Laravel Rust Automation"
                }
            }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "notify", "target_port": "input" }
        ]
    });

    let wf = create_workflow(org_id, owner.id, "Email Flow", None, Some(&def.to_string())).await?;
    let PublishOutcome::Published(ver) = publish_workflow(org_id, wf.id, owner.id).await? else {
        panic!("expected publish");
    };

    let exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: json!({ "email": "buyer@example.com", "order_id": 777 }).to_string(),
    })
    .await?;

    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        execution_id: exec.id,
        input_json: exec.input_json.clone(),
        nesting_depth: 0,
    })
    .await
    .assert_completed();

    mail.assert_sent::<laravel::mail::Message>();
    Ok(())
}

// ---------------------------------------------------------------------------
// AC-503: db.postgres_query (read-only parameterized + blocks internal DB)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn ac_503_postgres_connector_runs_readonly_select_and_blocks_mutations_and_internal_db(
    app: Application,
) -> laravel::Result<()> {
    // Unit-level SQL safety checks
    assert!(validate_readonly_postgres_sql("SELECT $1::text AS greeting").is_ok());
    assert!(validate_readonly_postgres_sql("DROP TABLE users").is_err());
    assert!(validate_readonly_postgres_sql("SELECT 1; DELETE FROM users").is_err());
    assert!(validate_readonly_postgres_sql("UPDATE users SET name = 'x'").is_err());

    let (owner, org_id) = make_user_and_org("pg-node@example.com", "PG Org").await?;

    // 1. Platform internal DB URL must be blocked!
    let internal_url = "postgres://automation:automation@127.0.0.1:5439/laravel_rust_automation";
    let internal_cred = vault::create_credential(
        org_id,
        owner.id,
        "Forbidden Internal DB",
        CredentialType::Database,
        internal_url,
    )
    .await?;

    let blocked_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "pg",
                "type": "db.postgres_query",
                "version": 1,
                "credential_id": internal_cred.id,
                "config": { "sql": "SELECT 1 AS n" }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "pg", "target_port": "input" }]
    });
    let blocked_wf = create_workflow(
        org_id,
        owner.id,
        "Blocked Internal PG",
        None,
        Some(&blocked_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(blocked_ver) =
        publish_workflow(org_id, blocked_wf.id, owner.id).await?
    else {
        panic!("expected publish");
    };
    let blocked_exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: blocked_wf.id,
        workflow_version_id: blocked_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: "{}".to_string(),
    })
    .await?;

    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: blocked_wf.id,
        workflow_version_id: blocked_ver.id,
        execution_id: blocked_exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_failed_with("internal PostgreSQL database is forbidden");

    // 2. External DB URL (separate `postgres` database, not `laravel_rust_automation`) executes parameterized SELECT
    let ext_dsn = "host=127.0.0.1 port=5439 user=automation password=automation dbname=postgres";
    let ext_cred = vault::create_credential(
        org_id,
        owner.id,
        "External Analytics PG",
        CredentialType::Database,
        ext_dsn,
    )
    .await?;

    let ok_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "pg",
                "type": "db.postgres_query",
                "version": 1,
                "credential_id": ext_cred.id,
                "config": {
                    "sql": "SELECT $1::text AS customer, 42::bigint AS score",
                    "params": ["{{ input.name }}"]
                }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "pg", "target_port": "input" }]
    });
    let ok_wf = create_workflow(
        org_id,
        owner.id,
        "Valid PG",
        None,
        Some(&ok_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(ok_ver) = publish_workflow(org_id, ok_wf.id, owner.id).await?
    else {
        panic!("expected publish");
    };
    let ok_exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: ok_wf.id,
        workflow_version_id: ok_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: json!({ "name": "Ada" }).to_string(),
    })
    .await?;

    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: ok_wf.id,
        workflow_version_id: ok_ver.id,
        execution_id: ok_exec.id,
        input_json: ok_exec.input_json.clone(),
        nesting_depth: 0,
    })
    .await
    .assert_completed();

    let saved = WorkflowExecution::find(ok_exec.id).await?.unwrap();
    let out: Value = serde_json::from_str(saved.output_json.as_deref().unwrap())?;
    assert_eq!(out["output"]["row_count"], 1);
    assert_eq!(out["output"]["rows"][0]["customer"], "Ada");
    assert_eq!(out["output"]["rows"][0]["score"], 42);

    Ok(())
}

// ---------------------------------------------------------------------------
// AC-504: db.redis_command (real Redis + command allowlist enforcement)
// ---------------------------------------------------------------------------

#[laravel::test]
async fn ac_504_redis_connector_executes_allowlisted_commands_and_rejects_dangerous_ones(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("redis-node@example.com", "Redis Org").await?;
    let redis_cred = vault::create_credential(
        org_id,
        owner.id,
        "Local Redis",
        CredentialType::Database,
        "redis://127.0.0.1:6380/0",
    )
    .await?;

    let key = format!("automation:test:{}", laravel::str::uuid7());
    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "r_set",
                "type": "db.redis_command",
                "version": 1,
                "credential_id": redis_cred.id,
                "config": { "command": "SET", "key": key, "value": "rust-ok", "ttl_seconds": 60 }
            },
            {
                "id": "r_get",
                "type": "db.redis_command",
                "version": 1,
                "credential_id": redis_cred.id,
                "config": { "command": "GET", "key": key }
            },
            {
                "id": "r_del",
                "type": "db.redis_command",
                "version": 1,
                "credential_id": redis_cred.id,
                "config": { "command": "DEL", "key": key }
            }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "r_set", "target_port": "input" },
            { "source": "r_set", "source_port": "output", "target": "r_get", "target_port": "input" },
            { "source": "r_get", "source_port": "output", "target": "r_del", "target_port": "input" }
        ]
    });

    let wf = create_workflow(org_id, owner.id, "Redis Flow", None, Some(&def.to_string())).await?;
    let PublishOutcome::Published(ver) = publish_workflow(org_id, wf.id, owner.id).await? else {
        panic!("expected publish");
    };
    let exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: "{}".to_string(),
    })
    .await?;

    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        execution_id: exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_completed();

    let saved = WorkflowExecution::find(exec.id).await?.unwrap();
    let out: Value = serde_json::from_str(saved.output_json.as_deref().unwrap())?;
    assert_eq!(out["nodes"]["r_get"]["output"]["result"], "rust-ok");
    assert_eq!(out["nodes"]["r_del"]["output"]["result"], 1);

    // Dangerous command FLUSHALL must fail fatally
    let evil_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "bad",
                "type": "db.redis_command",
                "version": 1,
                "credential_id": redis_cred.id,
                "config": { "command": "FLUSHALL", "key": "x" }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "bad", "target_port": "input" }]
    });
    let evil_wf = create_workflow(
        org_id,
        owner.id,
        "Bad Redis",
        None,
        Some(&evil_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(evil_ver) =
        publish_workflow(org_id, evil_wf.id, owner.id).await?
    else {
        panic!("expected publish");
    };
    let evil_exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: evil_wf.id,
        workflow_version_id: evil_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: "{}".to_string(),
    })
    .await?;
    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: evil_wf.id,
        workflow_version_id: evil_ver.id,
        execution_id: evil_exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_failed_with("not on the security allowlist");

    Ok(())
}

// ---------------------------------------------------------------------------
// AC-505: GitHub, Slack, Google Sheets, and OAuth2 token refresh
// ---------------------------------------------------------------------------

#[laravel::test]
async fn ac_505_github_slack_sheets_and_oauth2_refresh_work_with_ssrf_and_vault(
    app: Application,
) -> laravel::Result<()> {
    let _guard = ENV_GUARD.lock().await;
    unsafe {
        std::env::set_var("AUTOMATION_HTTP_ALLOWLIST", "127.0.0.1");
    }

    let (owner, org_id) = make_user_and_org("saas-conn@example.com", "Connector Org").await?;

    let gh_secret = "ghp_super_secret_token_999";
    let gh_cred = vault::create_credential(
        org_id,
        owner.id,
        "GitHub PAT",
        CredentialType::BearerToken,
        gh_secret,
    )
    .await?;
    let sl_secret = "xoxb-slack-secret-888";
    let sl_cred = vault::create_credential(
        org_id,
        owner.id,
        "Slack Bot",
        CredentialType::BearerToken,
        sl_secret,
    )
    .await?;

    let (oauth_url, oauth_handle) = spawn_mock_json_server(
        json!({ "access_token": "ya29.refreshed_access_token", "expires_in": 3600 }).to_string(),
    )
    .await;
    let initial_bundle = OAuth2TokenBundle {
        access_token: "ya29.expired_token".into(),
        refresh_token: Some("1//refresh_abc".into()),
        token_url: Some(format!("{oauth_url}/token")),
        client_id: Some("cid-1".into()),
        client_secret: Some("csec-1".into()),
        expires_at: Some(100),
        scopes: vec!["spreadsheets".into()],
    };
    assert!(initial_bundle.is_expired(laravel::now().timestamp().as_second(), 60));
    assert!(!format!("{initial_bundle:?}").contains("ya29.expired_token"));

    let gs_cred = vault::create_credential(
        org_id,
        owner.id,
        "Google OAuth2",
        CredentialType::Oauth2,
        &serde_json::to_string(&initial_bundle)?,
    )
    .await?;

    let refreshed = vault::refresh_oauth2_token(org_id, gs_cred.id, owner.id).await?;
    assert_eq!(refreshed.access_token, "ya29.refreshed_access_token");
    let oauth_req = oauth_handle.await.unwrap();
    assert!(oauth_req.contains("refresh_token"));

    let (gh_url, gh_handle) =
        spawn_mock_json_server(json!({ "number": 101, "title": "Bug" }).to_string()).await;
    let (sl_url, sl_handle) =
        spawn_mock_json_server(json!({ "ok": true, "ts": "1700000000.1" }).to_string()).await;
    let (gs_url, gs_handle) =
        spawn_mock_json_server(json!({ "updates": { "updatedRows": 1 } }).to_string()).await;

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "gh",
                "type": "integration.github",
                "version": 1,
                "credential_id": gh_cred.id,
                "config": {
                    "operation": "create_issue",
                    "owner": "mzet97",
                    "repo": "laravel-rust-automation",
                    "title": "Automated issue",
                    "body": "Opened from test",
                    "base_url": gh_url
                }
            },
            {
                "id": "sl",
                "type": "integration.slack",
                "version": 1,
                "credential_id": sl_cred.id,
                "config": {
                    "operation": "post_message",
                    "channel": "#ops",
                    "text": "Issue #{{ nodes.gh.output.data.number }} created",
                    "base_url": sl_url
                }
            },
            {
                "id": "gs",
                "type": "integration.google_sheets",
                "version": 1,
                "credential_id": gs_cred.id,
                "config": {
                    "operation": "append_row",
                    "spreadsheet_id": "sheet-123",
                    "range": "Sheet1!A1",
                    "values": ["issue", "{{ nodes.gh.output.data.number }}"],
                    "base_url": gs_url
                }
            }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "gh", "target_port": "input" },
            { "source": "gh", "source_port": "output", "target": "sl", "target_port": "input" },
            { "source": "sl", "source_port": "output", "target": "gs", "target_port": "input" }
        ]
    });

    let wf = create_workflow(
        org_id,
        owner.id,
        "Connectors Flow",
        None,
        Some(&def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(ver) = publish_workflow(org_id, wf.id, owner.id).await? else {
        panic!("expected publish");
    };
    let exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: "{}".to_string(),
    })
    .await?;

    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        execution_id: exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_completed();

    let gh_raw = gh_handle.await.unwrap();
    let sl_raw = sl_handle.await.unwrap();
    let gs_raw = gs_handle.await.unwrap();

    assert!(gh_raw.contains(&format!("Bearer {gh_secret}")));
    assert!(sl_raw.contains(&format!("Bearer {sl_secret}")));
    assert!(gs_raw.contains("Bearer ya29.refreshed_access_token"));

    // Verify no secret leaked into persisted execution output JSON
    let saved = WorkflowExecution::find(exec.id).await?.unwrap();
    let persisted = saved.output_json.unwrap_or_default();
    assert!(!persisted.contains(gh_secret));
    assert!(!persisted.contains(sl_secret));
    assert!(!persisted.contains("ya29.refreshed_access_token"));

    unsafe {
        std::env::remove_var("AUTOMATION_HTTP_ALLOWLIST");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// AC-506: automation:* CLI commands
// ---------------------------------------------------------------------------

#[laravel::test]
async fn ac_506_cli_commands_doctor_version_validate_and_make_node_succeed(
    app: Application,
) -> laravel::Result<()> {
    app.command("automation:version")
        .await
        .assert_successful()
        .assert_error_output_contains("Laravel Rust Automation");

    app.command("automation:doctor")
        .await
        .assert_successful()
        .assert_error_output_contains("PostgreSQL connectivity: OK");

    app.command("automation:make-node EnrichCustomerNode")
        .await
        .assert_successful()
        .assert_output_contains("pub struct EnrichCustomerNode");

    app.command("automation:make-trigger OrderPaidTrigger")
        .await
        .assert_successful()
        .assert_output_contains("trigger.order_paid_trigger");

    Ok(())
}
