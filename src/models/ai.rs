use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "ai_usage_logs")]
pub struct AiUsageLog {
    pub id: i64,
    pub organization_id: i64,
    pub workflow_id: Option<i64>,
    pub execution_id: Option<i64>,
    pub provider: String,
    pub model: String,
    #[default]
    pub prompt_tokens: i64,
    #[default]
    pub completion_tokens: i64,
    #[default]
    pub total_tokens: i64,
    #[default]
    pub cost_micro_cents: i64,
    #[default]
    pub currency: String,
    pub created_at: Timestamp,
}

#[model(table = "agent_memory_entries")]
pub struct AgentMemoryEntry {
    pub id: i64,
    pub organization_id: i64,
    pub namespace: String,
    pub entry_key: String,
    pub content_text: String,
    #[default]
    pub metadata_json: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
