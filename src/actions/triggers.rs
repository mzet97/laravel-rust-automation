//! M4 Trigger & Human Approval actions:
//! - Webhook endpoints with HMAC-SHA256 verification, replay window, and deduplication.
//! - Cron schedules with PostgreSQL `FOR UPDATE SKIP LOCKED` and overlap protection.
//! - Tenant-scoped domain event subscriptions and dispatch.
//! - Durable human-in-the-loop approvals backed by `laravel::workflow::resume`.

use hmac::{Hmac, KeyInit, Mac};
use laravel::db;
use laravel::model::create;
use laravel::workflow;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::actions::workflows::{ExecuteOutcome, execute_workflow_with_trigger};
use crate::models::{
    DomainEventSubscription, HumanApproval, WebhookEndpoint, Workflow, WorkflowExecution,
    WorkflowSchedule,
};

type HmacSha256 = Hmac<Sha256>;

pub const MAX_WEBHOOK_BYTES: usize = 256 * 1024;
pub const WEBHOOK_REPLAY_WINDOW_SECS: i64 = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalDecision {
    pub approved: bool,
    pub decided_by_user_id: i64,
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------
// 1. Webhooks (HMAC-SHA256 + replay window + idempotency deduplication)
// ---------------------------------------------------------------------------

pub async fn create_webhook_endpoint(
    organization_id: i64,
    workflow_id: i64,
    actor_user_id: i64,
    environment: &str,
    require_signature: bool,
    response_mode: &str,
) -> laravel::Result<Option<(WebhookEndpoint, String)>> {
    let exists = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await?
    .is_some();
    if !exists {
        return Ok(None);
    }

    let env = match environment {
        "test" => "test",
        _ => "production",
    };
    let mode = match response_mode {
        "sync" => "sync",
        _ => "async",
    };

    let path_token = format!("wh_{}", laravel::str::random(32));
    let raw_secret = laravel::str::random(40);
    let encrypted = laravel::crypt::encrypt_string(&raw_secret)?;

    let endpoint = create!(WebhookEndpoint {
        organization_id: organization_id,
        workflow_id: workflow_id,
        path_token: path_token,
        environment: env.to_string(),
        hmac_secret_encrypted: encrypted,
        require_signature: require_signature,
        response_mode: mode.to_string(),
        is_active: true,
    })
    .await?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "webhook.created",
        "webhook_endpoint",
        Some(endpoint.id),
        Some(json!({
            "workflow_id": workflow_id,
            "environment": env,
            "require_signature": require_signature,
        })),
    )
    .await?;

    Ok(Some((endpoint, raw_secret)))
}

/// Computes `sha256=<hex>` over `{timestamp}.{raw_body}`.
pub fn sign_webhook_payload(secret: &str, timestamp: i64, raw_body: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(raw_body);
    let bytes = mac.finalize().into_bytes();
    format!("sha256={}", hex::encode(bytes))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebhookAuthError {
    MissingHeaders,
    InvalidTimestamp,
    ExpiredTimestamp,
    InvalidSignature,
}

pub fn verify_hmac_signature(
    secret: &str,
    timestamp_header: Option<&str>,
    signature_header: Option<&str>,
    raw_body: &[u8],
    now_secs: i64,
) -> Result<i64, WebhookAuthError> {
    let (Some(ts_raw), Some(sig_raw)) = (timestamp_header, signature_header) else {
        return Err(WebhookAuthError::MissingHeaders);
    };

    let timestamp: i64 = ts_raw
        .trim()
        .parse()
        .map_err(|_| WebhookAuthError::InvalidTimestamp)?;

    if (now_secs - timestamp).abs() > WEBHOOK_REPLAY_WINDOW_SECS {
        return Err(WebhookAuthError::ExpiredTimestamp);
    }

    let provided_hex = sig_raw
        .trim()
        .strip_prefix("sha256=")
        .unwrap_or(sig_raw.trim());
    let provided_bytes =
        hex::decode(provided_hex).map_err(|_| WebhookAuthError::InvalidSignature)?;

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(raw_body);
    let expected = mac.finalize().into_bytes();

    if provided_bytes.len() == expected.len()
        && bool::from(provided_bytes.ct_eq(expected.as_slice()))
    {
        Ok(timestamp)
    } else {
        Err(WebhookAuthError::InvalidSignature)
    }
}

pub enum WebhookIngestOutcome {
    NotFound,
    PayloadTooLarge,
    Unauthorized(WebhookAuthError),
    WorkflowNotPublished,
    Duplicate { execution_id: Option<i64> },
    Accepted(Box<WorkflowExecution>),
}

pub async fn ingest_webhook(
    path_token: &str,
    timestamp_header: Option<&str>,
    signature_header: Option<&str>,
    idempotency_key_header: Option<&str>,
    raw_body: &[u8],
) -> laravel::Result<WebhookIngestOutcome> {
    if raw_body.len() > MAX_WEBHOOK_BYTES {
        return Ok(WebhookIngestOutcome::PayloadTooLarge);
    }

    let Some(endpoint) = WebhookEndpoint::first_where(
        WebhookEndpoint::path_token.eq(path_token) & WebhookEndpoint::is_active.eq(true),
    )
    .await?
    else {
        return Ok(WebhookIngestOutcome::NotFound);
    };

    let now_ts = laravel::now().timestamp();
    let now_secs = now_ts.as_second();
    let verified_ts = if endpoint.require_signature {
        let secret = laravel::crypt::decrypt_string(&endpoint.hmac_secret_encrypted)?;
        match verify_hmac_signature(
            &secret,
            timestamp_header,
            signature_header,
            raw_body,
            now_secs,
        ) {
            Ok(ts) => Some(ts),
            Err(err) => return Ok(WebhookIngestOutcome::Unauthorized(err)),
        }
    } else {
        None
    };

    let idempotency_key = match idempotency_key_header
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
    {
        Some(key) => key.to_string(),
        None => {
            if let Some(ts) = verified_ts {
                let body_hash = hex::encode(Sha256::digest(raw_body));
                format!("hmac:{ts}:{}", &body_hash[..32])
            } else {
                format!("auto:{}", laravel::str::uuid7())
            }
        }
    };

    let org_id = endpoint.organization_id;
    let endpoint_id = endpoint.id;
    let inserted = db::query!(
        "INSERT INTO webhook_events (organization_id, webhook_endpoint_id, idempotency_key, received_at)
         VALUES ({org_id}, {endpoint_id}, {idempotency_key}, {now_ts})
         ON CONFLICT (webhook_endpoint_id, idempotency_key) DO NOTHING
         RETURNING id"
    )
    .select_one()
    .await?;

    let Some(event_row) = inserted else {
        let existing = db::query!(
            "SELECT execution_id
             FROM webhook_events
             WHERE webhook_endpoint_id = {endpoint_id} AND idempotency_key = {idempotency_key}"
        )
        .select_one()
        .await?;
        let execution_id = existing
            .and_then(|r| r.try_get::<Option<i64>>("execution_id").ok())
            .flatten();
        return Ok(WebhookIngestOutcome::Duplicate { execution_id });
    };

    let event_id: i64 = event_row.try_get("id")?;
    let parsed_body: Value = serde_json::from_slice(raw_body).unwrap_or_else(|_| {
        json!({
            "raw": String::from_utf8_lossy(raw_body).to_string(),
        })
    });

    let payload = json!({
        "webhook": {
            "endpoint_id": endpoint.id,
            "environment": endpoint.environment,
            "idempotency_key": idempotency_key,
            "received_at": now_secs,
        },
        "body": parsed_body,
    });

    match execute_workflow_with_trigger(
        endpoint.organization_id,
        endpoint.workflow_id,
        None,
        "webhook",
        payload,
        0,
    )
    .await?
    {
        ExecuteOutcome::NotFound => Ok(WebhookIngestOutcome::NotFound),
        ExecuteOutcome::NotPublished => Ok(WebhookIngestOutcome::WorkflowNotPublished),
        ExecuteOutcome::Started(execution) => {
            let exec_id = execution.id;
            db::query!("UPDATE webhook_events SET execution_id = {exec_id} WHERE id = {event_id}")
                .update()
                .await?;
            Ok(WebhookIngestOutcome::Accepted(execution))
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Cron Schedules (`cronexpr` + `FOR UPDATE SKIP LOCKED` + overlap policy)
// ---------------------------------------------------------------------------

pub fn compute_next_run(
    cron_expression: &str,
    timezone: &str,
    after_secs: i64,
) -> Result<i64, String> {
    let trimmed_expr = cron_expression.trim();
    let trimmed_tz = if timezone.trim().is_empty() {
        "UTC"
    } else {
        timezone.trim()
    };
    let full = format!("{trimmed_expr} {trimmed_tz}");
    let crontab =
        cronexpr::parse_crontab(&full).map_err(|e| format!("invalid cron expression: {e}"))?;
    let ts = cronexpr::jiff::Timestamp::from_second(after_secs)
        .map_err(|e| format!("invalid timestamp: {e}"))?;
    let next = crontab
        .find_next(ts)
        .map_err(|e| format!("failed to compute next schedule time: {e}"))?;
    Ok(next.timestamp().as_second())
}

pub async fn create_schedule(
    organization_id: i64,
    workflow_id: i64,
    actor_user_id: i64,
    cron_expression: &str,
    timezone: &str,
    overlap_policy: &str,
) -> laravel::Result<Result<Option<WorkflowSchedule>, String>> {
    let exists = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await?
    .is_some();
    if !exists {
        return Ok(Ok(None));
    }

    let policy = match overlap_policy {
        "allow" => "allow",
        "skip" | "" => "skip",
        other => {
            return Ok(Err(format!(
                "unsupported overlap_policy `{other}`; expected `skip` or `allow`"
            )));
        }
    };

    let tz = if timezone.trim().is_empty() {
        "UTC"
    } else {
        timezone.trim()
    };
    let now_ts = laravel::now().timestamp();
    let next_secs = match compute_next_run(cron_expression, tz, now_ts.as_second()) {
        Ok(next) => next,
        Err(msg) => return Ok(Err(msg)),
    };
    let next_ts = laravel::time::Timestamp::from_second(next_secs)
        .map_err(|e| laravel::Error::msg(format!("invalid schedule timestamp: {e}")))?;

    let cron_trimmed = cron_expression.trim().to_string();
    let row = db::query!(
        "INSERT INTO workflow_schedules (organization_id, workflow_id, cron_expression, timezone, overlap_policy, is_active, next_run_at, created_at, updated_at)
         VALUES ({organization_id}, {workflow_id}, {cron_trimmed}, {tz}, {policy}, TRUE, {next_ts}, {now_ts}, {now_ts})
         RETURNING id"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::Error::msg("failed to insert workflow schedule"))?;

    let id: i64 = row.try_get("id")?;
    let schedule = WorkflowSchedule::find(id)
        .await?
        .ok_or_else(|| laravel::Error::msg("created workflow schedule missing"))?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "schedule.created",
        "workflow_schedule",
        Some(schedule.id),
        Some(json!({
            "workflow_id": workflow_id,
            "cron_expression": schedule.cron_expression,
            "timezone": schedule.timezone,
            "overlap_policy": schedule.overlap_policy,
        })),
    )
    .await?;

    Ok(Ok(Some(schedule)))
}

#[derive(Debug, Clone, db::FromRow)]
struct DueScheduleRow {
    id: i64,
    organization_id: i64,
    workflow_id: i64,
    cron_expression: String,
    timezone: String,
    overlap_policy: String,
}

/// Claims due active schedules via PostgreSQL `FOR UPDATE SKIP LOCKED`, advances
/// `next_run_at` atomically, enforces `overlap_policy`, and dispatches executions.
pub async fn dispatch_due_schedules(now_secs: i64) -> laravel::Result<u64> {
    let now_ts = laravel::time::Timestamp::from_second(now_secs)
        .map_err(|e| laravel::Error::msg(format!("invalid timestamp: {e}")))?;
    let claimed: Vec<DueScheduleRow> = db::transaction(async move |tx| {
        let rows: Vec<DueScheduleRow> = db::query!(
            tx,
            "SELECT id, organization_id, workflow_id, cron_expression, timezone, overlap_policy
             FROM workflow_schedules
             WHERE is_active = TRUE AND next_run_at <= {now_ts}
             ORDER BY next_run_at ASC
             LIMIT 50
             FOR UPDATE SKIP LOCKED"
        )
        .select_as::<DueScheduleRow>()
        .await?;

        for row in &rows {
            let next_run = compute_next_run(&row.cron_expression, &row.timezone, now_secs)
                .unwrap_or(now_secs + 60);
            let next_ts = laravel::time::Timestamp::from_second(next_run).unwrap_or(now_ts);
            let sched_id = row.id;
            db::query!(
                tx,
                "UPDATE workflow_schedules
                 SET last_run_at = {now_ts}, next_run_at = {next_ts}, updated_at = {now_ts}
                 WHERE id = {sched_id}"
            )
            .update()
            .await?;
        }

        Ok(rows)
    })
    .await?;

    let mut dispatched = 0u64;
    for sched in claimed {
        if sched.overlap_policy == "skip" {
            let org_id = sched.organization_id;
            let wf_id = sched.workflow_id;
            let active_row = db::query!(
                "SELECT COUNT(*)::bigint AS cnt
                 FROM workflow_executions
                 WHERE organization_id = {org_id}
                   AND workflow_id = {wf_id}
                   AND status IN ('queued', 'running', 'waiting', 'retrying')"
            )
            .select_one()
            .await?;
            let active_count: i64 = active_row
                .and_then(|r| r.try_get::<i64>("cnt").ok())
                .unwrap_or(0);
            if active_count > 0 {
                continue;
            }
        }

        let payload = json!({
            "schedule": {
                "schedule_id": sched.id,
                "cron_expression": sched.cron_expression,
                "timezone": sched.timezone,
                "triggered_at": now_secs,
            }
        });

        if let ExecuteOutcome::Started(_) = execute_workflow_with_trigger(
            sched.organization_id,
            sched.workflow_id,
            None,
            "schedule",
            payload,
            0,
        )
        .await?
        {
            dispatched += 1;
        }
    }

    Ok(dispatched)
}

// ---------------------------------------------------------------------------
// 3. Domain Event Triggers (strictly tenant-scoped)
// ---------------------------------------------------------------------------

pub async fn subscribe_domain_event(
    organization_id: i64,
    workflow_id: i64,
    actor_user_id: i64,
    event_name: &str,
) -> laravel::Result<Option<DomainEventSubscription>> {
    let exists = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(organization_id),
    )
    .await?
    .is_some();
    if !exists {
        return Ok(None);
    }

    let trimmed = event_name.trim().to_string();
    let now_secs = laravel::now().timestamp();
    let row = db::query!(
        "INSERT INTO domain_event_subscriptions (organization_id, workflow_id, event_name, is_active, created_at, updated_at)
         VALUES ({organization_id}, {workflow_id}, {trimmed}, TRUE, {now_secs}, {now_secs})
         ON CONFLICT (organization_id, workflow_id, event_name)
         DO UPDATE SET is_active = TRUE, updated_at = {now_secs}
         RETURNING id"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::Error::msg("failed to upsert domain event subscription"))?;

    let id: i64 = row.try_get("id")?;
    let sub = DomainEventSubscription::find(id)
        .await?
        .ok_or_else(|| laravel::Error::msg("subscription missing"))?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "domain_event.subscribed",
        "domain_event_subscription",
        Some(sub.id),
        Some(json!({
            "workflow_id": workflow_id,
            "event_name": sub.event_name,
        })),
    )
    .await?;

    Ok(Some(sub))
}

pub async fn dispatch_domain_event(
    organization_id: i64,
    event_name: &str,
    payload: Value,
) -> laravel::Result<Vec<WorkflowExecution>> {
    let subs = DomainEventSubscription::query()
        .filter(
            DomainEventSubscription::organization_id.eq(organization_id)
                & DomainEventSubscription::event_name.eq(event_name)
                & DomainEventSubscription::is_active.eq(true),
        )
        .order_by(DomainEventSubscription::id.asc())
        .get()
        .await?;

    let mut executions = Vec::new();
    for sub in subs {
        let input = json!({
            "event": {
                "name": event_name,
                "organization_id": organization_id,
            },
            "payload": payload,
        });
        if let ExecuteOutcome::Started(exec) =
            execute_workflow_with_trigger(organization_id, sub.workflow_id, None, "event", input, 0)
                .await?
        {
            executions.push(*exec);
        }
    }

    Ok(executions)
}

// ---------------------------------------------------------------------------
// 4. Durable Human Approvals (`laravel::workflow::resume`)
// ---------------------------------------------------------------------------

pub async fn create_human_approval(
    organization_id: i64,
    execution_id: i64,
    node_id: &str,
    wait_token: &str,
    prompt: &str,
) -> laravel::Result<HumanApproval> {
    let now_secs = laravel::now().timestamp();
    let row = db::query!(
        "INSERT INTO human_approvals (organization_id, execution_id, node_id, wait_token, prompt, status, created_at, updated_at)
         VALUES ({organization_id}, {execution_id}, {node_id}, {wait_token}, {prompt}, 'pending', {now_secs}, {now_secs})
         ON CONFLICT (wait_token)
         DO UPDATE SET prompt = {prompt}, updated_at = {now_secs}
         RETURNING id"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::Error::msg("failed to upsert human approval"))?;

    let id: i64 = row.try_get("id")?;
    HumanApproval::find(id)
        .await?
        .ok_or_else(|| laravel::Error::msg("human approval missing"))
}

pub enum ApprovalDecisionOutcome {
    NotFound,
    AlreadyDecided,
    Decided(Box<HumanApproval>),
}

pub async fn decide_human_approval(
    organization_id: i64,
    approval_id: i64,
    actor_user_id: i64,
    approved: bool,
    note: Option<&str>,
) -> laravel::Result<ApprovalDecisionOutcome> {
    let Some(existing) = HumanApproval::first_where(
        HumanApproval::id.eq(approval_id) & HumanApproval::organization_id.eq(organization_id),
    )
    .await?
    else {
        return Ok(ApprovalDecisionOutcome::NotFound);
    };

    if existing.status != "pending" {
        return Ok(ApprovalDecisionOutcome::AlreadyDecided);
    }

    let next_status = if approved { "approved" } else { "rejected" };
    let now_secs = laravel::now().timestamp();
    let note_owned = note.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

    let updated = db::query!(
        "UPDATE human_approvals
         SET status = {next_status}, decided_by_user_id = {actor_user_id},
             decision_note = {note_owned}, decided_at = {now_secs}, updated_at = {now_secs}
         WHERE id = {approval_id} AND organization_id = {organization_id} AND status = 'pending'"
    )
    .update()
    .await?;

    if updated == 0 {
        return Ok(ApprovalDecisionOutcome::AlreadyDecided);
    }

    workflow::resume(
        &existing.wait_token,
        ApprovalDecision {
            approved,
            decided_by_user_id: actor_user_id,
            note: note_owned.clone(),
        },
    )
    .await?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        if approved {
            "approval.approved"
        } else {
            "approval.rejected"
        },
        "human_approval",
        Some(approval_id),
        Some(json!({
            "execution_id": existing.execution_id,
            "node_id": existing.node_id,
            "note": note_owned,
        })),
    )
    .await?;

    let refreshed = HumanApproval::find(approval_id).await?.unwrap_or(existing);
    Ok(ApprovalDecisionOutcome::Decided(Box::new(refreshed)))
}
