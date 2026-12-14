//! Feature tests verifying all Inertia UI pages (`/approvals`, `/integrations`, `/settings`,
//! `/admin/health`, `/docs`, and `/workflows/{id}` with trigger props), JSON compatibility,
//! and strict RBAC enforcement.

use app::actions::tenancy::ensure_initial_organization;
use app::actions::workflows::create_workflow;
use app::models::{OrganizationMember, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_user_with_org(name: &str, email: &str) -> laravel::Result<(User, i64)> {
    let user = create!(User {
        name: name,
        email: email,
        email_verified_at: laravel::now(),
        password: "StrongPassw0rd!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    let org = ensure_initial_organization(&user).await?;
    Ok((user, org.id))
}

fn mfa_session(org_id: i64) -> serde_json::Value {
    json!({
        "mfa": { "verified": true },
        "tenancy": { "active_organization_id": org_id },
    })
}

#[laravel::test]
async fn all_platform_inertia_pages_render_and_enforce_rbac(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = create_user_with_org("UI Owner", "ui-owner@test.local").await?;
    let wf = create_workflow(org_id, owner.id, "UI Triggers Test", None, None).await?;

    let workflow_path = format!("/workflows/{}", wf.id);
    for path in [
        "/approvals",
        "/integrations",
        "/settings",
        "/admin/health",
        "/docs",
        workflow_path.as_str(),
    ] {
        app.get(path)
            .acting_as(&owner)
            .with_session(mfa_session(org_id))
            .await
            .assert_ok();
    }

    // JSON callers to `/approvals` still receive structured JSON
    let json_resp = app
        .get("/approvals")
        .acting_as(&owner)
        .with_session(mfa_session(org_id))
        .header("Accept", "application/json")
        .await;
    json_resp.assert_ok();
    let body: serde_json::Value = serde_json::from_str(&json_resp.text())?;
    assert!(body["data"].is_array());

    // Viewer role must be denied access to `/admin/health` (requires `audit.read`)
    let viewer = create!(User {
        name: "UI Viewer",
        email: "ui-viewer@test.local",
        email_verified_at: laravel::now(),
        password: "StrongPassw0rd!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    create!(OrganizationMember {
        organization_id: org_id,
        user_id: viewer.id,
        role: "viewer".to_string(),
    })
    .await?;

    app.get("/admin/health")
        .acting_as(&viewer)
        .with_session(mfa_session(org_id))
        .await
        .assert_forbidden();

    Ok(())
}
