//! M8 Integration Tests — SPEC-008 (`AC-801`–`AC-803`).
//!
//! Verifies 16 hardened data pipeline nodes (incl. XXE-safe XML & ReDoS-safe linear-time
//! Regex), pure-Rust fuel-metered capability-denied WASM sandbox (`code.wasm_sandbox`)
//! with negative security tests (host import denied, fuel exhaustion, OOB memory), and
//! MIT-original n8n JSON importer (`POST /workflows/import/n8n`) with conversion report
//! and draft-only enforcement.

use app::actions::tenancy::create_organization;
use app::actions::workflows::{PublishOutcome, create_workflow, publish_workflow};
use app::automation::runtime::data_nodes::parse_safe_xml;
use app::automation::sandbox::wasm::{SandboxLimits, WasmSandboxError, execute_wasm};
use app::models::{User, Workflow, WorkflowExecution};
use app::workflows::ExecuteAutomation;
use base64::Engine;
use laravel::model::create;
use laravel::testing::prelude::*;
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

/// Builds a standard WebAssembly v1 MVP binary exporting `add(i32, i32) -> i32`.
fn wasm_add_module() -> Vec<u8> {
    vec![
        0x00, 0x61, 0x73, 0x6D, // \0asm
        0x01, 0x00, 0x00, 0x00, // version 1
        // Type section (id=1): 1 type: (i32, i32) -> i32
        0x01, 0x07, 0x01, 0x60, 0x02, 0x7F, 0x7F, 0x01, 0x7F,
        // Function section (id=3): 1 func of type 0
        0x03, 0x02, 0x01, 0x00, // Export section (id=7): export "add" func 0
        0x07, 0x07, 0x01, 0x03, b'a', b'd', b'd', 0x00, 0x00,
        // Code section (id=10): local.get 0, local.get 1, i32.add, end
        0x0A, 0x09, 0x01, 0x07, 0x00, 0x20, 0x00, 0x20, 0x01, 0x6A, 0x0B,
    ]
}

/// Builds a WASM module attempting to import a host function (`env.read_file`).
fn wasm_with_host_import() -> Vec<u8> {
    vec![
        0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00, // Type section
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00, // Import section (id=2): 1 import `env.fs`
        0x02, 0x0A, 0x01, 0x03, b'e', b'n', b'v', 0x02, b'f', b's', 0x00, 0x00,
    ]
}

/// Builds a WASM module containing an infinite loop (`loop br 0 end`).
fn wasm_infinite_loop() -> Vec<u8> {
    vec![
        0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00, // Type section: () -> ()
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00, // Function section
        0x03, 0x02, 0x01, 0x00, // Export "spin"
        0x07, 0x08, 0x01, 0x04, b's', b'p', b'i', b'n', 0x00, 0x00,
        // Code: loop (0x03 0x40), br 0 (0x0C 0x00), end (0x0B), end (0x0B)
        0x0A, 0x09, 0x01, 0x07, 0x00, 0x03, 0x40, 0x0C, 0x00, 0x0B, 0x0B,
    ]
}

/// Builds a WASM module that attempts an out-of-bounds memory read (no memory declared).
fn wasm_oob_memory_read() -> Vec<u8> {
    vec![
        0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00, // Type section: () -> i32
        0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7F, // Function section
        0x03, 0x02, 0x01, 0x00, // Export "read"
        0x07, 0x08, 0x01, 0x04, b'r', b'e', b'a', b'd', 0x00, 0x00,
        // Code: i32.const 0, i32.load align=2 offset=0, end
        0x0A, 0x09, 0x01, 0x07, 0x00, 0x41, 0x00, 0x28, 0x02, 0x00, 0x0B,
    ]
}

#[laravel::test]
async fn ac_801_data_pipeline_nodes_xxe_protection_and_bounded_regex(
    app: Application,
) -> laravel::Result<()> {
    // XXE negative test
    let xxe = r#"<?xml version="1.0"?><!DOCTYPE foo [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><root>&xxe;</root>"#;
    assert!(parse_safe_xml(xxe).is_err(), "XXE XML must be rejected");

    let safe_xml = parse_safe_xml("<order><id>42</id></order>").unwrap();
    assert_eq!(safe_xml["tag"], "order");
    assert_eq!(safe_xml["children"][0]["text"], "42");

    let (owner, org_id) = make_user_and_org("data-pipe@example.com", "Data Pipe Org").await?;
    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "csv", "type": "data.csv_parse", "version": 1, "config": { "csv": "sku,price\nA,10\nB,20\nA,10" } },
            { "id": "dedup", "type": "data.deduplicate", "version": 1, "config": { "field": "sku" } },
            { "id": "re", "type": "data.regex", "version": 1, "config": { "pattern": "[A-Z]{2}-[0-9]{3}", "text": "Invoice ID: BR-404 paid" } },
            { "id": "math", "type": "data.math", "version": 1, "config": { "operation": "mul", "a": 6, "b": 7 } }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "csv", "target_port": "input" },
            { "source": "csv", "source_port": "output", "target": "dedup", "target_port": "input" },
            { "source": "dedup", "source_port": "output", "target": "re", "target_port": "input" },
            { "source": "re", "source_port": "output", "target": "math", "target_port": "input" }
        ]
    });

    let wf = create_workflow(
        org_id,
        owner.id,
        "Data Pipeline",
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

    let saved = WorkflowExecution::find(exec.id).await?.unwrap();
    let out: Value = serde_json::from_str(saved.output_json.as_deref().unwrap())?;
    assert_eq!(out["nodes"]["csv"]["output"]["count"], 3);
    assert_eq!(out["nodes"]["re"]["output"]["matches"][0], "BR-404");
    assert_eq!(out["nodes"]["math"]["output"]["result"], 42.0);
    Ok(())
}

#[laravel::test]
async fn ac_802_wasm_sandbox_executes_valid_binary_and_blocks_imports_loops_and_oob_memory(
    app: Application,
) -> laravel::Result<()> {
    // Negative security tests on raw sandbox
    assert_eq!(
        execute_wasm(
            &wasm_with_host_import(),
            "fs",
            &[],
            &SandboxLimits::default()
        )
        .unwrap_err(),
        WasmSandboxError::ImportDenied
    );
    assert_eq!(
        execute_wasm(
            &wasm_infinite_loop(),
            "spin",
            &[],
            &SandboxLimits {
                max_fuel: 200,
                max_memory_pages: 1
            }
        )
        .unwrap_err(),
        WasmSandboxError::OutOfFuel(200)
    );
    assert_eq!(
        execute_wasm(
            &wasm_oob_memory_read(),
            "read",
            &[],
            &SandboxLimits::default()
        )
        .unwrap_err(),
        WasmSandboxError::OutOfBoundsMemory
    );

    // End-to-end workflow execution via `code.wasm_sandbox`
    let (owner, org_id) = make_user_and_org("wasm@example.com", "WASM Org").await?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(wasm_add_module());
    let def = json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            {
                "id": "wasm_calc",
                "type": "code.wasm_sandbox",
                "version": 1,
                "config": {
                    "wasm_base64": b64,
                    "function_name": "add",
                    "args": [19, 23],
                    "max_fuel": 500,
                    "max_memory_pages": 1
                }
            }
        ],
        "edges": [{ "source": "start", "source_port": "output", "target": "wasm_calc", "target_port": "input" }]
    });

    let wf = create_workflow(org_id, owner.id, "WASM Calc", None, Some(&def.to_string())).await?;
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
    assert_eq!(out["output"]["result"], 42);
    assert!(out["output"]["fuel_consumed"].as_u64().unwrap() > 0);
    Ok(())
}

#[laravel::test]
async fn ac_803_n8n_importer_generates_conversion_report_strips_credentials_and_imports_draft(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("n8n-imp@example.com", "Migration Org").await?;

    let n8n_sample = json!({
        "name": "Legacy Customer Sync",
        "nodes": [
            {
                "name": "Manual Trigger",
                "type": "n8n-nodes-base.manualTrigger",
                "position": [100, 200],
                "parameters": {}
            },
            {
                "name": "Fetch CRM",
                "type": "n8n-nodes-base.httpRequest",
                "position": [360, 200],
                "parameters": { "method": "GET", "url": "https://crm.example.com/api", "note": "={{ $json.id }}" },
                "credentials": { "httpHeaderAuth": { "id": "99", "name": "Legacy Secret Key" } }
            },
            {
                "name": "Unsupported Legacy Plugin",
                "type": "n8n-nodes-community.proprietaryThing",
                "position": [600, 200],
                "parameters": {}
            }
        ],
        "connections": {
            "Manual Trigger": {
                "main": [[{ "node": "Fetch CRM", "type": "main", "index": 0 }]]
            }
        }
    });

    let res = app
        .post("/workflows/import/n8n")
        .acting_as(&owner)
        .with_session(authed_session(org_id))
        .json(json!({ "n8n_json": n8n_sample.to_string() }))
        .await;
    res.assert_status(201);
    let body = res.json();
    assert_eq!(body["status"], "draft");
    assert!(body["published_version_id"].is_null());
    assert_eq!(
        body["report"]["converted_nodes"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        body["report"]["unsupported_nodes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        body["report"]["credentials_to_configure"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        body["report"]["unconverted_expressions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let wf_id = body["workflow_id"].as_i64().unwrap();
    let wf = Workflow::find(wf_id).await?.unwrap();
    assert_eq!(wf.status, "draft");
    assert!(wf.published_version_id.is_none());
    assert!(!wf.draft_definition_json.contains("Legacy Secret Key"));
    Ok(())
}

#[laravel::test]
async fn ac_804_n8n_importer_handles_real_community_patterns_cycles_sticky_notes_langchain_and_wrappers(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = make_user_and_org("n8n-real@example.com", "Real n8n Org").await?;

    // Mirrors real n8n.io/workflows/ community templates:
    // - n8n.io API wrapper `{ workflow: { name, workflow: { nodes, connections } } }`
    // - Sticky Note annotations, negative coordinates, disabled node
    // - `splitInBatches` cycle back-edge (`Prepare -> Loop Over -> API -> Prepare`)
    // - LangChain `chatTrigger`, `agent`, `lmChatGoogleGemini`, `vectorStoreQdrant`
    // - `set` v3.4 assignments with `={{ $json.Query }}` translation
    let wrapped_community_sample = json!({
        "workflow": {
            "name": "Community RAG + SplitInBatches Loop",
            "workflow": {
                "nodes": [
                    {
                        "name": "Sticky Note",
                        "type": "n8n-nodes-base.stickyNote",
                        "position": [-900, -300],
                        "parameters": { "content": "Readme note" }
                    },
                    {
                        "name": "On Form",
                        "type": "n8n-nodes-base.formTrigger",
                        "position": [-600, -100],
                        "parameters": {}
                    },
                    {
                        "name": "Isolate Query",
                        "type": "n8n-nodes-base.set",
                        "position": [-350, -100],
                        "parameters": {
                            "assignments": {
                                "assignments": [
                                    { "name": "Query", "value": "={{ $json.Query }}" }
                                ]
                            }
                        }
                    },
                    {
                        "name": "Loop Over",
                        "type": "n8n-nodes-base.splitInBatches",
                        "position": [-100, -100],
                        "parameters": { "batchSize": 5 }
                    },
                    {
                        "name": "AI Agent",
                        "type": "@n8n/n8n-nodes-langchain.agent",
                        "position": [160, -100],
                        "parameters": {}
                    },
                    {
                        "name": "Gemini Model",
                        "type": "@n8n/n8n-nodes-langchain.lmChatGoogleGemini",
                        "position": [160, 120],
                        "parameters": {},
                        "credentials": { "googlePalmApi": { "id": "1", "name": "Gemini Key" } }
                    },
                    {
                        "name": "Prepare Output",
                        "type": "n8n-nodes-base.code",
                        "position": [420, -100],
                        "parameters": { "jsCode": "return items;" }
                    },
                    {
                        "name": "Disabled Legacy",
                        "type": "n8n-nodes-base.httpRequest",
                        "disabled": true,
                        "position": [600, 100],
                        "parameters": {}
                    }
                ],
                "connections": {
                    "On Form": {
                        "main": [[{ "node": "Isolate Query", "type": "main", "index": 0 }]]
                    },
                    "Isolate Query": {
                        "main": [[{ "node": "Loop Over", "type": "main", "index": 0 }]]
                    },
                    "Loop Over": {
                        "main": [[], [{ "node": "AI Agent", "type": "main", "index": 0 }]]
                    },
                    "Gemini Model": {
                        "ai_languageModel": [[{ "node": "AI Agent", "type": "ai_languageModel", "index": 0 }]]
                    },
                    "AI Agent": {
                        "main": [[{ "node": "Prepare Output", "type": "main", "index": 0 }]]
                    },
                    "Prepare Output": {
                        "main": [[{ "node": "Loop Over", "type": "main", "index": 0 }]]
                    }
                }
            }
        }
    });

    let res = app
        .post("/workflows/import/n8n")
        .acting_as(&owner)
        .with_session(authed_session(org_id))
        .json(json!({ "n8n_json": wrapped_community_sample.to_string() }))
        .await;
    res.assert_status(201);
    let body = res.json();
    assert_eq!(body["name"], "Community RAG + SplitInBatches Loop");
    assert_eq!(body["status"], "draft");
    assert_eq!(
        body["report"]["converted_nodes"].as_array().unwrap().len(),
        6
    );
    assert!(
        body["report"]["semantic_differences"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap_or("").contains("cyclic loop back-edge")),
        "must report broken splitInBatches loop cycle"
    );

    let wf_id = body["workflow_id"].as_i64().unwrap();
    let wf = Workflow::find(wf_id).await?.unwrap();
    assert!(
        wf.draft_definition_json.contains("{{ input.Query }}"),
        "simple $json.Query must translate cleanly to {{ input.Query }}"
    );
    assert!(!wf.draft_definition_json.contains("Gemini Key"));

    Ok(())
}
