use laravel::prelude::*;

use crate::actions::tenancy::MemberMutationError;
use crate::models::User;
use crate::support::authorization::{Permission, Role};
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateMemberRoleInput {
    #[validate(required, max_length(32))]
    pub role: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(member_id): Params<i64>,
    Valid(form): Valid<UpdateMemberRoleInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::MembersManage)?;

    let Some(new_role) = Role::parse(&form.role) else {
        laravel::validation::invalid!(role => "Unsupported organization role.");
    };

    if new_role == Role::Owner && ctx.role != Role::Owner {
        laravel::abort!(403, "Only organization owners can assign the owner role.");
    }

    match crate::actions::tenancy::update_member_role(
        ctx.organization.id,
        user.id,
        member_id,
        new_role,
    )
    .await?
    {
        Ok(()) => Ok(Redirect::to("/organizations").with("status", "Member role updated.")),
        Err(MemberMutationError::NotFound) => laravel::abort!(404),
        Err(MemberMutationError::LastOwner) => {
            laravel::validation::invalid!(role => "An organization must retain at least one owner.");
        }
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(member_id): Params<i64>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::MembersManage)?;

    match crate::actions::tenancy::remove_member(ctx.organization.id, user.id, member_id).await? {
        Ok(()) => Ok(Redirect::to("/organizations").with("status", "Member removed.")),
        Err(MemberMutationError::NotFound) => laravel::abort!(404),
        Err(MemberMutationError::LastOwner) => {
            laravel::abort!(422, "Cannot remove the last owner of an organization.");
        }
    }
}
