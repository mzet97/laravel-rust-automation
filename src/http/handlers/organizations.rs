use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{OrganizationInvitation, User};
use crate::support::authorization::Permission;
use crate::support::tenancy::{ACTIVE_ORGANIZATION_KEY, TenantContext};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateOrganizationInput {
    #[validate(required, max_length(120))]
    pub name: String,
}

#[derive(Debug, db::FromRow, serde::Serialize)]
struct MemberRow {
    id: i64,
    user_id: i64,
    name: String,
    email: String,
    role: String,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    let org_id = ctx.organization.id;

    let members: Vec<MemberRow> = db::query!(
        "SELECT om.id, om.user_id, u.name, u.email, om.role
         FROM organization_members om
         INNER JOIN users u ON u.id = om.user_id
         WHERE om.organization_id = {org_id}
         ORDER BY om.id ASC"
    )
    .select_as()
    .await?;

    let invitations = if ctx.allows(Permission::MembersManage) {
        OrganizationInvitation::query()
            .filter(
                OrganizationInvitation::organization_id.eq(org_id)
                    & OrganizationInvitation::accepted_at.is_null(),
            )
            .order_by(OrganizationInvitation::id.desc())
            .get()
            .await?
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Organizations/Index",
        props! {
            "organization" => json!({
                "id": ctx.organization.id,
                "name": ctx.organization.name,
                "slug": ctx.organization.slug,
                "role": ctx.role.as_str(),
            }),
            "members" => members,
            "invitations" => invitations,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<CreateOrganizationInput>,
) -> laravel::Result<Redirect> {
    let org = crate::actions::tenancy::create_organization(&user, &form.name, None).await?;
    session.put(ACTIVE_ORGANIZATION_KEY, org.id);

    Ok(Redirect::to("/organizations").with("status", "Organization created."))
}
