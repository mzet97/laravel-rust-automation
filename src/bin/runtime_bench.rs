//! Reproducible Release Benchmark Suite for Laravel Rust Automation (`SPEC-009`, `FR-902`).
//!
//! Run with: `cargo run --release --locked --offline --bin runtime_bench`
//! Measures real p50 / p95 / p99 latencies and throughput across core runtime workloads.

use std::sync::Arc;
use std::time::Instant;

use app::actions::triggers::{sign_webhook_payload, verify_hmac_signature};
use app::automation::expressions::{EvalScope, resolve_value};
use app::automation::graph::{EdgeSpec, NodeSpec, WorkflowDefinition};
use app::automation::sandbox::wasm::{SandboxLimits, execute_wasm};
use app::embedded::{AutomationServiceProvider, EmbeddedAutomationEngine, HostPrincipal};
use serde_json::{Value, json};

fn build_sequential_dag(node_count: usize) -> WorkflowDefinition {
    let mut nodes = Vec::with_capacity(node_count);
    let mut edges = Vec::with_capacity(node_count.saturating_sub(1));
    nodes.push(NodeSpec {
        id: "n0".into(),
        node_type: "trigger.manual".into(),
        version: 1,
        label: None,
        config: json!({}),
        credential_id: None,
        retry: None,
        timeout_seconds: None,
        position: None,
    });
    for i in 1..node_count {
        nodes.push(NodeSpec {
            id: format!("n{i}"),
            node_type: "data.set_fields".into(),
            version: 1,
            label: None,
            config: json!({ "fields": { "step": i } }),
            credential_id: None,
            retry: None,
            timeout_seconds: None,
            position: None,
        });
        edges.push(EdgeSpec {
            source: format!("n{}", i - 1),
            source_port: "output".into(),
            target: format!("n{i}"),
            target_port: "input".into(),
        });
    }
    WorkflowDefinition {
        schema_version: 1,
        nodes,
        edges,
        policies: Default::default(),
    }
}

fn build_branching_dag() -> WorkflowDefinition {
    serde_json::from_value(json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "if_1", "type": "logic.if", "version": 1, "config": { "condition": "input.amount >= 100" } },
            { "id": "hi", "type": "data.set_fields", "version": 1, "config": { "fields": { "tier": "priority" } } },
            { "id": "lo", "type": "data.set_fields", "version": 1, "config": { "fields": { "tier": "standard" } } }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "if_1", "target_port": "input" },
            { "source": "if_1", "source_port": "true", "target": "hi", "target_port": "input" },
            { "source": "if_1", "source_port": "false", "target": "lo", "target_port": "input" }
        ]
    }))
    .unwrap()
}

fn build_fanout_fanin_dag() -> WorkflowDefinition {
    serde_json::from_value(json!({
        "schema_version": 1,
        "nodes": [
            { "id": "start", "type": "trigger.manual", "version": 1, "config": {} },
            { "id": "b1", "type": "data.set_fields", "version": 1, "config": { "keep_existing": false, "fields": { "a": 1 } } },
            { "id": "b2", "type": "data.set_fields", "version": 1, "config": { "keep_existing": false, "fields": { "b": 2 } } },
            { "id": "b3", "type": "data.set_fields", "version": 1, "config": { "keep_existing": false, "fields": { "c": 3 } } },
            { "id": "merge", "type": "flow.merge", "version": 1, "config": { "mode": "object" } }
        ],
        "edges": [
            { "source": "start", "source_port": "output", "target": "b1", "target_port": "input" },
            { "source": "start", "source_port": "output", "target": "b2", "target_port": "input" },
            { "source": "start", "source_port": "output", "target": "b3", "target_port": "input" },
            { "source": "b1", "source_port": "output", "target": "merge", "target_port": "input" },
            { "source": "b2", "source_port": "output", "target": "merge", "target_port": "input" },
            { "source": "b3", "source_port": "output", "target": "merge", "target_port": "input" }
        ]
    }))
    .unwrap()
}

fn wasm_add_bytes() -> Vec<u8> {
    vec![
        0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00, 0x01, 0x07, 0x01, 0x60, 0x02, 0x7F, 0x7F,
        0x01, 0x7F, 0x03, 0x02, 0x01, 0x00, 0x07, 0x07, 0x01, 0x03, b'a', b'd', b'd', 0x00, 0x00,
        0x0A, 0x09, 0x01, 0x07, 0x00, 0x20, 0x00, 0x20, 0x01, 0x6A, 0x0B,
    ]
}

fn report(name: &str, samples_us: &mut [u64], total_secs: f64) {
    samples_us.sort_unstable();
    let n = samples_us.len();
    let p50 = samples_us[n / 2];
    let p95 = samples_us[(n * 95) / 100];
    let p99 = samples_us[(n * 99) / 100];
    let ops_sec = (n as f64) / total_secs.max(1e-9);
    println!(
        "| {name:<36} | {n:>6} | {p50:>8} us | {p95:>8} us | {p99:>8} us | {ops_sec:>10.1} ops/s |"
    );
}

#[tokio::main]
async fn main() {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("MAIL_MAILER", "log"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_providers(|providers| {
            providers.add(AutomationServiceProvider::new());
        })
        .create();

    let engine = Arc::new((*app.resolve::<EmbeddedAutomationEngine>().await).clone());
    let principal = HostPrincipal {
        user_id: 1,
        organization_id: 1,
        host_role: "owner".into(),
    };

    println!(
        "| Scenario                             |   Runs |      p50 |      p95 |      p99 |      Throughput |"
    );
    println!("|---|---:|---:|---:|---:|---:|");

    // 1. 10-node sequential DAG
    let dag10 = build_sequential_dag(10);
    let mut s = Vec::with_capacity(500);
    let t0 = Instant::now();
    for _ in 0..500 {
        let start = Instant::now();
        engine
            .execute_in_process(&principal, "bench10", &dag10, json!({"v": 1}))
            .await
            .unwrap();
        s.push(start.elapsed().as_micros() as u64);
    }
    report("10-node sequential DAG", &mut s, t0.elapsed().as_secs_f64());

    // 2. 100-node sequential DAG
    let dag100 = build_sequential_dag(100);
    let mut s = Vec::with_capacity(100);
    let t0 = Instant::now();
    for _ in 0..100 {
        let start = Instant::now();
        engine
            .execute_in_process(&principal, "bench100", &dag100, json!({"v": 1}))
            .await
            .unwrap();
        s.push(start.elapsed().as_micros() as u64);
    }
    report(
        "100-node sequential DAG",
        &mut s,
        t0.elapsed().as_secs_f64(),
    );

    // 3. Branching DAG
    let branch_dag = build_branching_dag();
    let mut s = Vec::with_capacity(500);
    let t0 = Instant::now();
    for i in 0..500 {
        let start = Instant::now();
        engine
            .execute_in_process(
                &principal,
                "branch",
                &branch_dag,
                json!({"amount": if i % 2 == 0 { 150 } else { 50 }}),
            )
            .await
            .unwrap();
        s.push(start.elapsed().as_micros() as u64);
    }
    report("Branching (IF) DAG", &mut s, t0.elapsed().as_secs_f64());

    // 4. Fan-out / Fan-in Merge DAG
    let fan_dag = build_fanout_fanin_dag();
    let mut s = Vec::with_capacity(500);
    let t0 = Instant::now();
    for _ in 0..500 {
        let start = Instant::now();
        engine
            .execute_in_process(&principal, "fan", &fan_dag, json!({}))
            .await
            .unwrap();
        s.push(start.elapsed().as_micros() as u64);
    }
    report(
        "Fan-out / Fan-in Merge DAG",
        &mut s,
        t0.elapsed().as_secs_f64(),
    );

    // 5. JSON Transform / Expression Engine
    let tpl: Value = json!({
        "email": "{{ lower(trim(input.email)) }}",
        "tier": "{{ upper(input.tier ?? 'free') }}",
        "eligible": "{{ input.amount >= 100 && input.active == true }}"
    });
    let scope = EvalScope {
        input: json!({ "email": "  Alice@Example.COM ", "tier": "pro", "amount": 250, "active": true }),
        nodes: Default::default(),
        execution: json!({ "id": 1 }),
        workflow: json!({ "name": "bench" }),
        variables: json!({}),
    };
    let mut s = Vec::with_capacity(2000);
    let t0 = Instant::now();
    for _ in 0..2000 {
        let start = Instant::now();
        let _ = resolve_value(&tpl, &scope).unwrap();
        s.push(start.elapsed().as_micros() as u64);
    }
    report(
        "Expression JSON transform",
        &mut s,
        t0.elapsed().as_secs_f64(),
    );

    // 6. Webhook HMAC-SHA256 sign + constant-time verify
    let payload = br#"{"event":"order.created","order_id":98765,"total_cents":4990}"#;
    let secret = "whsec_benchmark_key_1234567890";
    let ts = 1_750_000_000i64;
    let ts_str = ts.to_string();
    let sig = sign_webhook_payload(secret, ts, payload);
    let mut s = Vec::with_capacity(5000);
    let t0 = Instant::now();
    for _ in 0..5000 {
        let start = Instant::now();
        verify_hmac_signature(secret, Some(&ts_str), Some(&sig), payload, ts + 5).unwrap();
        s.push(start.elapsed().as_micros() as u64);
    }
    report(
        "Webhook HMAC-SHA256 verify",
        &mut s,
        t0.elapsed().as_secs_f64(),
    );

    // 7. Pure-Rust WASM Sandbox execution
    let wasm = wasm_add_bytes();
    let limits = SandboxLimits::default();
    let mut s = Vec::with_capacity(2000);
    let t0 = Instant::now();
    for _ in 0..2000 {
        let start = Instant::now();
        let out = execute_wasm(&wasm, "add", &[19, 23], &limits).unwrap();
        assert_eq!(out.result, Some(42));
        s.push(start.elapsed().as_micros() as u64);
    }
    report(
        "WASM sandbox add(19,23)",
        &mut s,
        t0.elapsed().as_secs_f64(),
    );

    // 8. Concurrent multi-tenant DAG execution (16 parallel tasks across 4 tenants)
    let mut s = Vec::with_capacity(640);
    let t0 = Instant::now();
    let mut handles = Vec::new();
    for tenant in 1..=16 {
        let eng = Arc::clone(&engine);
        let d = dag10.clone();
        handles.push(tokio::spawn(async move {
            let p = HostPrincipal {
                user_id: tenant,
                organization_id: (tenant % 4) + 1,
                host_role: "admin".into(),
            };
            let mut local = Vec::with_capacity(40);
            for _ in 0..40 {
                let st = Instant::now();
                eng.execute_in_process(&p, "mt", &d, json!({"t": tenant}))
                    .await
                    .unwrap();
                local.push(st.elapsed().as_micros() as u64);
            }
            local
        }));
    }
    for h in handles {
        s.extend(h.await.unwrap());
    }
    report(
        "Concurrent multi-tenant (16x40)",
        &mut s,
        t0.elapsed().as_secs_f64(),
    );
}
