use laravel::prelude::*;

use crate::models::User;
use crate::support::tenancy::{ACTIVE_ORGANIZATION_KEY, TenantContext};

#[laravel::input]
#[validate(authenticated)]
pub struct SwitchOrganizationInput {
    #[validate(required)]
    pub organization_id: i64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<SwitchOrganizationInput>,
) -> laravel::Result<Redirect> {
    let Some(ctx) = TenantContext::for_user(&user, form.organization_id).await? else {
        laravel::abort!(404);
    };

    session.put(ACTIVE_ORGANIZATION_KEY, ctx.organization.id);

    Ok(Redirect::to("/dashboard").with("status", "Switched active organization."))
}
