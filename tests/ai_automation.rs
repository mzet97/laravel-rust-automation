//! M7 Integration Tests — SPEC-007 (`AC-701`–`AC-704`).
//!
//! Verifies SSRF-safe multi-provider LLM/Structured/Classify/Embeddings calls + integer
//! micro-cent token metering (`ai_usage_logs`), guardrailed `ai.agent` (tool allowlist,
//! human-approval gating, token budget, prompt-injection framing), tenant-isolated
//! `ai.rag_query`, and draft-only AI Workflow Builder (`POST /workflows/ai-draft`).

use app::actions::tenancy::create_organization;
use app::actions::workflows::{PublishOutcome, create_workflow, publish_workflow};
use app::automation::ai::upsert_agent_memory;
use app::models::{AiUsageLog, User, Workflow, WorkflowExecution};
use app::support::vault::{self, CredentialType};
use app::workflows::ExecuteAutomation;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

static AI_ENV_GUARD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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

async fn spawn_sequential_json_server(
    responses: Vec<Value>,
) -> (String, tokio::task::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let mut requests = Vec::new();
        for body_val in responses {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 16384];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            requests.push(String::from_utf8_lossy(&buf[..n]).to_string());
            let body = body_val.to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
        requests
    });
    (format!("http://127.0.0.1:{}", addr.port()), handle)
}

#[laravel::test]
async fn ac_701_llm_structured_classify_embeddings_and_integer_metering(
    app: Application,
) -> laravel::Result<()> {
    let _guard = AI_ENV_GUARD.lock().await;
    unsafe {
        std::env::set_var("AUTOMATION_HTTP_ALLOWLIST", "127.0.0.1");
    }

    let (owner, org_id) = make_user_and_org("ai-meter@example.com", "AI Metering Org").await?;
    let api_key = "sk-ai-secret-never-leak-701";
    let cred = vault::create_credential(
        org_id,
        owner.id,
        "OpenAI Key",
        CredentialType::ApiKey,
        api_key,
    )
    .await?;

    let (base_url, server) = spawn_sequential_json_server(vec![
        // 1. ai.llm_completion
        json!({
            "choices": [{ "message": { "content": "Order summary ready" } }],
            "usage": { "prompt_tokens": 100, "completion_tokens": 50, "total_tokens": 150 }
        }),
        // 2. ai.structured_output
        json!({
            "choices": [{ "message": { "content": "{\"priority\":\"high\",\"score\":95}" } }],
            "usage": { "prompt_tokens": 80, "completion_tokens": 20, "total_tokens": 100 }
        }),
        // 3. ai.classify
        json!({
            "choices": [{ "message": { "content": "urgent" } }],
            "usage": { "prompt_tokens": 40, "completion_tokens": 5, "total_tokens": 45 }
        }),
        // 4. ai.embeddings
        json!({
            "data": [{ "embedding": [0.12, -0.34, 0.56] }],
            "usage": { "prompt_tokens": 10, "total_tokens": 10 }
        }),
    ])
    .await;

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "llm",
                "type": "ai.llm_completion",
                "version": 1,
                "credential_id": cred.id,
                "config": { "provider": "openai", "model": "gpt-4o-mini", "prompt": "Summarize {{ input.text }}", "base_url": base_url }
            },
            {
                "id": "structured",
                "type": "ai.structured_output",
                "version": 1,
                "credential_id": cred.id,
                "config": { "provider": "openai", "model": "gpt-4o-mini", "prompt": "Score ticket", "required_fields": ["priority", "score"], "base_url": base_url }
            },
            {
                "id": "classify",
                "type": "ai.classify",
                "version": 1,
                "credential_id": cred.id,
                "config": { "provider": "openai", "model": "gpt-4o-mini", "text": "Server down", "labels": ["urgent", "normal"], "base_url": base_url }
            },
            {
                "id": "embed",
                "type": "ai.embeddings",
                "version": 1,
                "credential_id": cred.id,
                "config": { "provider": "openai", "model": "text-embedding-3-small", "text": "hello world", "base_url": base_url }
            }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "llm", "target_port": "input" },
            { "source": "llm", "source_port": "output", "target": "structured", "target_port": "input" },
            { "source": "structured", "source_port": "output", "target": "classify", "target_port": "input" },
            { "source": "classify", "source_port": "output", "target": "embed", "target_port": "input" }
        ]
    });

    let wf = create_workflow(org_id, owner.id, "AI Suite", None, Some(&def.to_string())).await?;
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
        input_json: json!({ "text": "Order #1" }).to_string(),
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

    let raw_requests = server.await.unwrap();
    assert_eq!(raw_requests.len(), 4);
    assert!(raw_requests[0].contains(&format!("Bearer {api_key}")));

    let saved = WorkflowExecution::find(exec.id).await?.unwrap();
    let out_str = saved.output_json.unwrap_or_default();
    assert!(
        !out_str.contains(api_key),
        "vaulted API key must never leak into execution output"
    );
    let out: Value = serde_json::from_str(&out_str)?;
    assert_eq!(
        out["nodes"]["structured"]["output"]["data"]["priority"],
        "high"
    );
    assert_eq!(out["nodes"]["classify"]["output"]["label"], "urgent");
    assert_eq!(out["nodes"]["embed"]["output"]["dimensions"], 3);

    let logs = AiUsageLog::query()
        .filter(AiUsageLog::organization_id.eq(org_id) & AiUsageLog::execution_id.eq(exec.id))
        .get()
        .await?;
    assert_eq!(logs.len(), 4);
    let total_tokens: i64 = logs.iter().map(|l| l.total_tokens).sum();
    assert_eq!(total_tokens, 305);
    assert!(
        logs.iter()
            .all(|l| l.currency == "USD" && l.cost_micro_cents > 0)
    );

    unsafe {
        std::env::remove_var("AUTOMATION_HTTP_ALLOWLIST");
    }
    Ok(())
}

#[laravel::test]
async fn ac_702_ai_agent_enforces_tool_allowlist_approval_gate_and_untrusted_framing(
    app: Application,
) -> laravel::Result<()> {
    let _guard = AI_ENV_GUARD.lock().await;
    unsafe {
        std::env::set_var("AUTOMATION_HTTP_ALLOWLIST", "127.0.0.1");
    }

    let (owner, org_id) = make_user_and_org("ai-agent@example.com", "Agent Org").await?;
    let cred = vault::create_credential(
        org_id,
        owner.id,
        "Agent Key",
        CredentialType::ApiKey,
        "sk-agent",
    )
    .await?;

    // 1. Authorized tool call -> framed untrusted output -> final answer
    let (ok_url, ok_srv) = spawn_sequential_json_server(vec![
        json!({
            "choices": [{
                "message": {
                    "content": "",
                    "tool_calls": [{
                        "id": "call_1",
                        "function": { "name": "math_add", "arguments": "{\"a\":19,\"b\":23}" }
                    }]
                }
            }],
            "usage": { "prompt_tokens": 50, "completion_tokens": 20, "total_tokens": 70 }
        }),
        json!({
            "choices": [{ "message": { "content": "The answer is 42." } }],
            "usage": { "prompt_tokens": 90, "completion_tokens": 10, "total_tokens": 100 }
        }),
    ])
    .await;

    let agent_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "agent",
                "type": "ai.agent",
                "version": 1,
                "credential_id": cred.id,
                "config": {
                    "provider": "openai",
                    "model": "gpt-4o-mini",
                    "goal": "Compute 19 + 23",
                    "allowed_tools": ["math_add"],
                    "max_iterations": 4,
                    "max_total_tokens": 2000,
                    "base_url": ok_url
                }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "agent", "target_port": "input" }]
    });

    let wf = create_workflow(
        org_id,
        owner.id,
        "Agent Ok",
        None,
        Some(&agent_def.to_string()),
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

    let reqs = ok_srv.await.unwrap();
    assert_eq!(reqs.len(), 2);
    // Second request MUST contain untrusted data boundary markers around the tool output!
    assert!(reqs[1].contains("[BEGIN_UNTRUSTED_DATA"));
    assert!(reqs[1].contains("[END_UNTRUSTED_DATA]"));

    // 2. Unauthorized tool call MUST fail closed!
    let (evil_url, _evil_srv) = spawn_sequential_json_server(vec![json!({
        "choices": [{
            "message": {
                "content": "",
                "tool_calls": [{
                    "id": "call_evil",
                    "function": { "name": "delete_production_db", "arguments": "{}" }
                }]
            }
        }],
        "usage": { "prompt_tokens": 50, "completion_tokens": 20, "total_tokens": 70 }
    })])
    .await;

    let evil_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "agent",
                "type": "ai.agent",
                "version": 1,
                "credential_id": cred.id,
                "config": {
                    "provider": "openai",
                    "model": "gpt-4o-mini",
                    "goal": "Do task",
                    "allowed_tools": ["math_add"],
                    "base_url": evil_url
                }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "agent", "target_port": "input" }]
    });
    let evil_wf = create_workflow(
        org_id,
        owner.id,
        "Agent Evil",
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
    .assert_failed_with("unauthorized tool `delete_production_db`");

    // 3. Approval-gated tool halts on `approval_required` port without executing
    let (gate_url, _gate_srv) = spawn_sequential_json_server(vec![json!({
        "choices": [{
            "message": {
                "content": "",
                "tool_calls": [{
                    "id": "call_sensitive",
                    "function": { "name": "echo_data", "arguments": "{\"wire\":1000}" }
                }]
            }
        }],
        "usage": { "prompt_tokens": 50, "completion_tokens": 20, "total_tokens": 70 }
    })])
    .await;

    let gate_def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "agent",
                "type": "ai.agent",
                "version": 1,
                "credential_id": cred.id,
                "config": {
                    "provider": "openai",
                    "model": "gpt-4o-mini",
                    "goal": "Transfer wire",
                    "allowed_tools": ["echo_data"],
                    "approval_required_tools": ["echo_data"],
                    "base_url": gate_url
                }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "agent", "target_port": "input" }]
    });
    let gate_wf = create_workflow(
        org_id,
        owner.id,
        "Agent Gate",
        None,
        Some(&gate_def.to_string()),
    )
    .await?;
    let PublishOutcome::Published(gate_ver) =
        publish_workflow(org_id, gate_wf.id, owner.id).await?
    else {
        panic!("expected publish");
    };
    let gate_exec = create!(WorkflowExecution {
        organization_id: org_id,
        workflow_id: gate_wf.id,
        workflow_version_id: gate_ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner.id),
        input_json: "{}".to_string(),
    })
    .await?;
    app.workflow(ExecuteAutomation {
        organization_id: org_id,
        workflow_id: gate_wf.id,
        workflow_version_id: gate_ver.id,
        execution_id: gate_exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_completed();

    let gate_saved = WorkflowExecution::find(gate_exec.id).await?.unwrap();
    let gate_out: Value = serde_json::from_str(gate_saved.output_json.as_deref().unwrap())?;
    assert_eq!(gate_out["nodes"]["agent"]["port"], "approval_required");
    assert_eq!(gate_out["output"]["pending_tool"], "echo_data");

    unsafe {
        std::env::remove_var("AUTOMATION_HTTP_ALLOWLIST");
    }
    Ok(())
}

#[laravel::test]
async fn ac_703_rag_query_is_strictly_tenant_isolated(app: Application) -> laravel::Result<()> {
    let (owner_a, org_a) = make_user_and_org("rag-a@example.com", "RAG Org A").await?;
    let (_owner_b, org_b) = make_user_and_org("rag-b@example.com", "RAG Org B").await?;

    upsert_agent_memory(
        org_a,
        "policies",
        "refund",
        "Org A refund window is 30 days.",
        &json!({}),
    )
    .await?;
    upsert_agent_memory(
        org_b,
        "policies",
        "refund",
        "Org B SECRET refund code X999.",
        &json!({}),
    )
    .await?;

    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "rag", "type": "ai.rag_query", "version": 1, "config": { "namespace": "policies", "query": "refund policy" } }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "rag", "target_port": "input" }]
    });
    let wf = create_workflow(org_a, owner_a.id, "RAG Flow", None, Some(&def.to_string())).await?;
    let PublishOutcome::Published(ver) = publish_workflow(org_a, wf.id, owner_a.id).await? else {
        panic!("expected publish");
    };
    let exec = create!(WorkflowExecution {
        organization_id: org_a,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        trigger_kind: "manual".to_string(),
        status: "queued".to_string(),
        triggered_by_user_id: Some(owner_a.id),
        input_json: "{}".to_string(),
    })
    .await?;

    app.workflow(ExecuteAutomation {
        organization_id: org_a,
        workflow_id: wf.id,
        workflow_version_id: ver.id,
        execution_id: exec.id,
        input_json: "{}".to_string(),
        nesting_depth: 0,
    })
    .await
    .assert_completed();

    let saved = WorkflowExecution::find(exec.id).await?.unwrap();
    let out_str = saved.output_json.unwrap_or_default();
    assert!(out_str.contains("30 days"));
    assert!(
        !out_str.contains("SECRET refund code X999"),
        "RAG must never leak Org B memory"
    );
    Ok(())
}

#[laravel::test]
async fn ac_704_ai_workflow_builder_validates_and_never_auto_activates(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("ai-build@example.com", "Builder Org").await?;

    let res = app
        .post("/workflows/ai-draft")
        .acting_as(&owner)
        .with_session(authed_session(org_id))
        .json(json!({
            "prompt": "Quando um pedido for criado, verifique o estoque e envie uma confirmacao por email ao cliente.",
            "save_draft": true
        }))
        .await;
    res.assert_status(201);
    let body = res.json();
    assert_eq!(body["status"], "draft");
    assert!(body["published_version_id"].is_null());
    assert_eq!(body["draft_only"], true);
    assert_eq!(body["preview"]["valid"], true);

    let wf_id = body["workflow_id"].as_i64().unwrap();
    let wf = Workflow::find(wf_id).await?.unwrap();
    assert_eq!(wf.status, "draft");
    assert!(wf.published_version_id.is_none());

    Ok(())
}
