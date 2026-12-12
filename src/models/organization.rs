use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Organization {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub created_by_user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "organization_members")]
pub struct OrganizationMember {
    pub id: i64,
    pub organization_id: i64,
    pub user_id: i64,
    pub role: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "organization_invitations")]
pub struct OrganizationInvitation {
    pub id: i64,
    pub organization_id: i64,
    pub email: String,
    pub role: String,
    #[serde(skip)]
    pub token_hash: String,
    pub invited_by_user_id: i64,
    pub expires_at: Timestamp,
    pub accepted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OrganizationInvitation {
    pub fn is_expired(&self) -> bool {
        self.expires_at <= laravel::now().timestamp()
    }
}
