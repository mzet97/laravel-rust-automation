use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::automation::runtime::NodeRegistry;
use crate::models::User;
use crate::support::rls::TENANT_RLS_TABLE_COUNT;
use crate::support::tenancy::TenantContext;

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let _ctx = TenantContext::from_session(&user, &session).await?;
    let node_count = NodeRegistry::with_builtin_nodes().catalog().len();

    Ok(inertia::render(
        "Docs/Index",
        props! {
            "meta" => json!({
                "version": env!("CARGO_PKG_VERSION"),
                "node_count": node_count,
                "rls_tables": TENANT_RLS_TABLE_COUNT,
            }),
        },
    ))
}
