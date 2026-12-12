use laravel::prelude::*;

use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;
use crate::support::vault;

#[laravel::input]
#[validate(authenticated)]
pub struct RotateCredentialInput {
    #[validate(required, max_length(16384))]
    pub secret: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(credential_id): Params<i64>,
    Valid(form): Valid<RotateCredentialInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::CredentialsRotate)?;

    let rotated =
        vault::rotate_credential(ctx.organization.id, credential_id, user.id, &form.secret).await?;

    if rotated.is_none() {
        laravel::abort!(404);
    }

    Ok(Redirect::to("/credentials").with("status", "Credential rotated to a new version."))
}
