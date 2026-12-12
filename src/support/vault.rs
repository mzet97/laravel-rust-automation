//! Encrypted Credential Vault foundation (SEC-104).
//!
//! Secrets are encrypted at rest with `laravel::crypt::encrypt_string` (authenticated
//! AES-256 + MAC via `APP_KEY`, supporting graceful rotation via `APP_PREVIOUS_KEYS`),
//! tagged with `key_version`, strictly tenant-scoped, and never returned decrypted to
//! browser/Inertia responses.

use std::fmt;

use laravel::crypt;
use laravel::db;
use laravel::model::create;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::models::{Credential, CredentialVersion};

pub const CURRENT_KEY_VERSION: &str = "v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialType {
    ApiKey,
    BasicAuth,
    BearerToken,
    Oauth2,
    Database,
    CustomSecret,
}

impl CredentialType {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "api_key" => Some(Self::ApiKey),
            "basic_auth" => Some(Self::BasicAuth),
            "bearer_token" => Some(Self::BearerToken),
            "oauth2" => Some(Self::Oauth2),
            "database" => Some(Self::Database),
            "custom_secret" => Some(Self::CustomSecret),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ApiKey => "api_key",
            Self::BasicAuth => "basic_auth",
            Self::BearerToken => "bearer_token",
            Self::Oauth2 => "oauth2",
            Self::Database => "database",
            Self::CustomSecret => "custom_secret",
        }
    }
}

/// Wrapper for decrypted secret material that always prints `[REDACTED]` in `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct VaultSecret(String);

impl VaultSecret {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for VaultSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

pub async fn create_credential(
    organization_id: i64,
    actor_user_id: i64,
    name: &str,
    credential_type: CredentialType,
    plaintext_secret: &str,
) -> laravel::Result<Credential> {
    let encrypted = crypt::encrypt_string(plaintext_secret)?;
    let now = laravel::now().timestamp();
    let credential_type_str = credential_type.as_str().to_string();
    let name_owned = name.trim().to_string();

    let credential = db::transaction(async move |tx| {
        let credential = create!(Credential {
            organization_id: organization_id,
            name: name_owned,
            credential_type: credential_type_str,
            current_version: 1,
            created_by_user_id: actor_user_id,
        })
        .await?;

        let cred_id = credential.id;
        let key_ver = CURRENT_KEY_VERSION;
        db::query!(
            tx,
            "INSERT INTO credential_versions (organization_id, credential_id, version, key_version, encrypted_payload, created_by_user_id, created_at)
             VALUES ({organization_id}, {cred_id}, 1, {key_ver}, {encrypted}, {actor_user_id}, {now})"
        )
        .insert()
        .await?;

        Ok(credential)
    })
    .await?;

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "credential.created",
        "credential",
        Some(credential.id),
        Some(json!({
            "name": credential.name,
            "credential_type": credential.credential_type,
            "version": 1,
        })),
    )
    .await?;

    Ok(credential)
}

pub async fn rotate_credential(
    organization_id: i64,
    credential_id: i64,
    actor_user_id: i64,
    new_plaintext_secret: &str,
) -> laravel::Result<Option<Credential>> {
    let encrypted = crypt::encrypt_string(new_plaintext_secret)?;
    let now = laravel::now().timestamp();

    let rotated = db::transaction(async move |tx| {
        let row = db::query!(
            tx,
            "SELECT current_version FROM credentials WHERE id = {credential_id} AND organization_id = {organization_id} AND revoked_at IS NULL FOR UPDATE"
        )
        .select_one()
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        let current_version: i32 = row.try_get("current_version")?;
        let next_version = current_version + 1;
        let key_ver = CURRENT_KEY_VERSION;

        db::query!(
            tx,
            "INSERT INTO credential_versions (organization_id, credential_id, version, key_version, encrypted_payload, created_by_user_id, created_at)
             VALUES ({organization_id}, {credential_id}, {next_version}, {key_ver}, {encrypted}, {actor_user_id}, {now})"
        )
        .insert()
        .await?;

        db::query!(
            tx,
            "UPDATE credentials SET current_version = {next_version}, updated_at = {now} WHERE id = {credential_id} AND organization_id = {organization_id}"
        )
        .update()
        .await?;

        let updated = Credential::first_where(
            Credential::id.eq(credential_id) & Credential::organization_id.eq(organization_id),
        )
        .await?;

        Ok(updated)
    })
    .await?;

    if let Some(ref cred) = rotated {
        crate::actions::audit::record(
            Some(actor_user_id),
            Some(organization_id),
            "credential.rotated",
            "credential",
            Some(cred.id),
            Some(json!({
                "name": cred.name,
                "version": cred.current_version,
            })),
        )
        .await?;
    }

    Ok(rotated)
}

pub async fn revoke_credential(
    organization_id: i64,
    credential_id: i64,
    actor_user_id: i64,
) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();
    let updated = db::query!(
        "UPDATE credentials SET revoked_at = {now}, updated_at = {now}
         WHERE id = {credential_id} AND organization_id = {organization_id} AND revoked_at IS NULL"
    )
    .update()
    .await?;

    if updated == 0 {
        return Ok(false);
    }

    crate::actions::audit::record(
        Some(actor_user_id),
        Some(organization_id),
        "credential.revoked",
        "credential",
        Some(credential_id),
        None,
    )
    .await?;

    Ok(true)
}

/// Decrypts the active version of a credential strictly within `organization_id`.
/// Intended for internal backend execution/nodes only — never serialize to HTTP responses.
pub async fn decrypt_for_organization(
    organization_id: i64,
    credential_id: i64,
) -> laravel::Result<Option<VaultSecret>> {
    let Some(cred) = Credential::first_where(
        Credential::id.eq(credential_id) & Credential::organization_id.eq(organization_id),
    )
    .await?
    else {
        return Ok(None);
    };

    if cred.revoked_at.is_some() {
        return Ok(None);
    }

    let Some(version) = CredentialVersion::first_where(
        CredentialVersion::credential_id.eq(cred.id)
            & CredentialVersion::organization_id.eq(organization_id)
            & CredentialVersion::version.eq(cred.current_version),
    )
    .await?
    else {
        return Ok(None);
    };

    let plaintext = crypt::decrypt_string(&version.encrypted_payload)?;
    Ok(Some(VaultSecret::new(plaintext)))
}

/// Safe public summary of a credential — never contains encrypted or decrypted secrets.
pub fn summarize_credential(cred: &Credential) -> Value {
    json!({
        "id": cred.id,
        "name": cred.name,
        "credential_type": cred.credential_type,
        "current_version": cred.current_version,
        "revoked_at": cred.revoked_at,
        "created_at": cred.created_at,
        "updated_at": cred.updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_secret_debug_is_always_redacted() {
        let secret = VaultSecret::new("sk_live_super_secret_12345".into());
        assert_eq!(format!("{secret:?}"), "[REDACTED]");
        assert_eq!(secret.expose(), "sk_live_super_secret_12345");
    }

    #[test]
    fn unknown_credential_type_fails_closed() {
        assert_eq!(CredentialType::parse("magic_backdoor"), None);
        assert_eq!(
            CredentialType::parse("api_key"),
            Some(CredentialType::ApiKey)
        );
    }
}
