//! M9 Chaos & Recovery Test Suite — SPEC-009 (`AC-901`).
//!
//! Validates real PostgreSQL durable checkpoint recovery, concurrent cancellation,
//! external timeout handling with bounded retries, and concurrent duplicate webhook storms.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::actions::tenancy::create_organization;
use app::actions::triggers::{
    WebhookIngestOutcome, create_webhook_endpoint, ingest_webhook, sign_webhook_payload,
};
use app::actions::workflows::{
    PublishOutcome, cancel_execution, create_workflow, publish_workflow,
};
use app::models::{User, WorkflowExecution};
use app::workflows::ExecuteAutomation;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

static CHAOS_ENV_GUARD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
async fn chaos_worker_interruption_recovers_from_postgres_checkpoint_with_same_idempotency_key(
    app: Application,
) -> laravel::Result<()> {
    let _guard = CHAOS_ENV_GUARD.lock().await;
    unsafe {
        std::env::set_var("AUTOMATION_HTTP_ALLOWLIST", "127.0.0.1");
    }

    let (owner, org_id) = make_user_and_org("chaos-rec@example.com", "Chaos Recovery Org").await?;

    // Chaos upstream: first request drops/503s (simulating mid-call crash/network drop),
    // second request succeeds and returns the Idempotency-Key it observed!
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen_keys = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let keys_clone = Arc::clone(&seen_keys);
    let attempts = Arc::new(AtomicUsize::new(0));
    let attempts_clone = Arc::clone(&attempts);

    let srv = tokio::spawn(async move {
        for _ in 0..2 {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let raw = String::from_utf8_lossy(&buf[..n]);
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once(':')
                    && k.trim().eq_ignore_ascii_case("idempotency-key")
                {
                    keys_clone.lock().unwrap().push(v.trim().to_string());
                }
            }
            let idx = attempts_clone.fetch_add(1, Ordering::SeqCst);
            let resp = if idx == 0 {
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndown".to_string()
            } else {
                let body = r#"{"recovered":true}"#;
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                )
            };
            let _ = sock.write_all(resp.as_bytes()).await;
        }
    });

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "call",
                "type": "network.http_request",
                "version": 1,
                "retry": { "max_attempts": 3, "backoff_seconds": [5, 10] },
                "config": {
                    "method": "POST",
                    "url": format!("http://127.0.0.1:{}/charge", addr.port()),
                    "body": { "amount_cents": 1500 }
                }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "call", "target_port": "input" }]
    });

    let wf = create_workflow(
        org_id,
        owner.id,
        "Chaos Recovery",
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

    // Attempt 1 hits chaos 503 -> checkpointed in PostgreSQL `workflow_runs`
    let run = app
        .workflow(ExecuteAutomation {
            organization_id: org_id,
            workflow_id: wf.id,
            workflow_version_id: ver.id,
            execution_id: exec.id,
            input_json: "{}".to_string(),
            nesting_depth: 0,
        })
        .await;
    run.assert_retrying("node:call:seq:1");

    // Simulate worker restart/recovery after backoff window
    app.travel(10.seconds());
    run.advance()
        .await
        .assert_step_tries("node:start:seq:0", 1)
        .assert_step_tries("node:call:seq:1", 2)
        .assert_completed();

    srv.await.unwrap();
    let keys = seen_keys.lock().unwrap();
    assert_eq!(keys.len(), 2);
    assert_eq!(
        keys[0], keys[1],
        "Idempotency-Key MUST remain byte-identical across recovery retries"
    );

    unsafe {
        std::env::remove_var("AUTOMATION_HTTP_ALLOWLIST");
    }
    Ok(())
}

#[laravel::test]
async fn chaos_concurrent_cancellation_halts_waiting_workflow_cleanly(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("chaos-cancel@example.com", "Chaos Cancel Org").await?;
    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "sleep", "type": "flow.wait", "version": 1, "config": { "seconds": 600 } }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "sleep", "target_port": "input" }]
    });
    let wf = create_workflow(
        org_id,
        owner.id,
        "Cancel Flow",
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

    let run = app
        .workflow(ExecuteAutomation {
            organization_id: org_id,
            workflow_id: wf.id,
            workflow_version_id: ver.id,
            execution_id: exec.id,
            input_json: "{}".to_string(),
            nesting_depth: 0,
        })
        .await;
    run.assert_sleeping();

    let run_id = run.id();
    let exec_id = exec.id;
    laravel::db::query!(
        "UPDATE workflow_executions SET workflow_run_id = {run_id} WHERE id = {exec_id}"
    )
    .update()
    .await?;

    let cancelled =
        cancel_execution(org_id, exec_id, owner.id, "operator abort during wait").await?;
    assert!(cancelled);

    let saved = WorkflowExecution::find(exec_id).await?.unwrap();
    assert_eq!(saved.status, "cancelled");
    assert_eq!(
        saved.error_message.as_deref(),
        Some("operator abort during wait")
    );
    Ok(())
}

#[laravel::test]
async fn chaos_external_timeout_retries_and_fails_cleanly(app: Application) -> laravel::Result<()> {
    let _guard = CHAOS_ENV_GUARD.lock().await;
    unsafe {
        std::env::set_var("AUTOMATION_HTTP_ALLOWLIST", "127.0.0.1");
    }

    let (owner, org_id) = make_user_and_org("chaos-to@example.com", "Chaos Timeout Org").await?;

    // Hanging TCP listener that accepts connections and never replies
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let _hang = tokio::spawn(async move {
        let mut sockets = Vec::new();
        while let Ok((sock, _)) = listener.accept().await {
            sockets.push(sock);
        }
    });

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "slow",
                "type": "network.http_request",
                "version": 1,
                "timeout_seconds": 1,
                "retry": { "max_attempts": 2, "backoff_seconds": [1] },
                "config": { "method": "GET", "url": format!("http://127.0.0.1:{}/hang", addr.port()) }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "slow", "target_port": "input" }]
    });
    let wf = create_workflow(
        org_id,
        owner.id,
        "Timeout Flow",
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

    let run = app
        .workflow(ExecuteAutomation {
            organization_id: org_id,
            workflow_id: wf.id,
            workflow_version_id: ver.id,
            execution_id: exec.id,
            input_json: "{}".to_string(),
            nesting_depth: 0,
        })
        .await;
    run.assert_retrying("node:slow:seq:1");

    app.travel(5.seconds());
    run.advance()
        .await
        .assert_step_tries("node:slow:seq:1", 2)
        .assert_failed();

    unsafe {
        std::env::remove_var("AUTOMATION_HTTP_ALLOWLIST");
    }
    Ok(())
}

#[laravel::test]
async fn chaos_concurrent_duplicate_webhook_storm_creates_exactly_one_execution(
    _app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("chaos-wh@example.com", "Chaos Webhook Org").await?;
    let def = json!({
        "schema_version": 1,
        "nodes": [{ "id": "wh", "type": "trigger.webhook", "version": 1, "config": {} }],
        "edges": []
    });
    let wf = create_workflow(org_id, owner.id, "Storm Flow", None, Some(&def.to_string())).await?;
    publish_workflow(org_id, wf.id, owner.id).await?;

    let (endpoint, secret) =
        create_webhook_endpoint(org_id, wf.id, owner.id, "production", true, "async")
            .await?
            .expect("endpoint created");

    let body = br#"{"event":"payment.succeeded","id":"pay_chaos_1"}"#;
    let now_secs = laravel::now().timestamp().as_second();
    let ts_str = now_secs.to_string();
    let sig = sign_webhook_payload(&secret, now_secs, body);

    // Fire 8 concurrent duplicate webhook deliveries simultaneously
    let mut futs = Vec::new();
    for _ in 0..8 {
        let token = endpoint.path_token.clone();
        let ts = ts_str.clone();
        let s = sig.clone();
        futs.push(async move {
            ingest_webhook(&token, Some(&ts), Some(&s), Some("storm-idem-key-1"), body).await
        });
    }

    let mut accepted = 0usize;
    let mut duplicates = 0usize;
    for res in futures_util_join_all(futs).await {
        match res? {
            WebhookIngestOutcome::Accepted(_) => accepted += 1,
            WebhookIngestOutcome::Duplicate { .. } => duplicates += 1,
            _ => panic!("unexpected webhook outcome"),
        }
    }

    assert_eq!(
        accepted, 1,
        "exactly 1 execution must be accepted under storm"
    );
    assert_eq!(
        duplicates, 7,
        "remaining 7 concurrent deliveries must deduplicate"
    );

    let count = WorkflowExecution::query()
        .filter(WorkflowExecution::workflow_id.eq(wf.id))
        .get()
        .await?
        .len();
    assert_eq!(count, 1);

    Ok(())
}

async fn futures_util_join_all<F, T>(futs: Vec<F>) -> Vec<T>
where
    F: std::future::Future<Output = T>,
{
    let mut results = Vec::with_capacity(futs.len());
    let mut pending: Vec<Option<std::pin::Pin<Box<F>>>> =
        futs.into_iter().map(|f| Some(Box::pin(f))).collect();
    results.resize_with(pending.len(), || None);

    std::future::poll_fn(|cx| {
        let mut all_done = true;
        for (i, slot) in pending.iter_mut().enumerate() {
            if let Some(fut) = slot.as_mut() {
                match fut.as_mut().poll(cx) {
                    std::task::Poll::Ready(val) => {
                        results[i] = Some(val);
                        *slot = None;
                    }
                    std::task::Poll::Pending => {
                        all_done = false;
                    }
                }
            }
        }
        if all_done {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    })
    .await;

    results.into_iter().map(|r| r.unwrap()).collect()
}
