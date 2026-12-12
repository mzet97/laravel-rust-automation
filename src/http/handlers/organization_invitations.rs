use laravel::prelude::*;

use crate::models::User;
use crate::support::authorization::{Permission, Role};
use crate::support::tenancy::{ACTIVE_ORGANIZATION_KEY, TenantContext};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateInvitationInput {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, max_length(32))]
    pub role: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AcceptInvitationInput {
    #[validate(required, max_length(128))]
    pub token: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<CreateInvitationInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::MembersManage)?;

    let Some(role) = Role::parse(&form.role) else {
        laravel::validation::invalid!(role => "Unsupported organization role.");
    };

    if role == Role::Owner && ctx.role != Role::Owner {
        laravel::abort!(403, "Only organization owners can invite another owner.");
    }

    let (_invitation, raw_token) =
        crate::actions::tenancy::create_invitation(ctx.organization.id, user.id, &form.email, role)
            .await?;

    Ok(Redirect::to("/organizations")
        .with("status", "Invitation created.")
        .with("invitation_token", raw_token))
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<AcceptInvitationInput>,
) -> laravel::Result<Redirect> {
    let Some((org, _role)) = crate::actions::tenancy::accept_invitation(&user, &form.token).await?
    else {
        laravel::abort!(404);
    };

    session.put(ACTIVE_ORGANIZATION_KEY, org.id);

    Ok(Redirect::to("/organizations").with("status", "Joined organization."))
}
