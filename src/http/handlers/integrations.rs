use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::automation::runtime::NodeRegistry;
use crate::automation::sdk::registered_extension_names;
use crate::models::{Credential, User};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;
use crate::support::vault;

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsRead)?;

    let credentials = Credential::query()
        .filter(
            Credential::organization_id.eq(ctx.organization.id) & Credential::revoked_at.is_null(),
        )
        .order_by(Credential::name.asc())
        .get()
        .await?;

    let credential_summaries: Vec<serde_json::Value> = credentials
        .iter()
        .map(vault::summarize_credential)
        .collect();
    let catalog = NodeRegistry::with_builtin_nodes().catalog();
    let extensions = registered_extension_names();

    Ok(inertia::render(
        "Integrations/Index",
        props! {
            "nodeCatalog" => catalog,
            "extensions" => extensions,
            "credentials" => credential_summaries,
            "canManageCredentials" => ctx.allows(Permission::CredentialsCreate),
        },
    ))
}
