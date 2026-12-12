use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::mfa::MFA_VERIFIED_KEY;
use crate::models::{Organization, OrganizationMember, User};
use crate::support::tenancy::TenantContext;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let session = request.session().ok();
        let status = session.and_then(|s| s.get::<String>("status"));
        let mfa_verified = session
            .and_then(|s| s.get::<bool>(MFA_VERIFIED_KEY))
            .unwrap_or(false);
        let user: Option<User> = request.user().await?;

        let auth = user.as_ref().map(|user| {
            json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "mfa_enabled": user.mfa_enabled,
                "mfa_verified": mfa_verified,
                "locale": user.locale,
            })
        });

        let (active_tenant, permissions, organizations) = if let (Some(user), Some(session)) =
            (user.as_ref(), session)
            && mfa_verified
        {
            let ctx = TenantContext::from_session(user, session).await?;
            let memberships = OrganizationMember::query()
                .filter(OrganizationMember::user_id.eq(user.id))
                .get()
                .await?;
            let mut org_list = Vec::with_capacity(memberships.len());
            for membership in memberships {
                if let Some(org) = Organization::find(membership.organization_id).await? {
                    org_list.push(json!({
                        "id": org.id,
                        "name": org.name,
                        "slug": org.slug,
                        "role": membership.role,
                    }));
                }
            }

            (
                Some(json!({
                    "id": ctx.organization.id,
                    "name": ctx.organization.name,
                    "slug": ctx.organization.slug,
                    "role": ctx.role.as_str(),
                })),
                ctx.role.granted_permissions(),
                org_list,
            )
        } else {
            (None, Vec::new(), Vec::<Value>::new())
        };

        let locale = user
            .as_ref()
            .map(|u| u.locale.clone())
            .or_else(|| session.and_then(|s| s.get::<String>("locale")))
            .unwrap_or_else(|| "en-US".to_string());

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => status,
            auth => auth,
            active_tenant => active_tenant,
            permissions => permissions,
            organizations => organizations,
            locale => locale,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
