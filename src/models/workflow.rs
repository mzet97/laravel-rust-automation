use laravel::model::model;
use laravel::time::Timestamp;
use laravel::workflow::RunId;

#[model]
pub struct Workflow {
    pub id: i64,
    pub organization_id: i64,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub status: String,
    pub draft_definition_json: String,
    pub published_version_id: Option<i64>,
    pub created_by_user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "workflow_versions")]
pub struct WorkflowVersion {
    pub id: i64,
    pub organization_id: i64,
    pub workflow_id: i64,
    pub version_number: i32,
    #[default]
    pub schema_version: i32,
    pub definition_json: String,
    pub definition_sha256: String,
    pub published_by_user_id: i64,
    pub created_at: Timestamp,
}

#[model(table = "workflow_executions")]
pub struct WorkflowExecution {
    pub id: i64,
    pub organization_id: i64,
    pub workflow_id: i64,
    pub workflow_version_id: i64,
    pub workflow_run_id: Option<RunId>,
    #[default]
    pub trigger_kind: String,
    #[default]
    pub status: String,
    pub triggered_by_user_id: Option<i64>,
    pub input_json: String,
    pub output_json: Option<String>,
    pub error_message: Option<String>,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "node_executions")]
pub struct NodeExecution {
    pub id: i64,
    pub organization_id: i64,
    pub execution_id: i64,
    pub node_id: String,
    pub node_type: String,
    pub step_key: String,
    #[default]
    pub status: String,
    #[default]
    pub attempts: i32,
    pub output_port: Option<String>,
    pub input_json: Option<String>,
    pub output_json: Option<String>,
    pub error_message: Option<String>,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
