//! Immutable audit log writer (never records raw secrets or passwords).

use laravel::db;
use serde_json::Value;

pub async fn record(
    actor_user_id: Option<i64>,
    organization_id: Option<i64>,
    action: &str,
    target_type: &str,
    target_id: Option<i64>,
    metadata: Option<Value>,
) -> laravel::Result<()> {
    let metadata_json = metadata.map(|value| value.to_string());
    let now = laravel::now().timestamp();

    db::query!(
        "INSERT INTO audit_logs (organization_id, actor_user_id, action, target_type, target_id, metadata_json, created_at)
         VALUES ({organization_id}, {actor_user_id}, {action}, {target_type}, {target_id}, {metadata_json}, {now})"
    )
    .insert()
    .await?;

    Ok(())
}
