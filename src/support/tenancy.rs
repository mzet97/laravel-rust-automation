//! Fail-closed tenant resolution (`TenantContext`) for multi-tenant isolation (ADR-004).
//!
//! Never trusts a client-supplied `organization_id` alone: every resolution checks
//! persisted `organization_members` membership and attaches `organization_id` to
//! `laravel::context` for logging and downstream async/workflow propagation.

use laravel::context;
use laravel::prelude::*;

use crate::models::{Organization, OrganizationMember, User};
use crate::support::authorization::{Permission, Role};

pub const ACTIVE_ORGANIZATION_KEY: &str = "tenancy.active_organization_id";

#[derive(Debug, Clone)]
pub struct TenantContext {
    pub organization: Organization,
    pub role: Role,
}

impl TenantContext {
    pub async fn for_user(user: &User, organization_id: i64) -> laravel::Result<Option<Self>> {
        let membership = OrganizationMember::first_where(
            OrganizationMember::organization_id.eq(organization_id)
                & OrganizationMember::user_id.eq(user.id),
        )
        .await?;

        let Some(membership) = membership else {
            return Ok(None);
        };

        let Some(role) = Role::parse(&membership.role) else {
            return Ok(None);
        };

        let Some(organization) = Organization::find(organization_id).await? else {
            return Ok(None);
        };

        context::add("organization_id", organization.id);

        Ok(Some(Self { organization, role }))
    }

    pub async fn initial_for_user(user: &User) -> laravel::Result<Self> {
        let organization = crate::actions::tenancy::ensure_initial_organization(user).await?;
        let membership = OrganizationMember::first_where(
            OrganizationMember::organization_id.eq(organization.id)
                & OrganizationMember::user_id.eq(user.id),
        )
        .await?;

        let role = membership
            .and_then(|m| Role::parse(&m.role))
            .unwrap_or(Role::Viewer);

        context::add("organization_id", organization.id);

        Ok(Self { organization, role })
    }

    pub async fn from_session(user: &User, session: &Session) -> laravel::Result<Self> {
        let selected: Option<i64> = session.get(ACTIVE_ORGANIZATION_KEY);
        if let Some(org_id) = selected
            && let Some(ctx) = Self::for_user(user, org_id).await?
        {
            return Ok(ctx);
        }

        Self::initial_for_user(user).await
    }

    /// Fail-closed tenant resolution for write operations: if the session selected an
    /// organization whose membership was revoked, abort with 403 rather than silently
    /// writing into a different organization.
    pub async fn from_session_for_write(user: &User, session: &Session) -> laravel::Result<Self> {
        let selected: Option<i64> = session.get(ACTIVE_ORGANIZATION_KEY);
        if let Some(org_id) = selected {
            return match Self::for_user(user, org_id).await? {
                Some(ctx) => Ok(ctx),
                None => laravel::abort!(403, "You no longer belong to the active organization."),
            };
        }

        Self::initial_for_user(user).await
    }

    pub fn allows(&self, permission: Permission) -> bool {
        self.role.grants(permission)
    }

    pub fn authorize(&self, permission: Permission) -> laravel::Result<()> {
        if !self.allows(permission) {
            laravel::abort!(403, "Insufficient organization permissions.");
        }

        Ok(())
    }
}
