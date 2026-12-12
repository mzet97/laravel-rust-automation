use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Credential {
    pub id: i64,
    pub organization_id: i64,
    pub name: String,
    pub credential_type: String,
    #[default]
    pub current_version: i32,
    pub created_by_user_id: i64,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "credential_versions")]
pub struct CredentialVersion {
    pub id: i64,
    pub organization_id: i64,
    pub credential_id: i64,
    pub version: i32,
    #[default]
    pub key_version: String,
    #[serde(skip)]
    pub encrypted_payload: String,
    pub created_by_user_id: i64,
    pub created_at: Timestamp,
}
