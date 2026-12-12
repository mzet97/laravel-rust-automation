//! M1 Mandatory Gate: Negative cross-tenant isolation, fail-closed write tenancy,
//! RBAC least-privilege enforcement, and last-owner transactional invariant.

use app::models::{Credential, OrganizationMember, User};
use app::support::authorization::Role;
use app::support::vault::{self, CredentialType};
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
    let org = app::actions::tenancy::ensure_initial_organization(&user).await?;
    Ok((user, org.id))
}

fn mfa_session(org_id: i64) -> serde_json::Value {
    json!({
        "mfa": { "verified": true },
        "tenancy": { "active_organization_id": org_id },
    })
}

#[laravel::test]
async fn cross_tenant_access_returns_404_and_never_leaks_other_tenant_data(
    app: Application,
) -> laravel::Result<()> {
    let (user_a, org_a) = create_user_with_org("Owner A", "owner-a@org-a.test").await?;
    let cred_a = vault::create_credential(
        org_a,
        user_a.id,
        "Org A Secret API Key",
        CredentialType::ApiKey,
        "secret_org_a_999",
    )
    .await?;
    let member_a = OrganizationMember::first_where(
        OrganizationMember::organization_id.eq(org_a) & OrganizationMember::user_id.eq(user_a.id),
    )
    .await?
    .expect("owner A membership");

    let (user_b, org_b) = create_user_with_org("Owner B", "owner-b@org-b.test").await?;

    // Cross-tenant org switch -> 404 (hides existence).
    app.post("/organizations/switch")
        .acting_as(&user_b)
        .with_session(mfa_session(org_b))
        .form([("organization_id", org_a.to_string())])
        .await
        .assert_not_found();

    // Cross-tenant credential rotation & revocation -> 404.
    app.post(format!("/credentials/{}/rotations", cred_a.id))
        .acting_as(&user_b)
        .with_session(mfa_session(org_b))
        .form([("secret", "hijacked")])
        .await
        .assert_not_found();

    app.delete(format!("/credentials/{}", cred_a.id))
        .acting_as(&user_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();

    // Cross-tenant member role update & removal -> 404.
    app.patch(format!("/organizations/members/{}", member_a.id))
        .acting_as(&user_b)
        .with_session(mfa_session(org_b))
        .form([("role", "viewer")])
        .await
        .assert_not_found();

    app.delete(format!("/organizations/members/{}", member_a.id))
        .acting_as(&user_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();

    // Org B's credentials and audit views must not contain Org A's credential name.
    let creds_page = app
        .get("/credentials")
        .acting_as(&user_b)
        .with_session(mfa_session(org_b))
        .await;
    creds_page.assert_ok();
    assert!(!creds_page.text().contains("Org A Secret API Key"));

    let audit_page = app
        .get("/audit-logs")
        .acting_as(&user_b)
        .with_session(mfa_session(org_b))
        .await;
    audit_page.assert_ok();
    assert!(!audit_page.text().contains("Org A Secret API Key"));

    Ok(())
}

#[laravel::test]
async fn revoked_membership_fails_closed_on_write_operations(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, org_a) = create_user_with_org("Owner A", "owner@alpha.test").await?;
    let (dev_b, org_b) = create_user_with_org("Dev B", "dev@beta.test").await?;

    let (_inv, token) =
        app::actions::tenancy::create_invitation(org_a, owner_a.id, &dev_b.email, Role::Developer)
            .await?;
    let accepted = app::actions::tenancy::accept_invitation(&dev_b, &token).await?;
    assert!(accepted.is_some());

    let dev_member = OrganizationMember::first_where(
        OrganizationMember::organization_id.eq(org_a) & OrganizationMember::user_id.eq(dev_b.id),
    )
    .await?
    .expect("dev membership in org_a");

    // Owner A revokes Dev B's membership while Dev B's session still targets org_a.
    let removed = app::actions::tenancy::remove_member(org_a, owner_a.id, dev_member.id).await?;
    assert!(removed.is_ok());

    // Write MUST fail closed with 403 and MUST NOT fall back to writing in org_b.
    app.post("/credentials")
        .acting_as(&dev_b)
        .with_session(mfa_session(org_a))
        .form([
            ("name", "Should Not Land In Org B"),
            ("credential_type", "api_key"),
            ("secret", "nope"),
        ])
        .await
        .assert_forbidden();

    let org_b_creds = Credential::query()
        .filter(Credential::organization_id.eq(org_b))
        .count()
        .await?;
    assert_eq!(org_b_creds, 0);

    Ok(())
}

#[laravel::test]
async fn rbac_enforces_roles_and_preserves_last_owner_invariant(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = create_user_with_org("Owner", "owner@rbac.test").await?;
    let owner_member = OrganizationMember::first_where(
        OrganizationMember::organization_id.eq(org_id) & OrganizationMember::user_id.eq(owner.id),
    )
    .await?
    .expect("owner membership");

    // Last owner cannot demote or delete themselves.
    app.patch(format!("/organizations/members/{}", owner_member.id))
        .acting_as(&owner)
        .with_session(mfa_session(org_id))
        .form([("role", "viewer")])
        .await
        .assert_invalid(&["role"]);

    app.delete(format!("/organizations/members/{}", owner_member.id))
        .acting_as(&owner)
        .with_session(mfa_session(org_id))
        .await
        .assert_status(422);

    let cred = vault::create_credential(
        org_id,
        owner.id,
        "Shared Integration Token",
        CredentialType::BearerToken,
        "tok_initial",
    )
    .await?;

    // Invite a Viewer and test all denied mutations & audit read.
    let (viewer, _viewer_org) = create_user_with_org("Viewer", "viewer@rbac.test").await?;
    let (_inv_v, tok_v) =
        app::actions::tenancy::create_invitation(org_id, owner.id, &viewer.email, Role::Viewer)
            .await?;
    app::actions::tenancy::accept_invitation(&viewer, &tok_v).await?;

    app.post("/credentials")
        .acting_as(&viewer)
        .with_session(mfa_session(org_id))
        .form([
            ("name", "Denied"),
            ("credential_type", "api_key"),
            ("secret", "x"),
        ])
        .await
        .assert_forbidden();
    app.post(format!("/credentials/{}/rotations", cred.id))
        .acting_as(&viewer)
        .with_session(mfa_session(org_id))
        .form([("secret", "x")])
        .await
        .assert_forbidden();
    app.delete(format!("/credentials/{}", cred.id))
        .acting_as(&viewer)
        .with_session(mfa_session(org_id))
        .await
        .assert_forbidden();
    app.post("/organizations/invitations")
        .acting_as(&viewer)
        .with_session(mfa_session(org_id))
        .form([("email", "new@rbac.test"), ("role", "viewer")])
        .await
        .assert_forbidden();
    app.get("/audit-logs")
        .acting_as(&viewer)
        .with_session(mfa_session(org_id))
        .await
        .assert_forbidden();

    // Invite a Developer: can create/rotate credentials, cannot delete credentials, invite, or read audit.
    let (dev, _dev_org) = create_user_with_org("Dev", "dev@rbac.test").await?;
    let (_inv_d, tok_d) =
        app::actions::tenancy::create_invitation(org_id, owner.id, &dev.email, Role::Developer)
            .await?;
    app::actions::tenancy::accept_invitation(&dev, &tok_d).await?;

    app.post("/credentials")
        .acting_as(&dev)
        .with_session(mfa_session(org_id))
        .form([
            ("name", "Dev API Key"),
            ("credential_type", "api_key"),
            ("secret", "dev_secret_1"),
        ])
        .await
        .assert_redirect_to("/credentials");
    app.post(format!("/credentials/{}/rotations", cred.id))
        .acting_as(&dev)
        .with_session(mfa_session(org_id))
        .form([("secret", "tok_rotated_by_dev")])
        .await
        .assert_redirect_to("/credentials");
    app.delete(format!("/credentials/{}", cred.id))
        .acting_as(&dev)
        .with_session(mfa_session(org_id))
        .await
        .assert_forbidden();
    app.post("/organizations/invitations")
        .acting_as(&dev)
        .with_session(mfa_session(org_id))
        .form([("email", "another@rbac.test"), ("role", "viewer")])
        .await
        .assert_forbidden();
    app.get("/audit-logs")
        .acting_as(&dev)
        .with_session(mfa_session(org_id))
        .await
        .assert_forbidden();

    Ok(())
}
