//! M0 Technical Proof: Verifies `laravel-rust 0.3.0` native durable workflow capabilities
//! required by `ExecuteAutomation` (ADR-003).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::context;
use laravel::foundation::ApplicationBuilder;
use laravel::queue::{self, Batch, Queueable, callback};
use laravel::task;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::workflow::{self, Run, Started, workflow};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn workflow_test_app() -> Application {
    workflow_test_builder().create()
}

fn workflow_test_builder() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("MAIL_MAILER", "log"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("WORKFLOW_STORE", "memory"),
        ])
}

// ---------------------------------------------------------------------------
// 1. Dynamic step IDs, branching, persistence, replay, and sleep
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DynamicNodeSpec {
    id: String,
    kind: String,
    value: i64,
}

#[derive(Queueable)]
struct ProofDynamicGraph {
    nodes: Vec<DynamicNodeSpec>,
}

static DYNAMIC_EXECUTIONS: AtomicUsize = AtomicUsize::new(0);

#[workflow(name = "proof.dynamic_graph")]
impl ProofDynamicGraph {
    async fn handle(self, run: &Run) -> laravel::Result<Value> {
        let mut total = 0_i64;

        for (index, node) in self.nodes.iter().enumerate() {
            let step_id = format!("node:{}:seq:{index}", node.id);
            let delta = node.value;
            let result = run
                .step(step_id, async move {
                    DYNAMIC_EXECUTIONS.fetch_add(1, Ordering::SeqCst);
                    Ok::<i64, laravel::Error>(delta)
                })
                .await?;
            total += result;

            if node.kind == "branch_check" {
                if total >= 10 {
                    run.sleep(5.minutes()).named("high-branch-delay").await?;
                    let bonus = run
                        .step("branch:high:bonus", async {
                            Ok::<i64, laravel::Error>(100)
                        })
                        .await?;
                    total += bonus;
                } else {
                    let bonus = run
                        .step("branch:low:bonus", async { Ok::<i64, laravel::Error>(1) })
                        .await?;
                    total += bonus;
                }
            }
        }

        Ok(json!({ "total": total }))
    }
}

#[laravel::test(app = workflow_test_app)]
async fn dynamic_steps_branching_sleep_and_replay_execute_each_step_once(
    app: Application,
) -> laravel::Result<()> {
    let before = DYNAMIC_EXECUTIONS.load(Ordering::SeqCst);

    let run = app
        .workflow(ProofDynamicGraph {
            nodes: vec![
                DynamicNodeSpec {
                    id: "trigger".into(),
                    kind: "set".into(),
                    value: 4,
                },
                DynamicNodeSpec {
                    id: "check".into(),
                    kind: "branch_check".into(),
                    value: 8,
                },
                DynamicNodeSpec {
                    id: "finalize".into(),
                    kind: "set".into(),
                    value: 3,
                },
            ],
        })
        .await;

    run.assert_sleeping();
    run.assert_step_ran("node:trigger:seq:0");
    run.assert_step_ran("node:check:seq:1");
    run.assert_step_not_ran("branch:high:bonus");
    run.assert_step_not_ran("branch:low:bonus");

    // Advance past the durable sleep; earlier steps MUST replay from persistence, not re-execute.
    app.travel(6.minutes());
    run.advance()
        .await
        .assert_step_ran("branch:high:bonus")
        .assert_step_not_ran("branch:low:bonus")
        .assert_step_ran("node:finalize:seq:2")
        .assert_step_tries("node:trigger:seq:0", 1)
        .assert_step_tries("node:check:seq:1", 1)
        .assert_completed_with(json!({ "total": 115 }));

    let after = DYNAMIC_EXECUTIONS.load(Ordering::SeqCst);
    assert_eq!(
        after - before,
        3,
        "each dynamic node must execute exactly once across replay"
    );

    Ok(())
}

// ---------------------------------------------------------------------------
// 2. Retries, deterministic idempotency keys (`current_step().key()`), and fatal errors
// ---------------------------------------------------------------------------

#[derive(Queueable)]
struct ProofRetryAndIdempotency {
    should_fail_permanently: bool,
}

#[derive(Clone, Default)]
struct RecordedKeys {
    keys: Arc<std::sync::Mutex<Vec<(u32, String)>>>,
}

#[workflow(name = "proof.retry_idempotency")]
impl ProofRetryAndIdempotency {
    async fn handle(self, run: &Run, recorder: Inject<RecordedKeys>) -> laravel::Result<String> {
        let keys = recorder.keys.clone();
        let permanent = self.should_fail_permanently;

        run.step("external_call", async move {
            let step = workflow::current_step();
            let attempt = step.attempt();
            let key = step.key().to_owned();
            keys.lock()
                .expect("lock poisoned")
                .push((attempt, key.clone()));

            if permanent {
                return Err(workflow::fatal(laravel::Error::msg("declined permanently")));
            }

            if attempt < 2 {
                return Err(laravel::Error::msg("transient upstream 503"));
            }

            Ok(key)
        })
        .tries(3)
        .backoff([5.seconds(), 15.seconds()])
        .await
    }
}

#[laravel::test]
async fn step_retries_keep_deterministic_idempotency_key_and_fatal_skips_retries()
-> laravel::Result<()> {
    let recorder = RecordedKeys::default();
    let app = workflow_test_builder()
        .with_services({
            let recorder = recorder.clone();
            move |services| {
                services.instance(recorder.clone());
            }
        })
        .create();

    let run = app
        .workflow(ProofRetryAndIdempotency {
            should_fail_permanently: false,
        })
        .await;

    run.assert_retrying("external_call");
    app.travel(6.seconds());
    run.advance()
        .await
        .assert_step_tries("external_call", 2)
        .assert_completed();

    let recorded = recorder.keys.lock().expect("lock poisoned").clone();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0].0, 1);
    assert_eq!(recorded[1].0, 2);
    assert_eq!(
        recorded[0].1, recorded[1].1,
        "idempotency key must stay identical across retries"
    );

    // Fatal error fails immediately on attempt 1 without retries.
    let fatal_recorder = RecordedKeys::default();
    let fatal_app = workflow_test_builder()
        .with_services({
            let fatal_recorder = fatal_recorder.clone();
            move |services| {
                services.instance(fatal_recorder.clone());
            }
        })
        .create();

    let fatal_run = fatal_app
        .workflow(ProofRetryAndIdempotency {
            should_fail_permanently: true,
        })
        .await;

    fatal_run
        .assert_step_tries("external_call", 1)
        .assert_failed_with("declined permanently");

    Ok(())
}

// ---------------------------------------------------------------------------
// 3. Wait/resume, early claim, timeout, inbox, and cancellation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Approval {
    Approved,
    Rejected,
}

#[derive(Queueable)]
struct ProofHumanApproval {
    request_id: i64,
}

#[workflow(name = "proof.human_approval")]
impl ProofHumanApproval {
    async fn handle(self, run: &Run) -> laravel::Result<String> {
        let token = format!("approval.{}", self.request_id);
        let decision = run.wait_for::<Approval>(&token).timeout(1.hours()).await?;

        match decision {
            Some(Approval::Approved) => Ok("approved".into()),
            Some(Approval::Rejected) => Ok("rejected".into()),
            None => Ok("timed_out".into()),
        }
    }
}

#[laravel::test(app = workflow_test_app)]
async fn wait_resume_early_claim_timeout_and_cancellation(app: Application) -> laravel::Result<()> {
    // Normal wait & resume
    let run = app.workflow(ProofHumanApproval { request_id: 1 }).await;
    run.assert_waiting_for("approval.1");
    run.resume("approval.1", Approval::Approved)
        .await
        .assert_completed_with("approved".to_string());

    // Timeout branch
    let timeout_run = app.workflow(ProofHumanApproval { request_id: 2 }).await;
    timeout_run.assert_waiting_for("approval.2");
    app.travel(2.hours());
    timeout_run
        .advance()
        .await
        .assert_completed_with("timed_out".to_string());

    // Cancellation while waiting
    let cancel_run = app.workflow(ProofHumanApproval { request_id: 3 }).await;
    cancel_run.assert_waiting_for("approval.3");
    workflow::cancel(cancel_run.id())
        .reason("cancelled by operator")
        .await?;
    let info = workflow::find(cancel_run.id())
        .await?
        .expect("run must exist");
    assert_eq!(info.error(), Some("cancelled by operator"));

    Ok(())
}

#[derive(Queueable)]
struct ProofInbox {
    channel: String,
}

#[workflow(name = "proof.inbox")]
impl ProofInbox {
    async fn handle(self, run: &Run) -> laravel::Result<Vec<i64>> {
        let mut inbox = run.inbox_for::<i64>(&self.channel);
        let mut received = Vec::new();
        while received.len() < 2 {
            if let Some(item) = inbox.next().timeout(10.minutes()).await? {
                received.push(item);
            } else {
                break;
            }
        }
        Ok(received)
    }
}

#[laravel::test(app = workflow_test_app)]
async fn inbox_delivers_multiple_messages_in_order(app: Application) -> laravel::Result<()> {
    let run = app
        .workflow(ProofInbox {
            channel: "inbox.events".into(),
        })
        .await;
    run.assert_waiting_for("inbox.events");
    run.resume("inbox.events", 10_i64)
        .await
        .assert_waiting_for("inbox.events");
    run.resume("inbox.events", 20_i64)
        .await
        .assert_completed_with(vec![10_i64, 20_i64]);

    Ok(())
}

// ---------------------------------------------------------------------------
// 4. Single-worker parallelism (`task::try_join!`) & distributed fan-out/fan-in (`queue::batch`)
// ---------------------------------------------------------------------------

#[derive(Queueable)]
struct ProofParallelSteps;

#[workflow(name = "proof.parallel_steps")]
impl ProofParallelSteps {
    async fn handle(self, run: &Run) -> laravel::Result<i64> {
        let (left, right) = task::try_join!(
            run.step("branch:left", async { Ok::<i64, laravel::Error>(21) }),
            run.step("branch:right", async { Ok::<i64, laravel::Error>(21) }),
        )?;

        Ok(left + right)
    }
}

#[laravel::test(app = workflow_test_app)]
async fn parallel_steps_execute_with_task_try_join(app: Application) -> laravel::Result<()> {
    let run = app.workflow(ProofParallelSteps).await;
    run.assert_step_ran("branch:left")
        .assert_step_ran("branch:right")
        .assert_completed_with(42_i64);

    Ok(())
}

#[derive(Queueable)]
struct FanOutItemJob {
    value: i64,
}

#[laravel::queue::job]
impl FanOutItemJob {
    async fn handle(self) -> laravel::Result<()> {
        let _ = self.value;
        Ok(())
    }
}

#[callback]
async fn fan_out_done(token: String, batch: &Batch) -> laravel::Result<()> {
    workflow::resume(token, batch.failed_jobs() == 0).await?;
    Ok(())
}

#[derive(Queueable)]
struct ProofFanOutFanIn {
    batch_key: String,
    items: Vec<i64>,
}

#[workflow(name = "proof.fan_out_fan_in")]
impl ProofFanOutFanIn {
    async fn handle(self, run: &Run) -> laravel::Result<bool> {
        let token = format!("batch.{}.done", self.batch_key);
        let items = self.items;

        run.step("dispatch_batch", {
            let token = token.clone();
            async move {
                let jobs = items.into_iter().map(|value| FanOutItemJob { value });
                queue::batch(jobs).finally(fan_out_done(token)).await?;
                Ok(())
            }
        })
        .await?;

        run.wait_for::<bool>(&token).await
    }
}

#[laravel::test(app = postgres_workflow_app)]
async fn distributed_fan_out_fan_in_with_claimed_token(app: Application) -> laravel::Result<()> {
    let run = app
        .workflow(ProofFanOutFanIn {
            batch_key: "demo-1".into(),
            items: vec![1, 2, 3],
        })
        .claim("batch.demo-1.done")
        .await;

    run.assert_step_ran("dispatch_batch")
        .assert_completed_with(true);

    Ok(())
}

// ---------------------------------------------------------------------------
// 5. Unique start deduplication & tenant context propagation
// ---------------------------------------------------------------------------

#[derive(Queueable)]
struct ProofTenantContext;

#[workflow(name = "proof.tenant_context")]
impl ProofTenantContext {
    async fn handle(self, run: &Run) -> laravel::Result<Option<String>> {
        run.step("read_tenant_context", async {
            Ok(context::get::<String>("organization_id"))
        })
        .await
    }
}

#[laravel::test(app = workflow_test_app)]
async fn tenant_context_propagates_and_unique_start_deduplicates(
    _app: Application,
) -> laravel::Result<()> {
    context::add("organization_id", "org_42");
    let run_id = ProofTenantContext.start().await?;
    let info = workflow::find(run_id).await?.expect("run must exist");
    assert_eq!(
        info.output::<Option<String>>()?,
        Some(Some("org_42".to_string()))
    );

    let first = ProofHumanApproval { request_id: 99 }
        .start()
        .unique("unique.approval.99")
        .await?;
    let second = ProofHumanApproval { request_id: 99 }
        .start()
        .unique("unique.approval.99")
        .await?;

    assert!(matches!(first, Started::New(_)));
    assert_eq!(second, Started::Existing(first.id()));

    Ok(())
}

// ---------------------------------------------------------------------------
// 6. Real PostgreSQL database workflow store persistence & replay
// ---------------------------------------------------------------------------

fn postgres_workflow_app() -> Application {
    app::testing::configure()
        .with_env("WORKFLOW_STORE", "database")
        .create()
}

#[laravel::test(app = postgres_workflow_app)]
async fn database_workflow_store_persists_runs_and_steps_in_postgres(
    app: Application,
) -> laravel::Result<()> {
    let run = app
        .workflow(ProofDynamicGraph {
            nodes: vec![
                DynamicNodeSpec {
                    id: "pg_start".into(),
                    kind: "set".into(),
                    value: 12,
                },
                DynamicNodeSpec {
                    id: "pg_branch".into(),
                    kind: "branch_check".into(),
                    value: 5,
                },
            ],
        })
        .await;

    run.assert_sleeping();

    let run_id_str = run.id().to_string();
    let stored_runs = laravel::db::query!("SELECT id FROM workflow_runs WHERE id = {run_id_str}")
        .select()
        .await?;
    assert_eq!(
        stored_runs.len(),
        1,
        "workflow run must be persisted in PostgreSQL"
    );

    app.travel(6.minutes());
    run.advance()
        .await
        .assert_completed_with(json!({ "total": 117 }));

    let stored_steps =
        laravel::db::query!("SELECT name FROM workflow_steps WHERE run_id = {run_id_str}")
            .select()
            .await?;
    assert!(
        stored_steps.len() >= 3,
        "workflow steps must be persisted in PostgreSQL"
    );

    Ok(())
}
