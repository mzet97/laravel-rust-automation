use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "audit_logs")]
pub struct AuditLog {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub actor_user_id: Option<i64>,
    pub action: String,
    pub target_type: String,
    pub target_id: Option<i64>,
    pub metadata_json: Option<String>,
    pub created_at: Timestamp,
}
