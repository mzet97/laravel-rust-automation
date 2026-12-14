use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::automation::security::ssrf::allowlist_from_env;
use crate::models::User;
use crate::support::rls::{TENANT_RLS_TABLE_COUNT, count_rls_protected_tables};
use crate::support::tenancy::TenantContext;

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let _ctx = TenantContext::from_session(&user, &session).await?;
    let rls_count = count_rls_protected_tables().await.unwrap_or(0);
    let allowlist_entries = allowlist_from_env().len();

    Ok(inertia::render(
        "Settings/Index",
        props! {
            "profile" => json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "locale": user.locale,
                "mfa_enabled": user.mfa_enabled,
                "email_verified": user.email_verified_at.is_some(),
            }),
            "security" => json!({
                "rls_forced_tables": rls_count,
                "rls_expected_tables": TENANT_RLS_TABLE_COUNT,
                "ssrf_allowlist_entries": allowlist_entries,
                "ssrf_default_policy": "DENY private, loopback, link-local, and cloud metadata IPs",
            }),
        },
    ))
}
