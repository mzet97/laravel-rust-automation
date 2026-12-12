//! M1 Credential Vault Verification (AC-105, SEC-104).

use app::models::{Credential, CredentialVersion, User};
use app::support::vault;
use laravel::model::create;
use laravel::testing::prelude::*;

fn mfa_session(org_id: i64) -> serde_json::Value {
    json!({
        "mfa": { "verified": true },
        "tenancy": { "active_organization_id": org_id },
    })
}

#[laravel::test]
async fn credential_vault_encrypts_at_rest_rotates_and_never_leaks_secrets(
    app: Application,
) -> laravel::Result<()> {
    let owner = create!(User {
        name: "Vault Owner",
        email: "vault@automation.local",
        email_verified_at: laravel::now(),
        password: "StrongPassw0rd!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    let org = app::actions::tenancy::ensure_initial_organization(&owner).await?;

    let other_user = create!(User {
        name: "Other",
        email: "other@automation.local",
        email_verified_at: laravel::now(),
        password: "StrongPassw0rd!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    let other_org = app::actions::tenancy::ensure_initial_organization(&other_user).await?;

    let secret_v1 = "sk_live_never_leak_v1_secret";
    let secret_v2 = "sk_live_never_leak_v2_rotated";

    app.post("/credentials")
        .acting_as(&owner)
        .with_session(mfa_session(org.id))
        .form([
            ("name", "Stripe Billing Key"),
            ("credential_type", "api_key"),
            ("secret", secret_v1),
        ])
        .await
        .assert_redirect_to("/credentials");

    let cred = Credential::first_where(
        Credential::organization_id.eq(org.id) & Credential::name.eq("Stripe Billing Key"),
    )
    .await?
    .expect("credential must exist");
    assert_eq!(cred.current_version, 1);

    // Encrypted payload at rest MUST NOT equal or contain plaintext.
    let v1_row = CredentialVersion::first_where(
        CredentialVersion::credential_id.eq(cred.id) & CredentialVersion::version.eq(1),
    )
    .await?
    .expect("v1 row must exist");
    assert!(!v1_row.encrypted_payload.contains(secret_v1));

    // Internal decryption succeeds for owning org and returns None for other org.
    let decrypted = vault::decrypt_for_organization(org.id, cred.id)
        .await?
        .expect("owning org decrypts");
    assert_eq!(decrypted.expose(), secret_v1);
    assert_eq!(format!("{decrypted:?}"), "[REDACTED]");
    assert!(
        vault::decrypt_for_organization(other_org.id, cred.id)
            .await?
            .is_none()
    );

    // Rotate secret -> version 2.
    app.post(format!("/credentials/{}/rotations", cred.id))
        .acting_as(&owner)
        .with_session(mfa_session(org.id))
        .form([("secret", secret_v2)])
        .await
        .assert_redirect_to("/credentials");

    let rotated_secret = vault::decrypt_for_organization(org.id, cred.id)
        .await?
        .expect("rotated secret decrypts");
    assert_eq!(rotated_secret.expose(), secret_v2);

    // HTTP pages and audit logs must NEVER contain plaintext secrets.
    let creds_response = app
        .get("/credentials")
        .acting_as(&owner)
        .with_session(mfa_session(org.id))
        .await;
    creds_response.assert_ok();
    assert_eq!(
        creds_response.header("cache-control"),
        Some("no-store, private")
    );
    let creds_body = creds_response.text();
    assert!(creds_body.contains("Stripe Billing Key"));
    assert!(!creds_body.contains(secret_v1));
    assert!(!creds_body.contains(secret_v2));

    let audit_response = app
        .get("/audit-logs")
        .acting_as(&owner)
        .with_session(mfa_session(org.id))
        .await;
    audit_response.assert_ok();
    let audit_body = audit_response.text();
    assert!(audit_body.contains("credential.created"));
    assert!(audit_body.contains("credential.rotated"));
    assert!(!audit_body.contains(secret_v1));
    assert!(!audit_body.contains(secret_v2));

    // Revoking disables future decryption.
    app.delete(format!("/credentials/{}", cred.id))
        .acting_as(&owner)
        .with_session(mfa_session(org.id))
        .await
        .assert_redirect_to("/credentials");
    assert!(
        vault::decrypt_for_organization(org.id, cred.id)
            .await?
            .is_none()
    );

    Ok(())
}
