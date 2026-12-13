use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "webhook_endpoints")]
pub struct WebhookEndpoint {
    pub id: i64,
    pub organization_id: i64,
    pub workflow_id: i64,
    pub path_token: String,
    #[default]
    pub environment: String,
    #[serde(skip)]
    pub hmac_secret_encrypted: String,
    #[default]
    pub require_signature: bool,
    #[default]
    pub response_mode: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "workflow_schedules")]
pub struct WorkflowSchedule {
    pub id: i64,
    pub organization_id: i64,
    pub workflow_id: i64,
    pub cron_expression: String,
    #[default]
    pub timezone: String,
    #[default]
    pub overlap_policy: String,
    #[default]
    pub is_active: bool,
    pub last_run_at: Option<Timestamp>,
    pub next_run_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "domain_event_subscriptions")]
pub struct DomainEventSubscription {
    pub id: i64,
    pub organization_id: i64,
    pub workflow_id: i64,
    pub event_name: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "human_approvals")]
pub struct HumanApproval {
    pub id: i64,
    pub organization_id: i64,
    pub execution_id: i64,
    pub node_id: String,
    pub wait_token: String,
    pub prompt: String,
    #[default]
    pub status: String,
    pub decided_by_user_id: Option<i64>,
    pub decision_note: Option<String>,
    pub decided_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
