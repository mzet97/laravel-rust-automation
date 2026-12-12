use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Credential, User};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;
use crate::support::vault::{self, CredentialType};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreCredentialInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, max_length(64))]
    pub credential_type: String,
    #[validate(required, max_length(16384))]
    pub secret: String,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    let credentials = Credential::query()
        .filter(Credential::organization_id.eq(ctx.organization.id))
        .order_by(Credential::id.desc())
        .get()
        .await?;

    let summaries: Vec<serde_json::Value> = credentials
        .iter()
        .map(vault::summarize_credential)
        .collect();

    Ok(inertia::render(
        "Credentials/Index",
        props! {
            "credentials" => summaries,
            "canCreate" => ctx.allows(Permission::CredentialsCreate),
            "canRotate" => ctx.allows(Permission::CredentialsRotate),
            "canDelete" => ctx.allows(Permission::CredentialsDelete),
        },
    )
    .with_header("cache-control", "no-store, private"))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<StoreCredentialInput>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::CredentialsCreate)?;

    let Some(cred_type) = CredentialType::parse(&form.credential_type) else {
        laravel::validation::invalid!(credential_type => "Unsupported credential type.");
    };

    vault::create_credential(
        ctx.organization.id,
        user.id,
        &form.name,
        cred_type,
        &form.secret,
    )
    .await?;

    Ok(Redirect::to("/credentials").with("status", "Credential stored securely."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(credential_id): Params<i64>,
) -> laravel::Result<Redirect> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::CredentialsDelete)?;

    let revoked = vault::revoke_credential(ctx.organization.id, credential_id, user.id).await?;
    if !revoked {
        laravel::abort!(404);
    }

    Ok(Redirect::to("/credentials").with("status", "Credential revoked."))
}
