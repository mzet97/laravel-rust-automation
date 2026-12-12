use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::mfa as mfa_support;

pub const MFA_PENDING_USER_KEY: &str = "mfa.pending_user_id";
pub const MFA_REMEMBER_KEY: &str = "mfa.remember";
pub const MFA_VERIFIED_KEY: &str = "mfa.verified";

#[laravel::input]
#[validate(anyone)]
pub struct MfaCodeInput {
    #[validate(required, max_length(64))]
    pub code: String,
}

pub async fn setup(session: Session) -> laravel::Result<Page> {
    let mut user = pending_user(&session).await?;
    if user.mfa_enabled {
        laravel::abort!(404);
    }

    let (secret, provisioning_uri) = match user.mfa_secret_encrypted.as_deref() {
        Some(encrypted) => {
            let secret = laravel::crypt::decrypt_string(encrypted)?;
            let uri = mfa_support::totp_uri(&secret, &user.email)
                .map_err(|_| laravel::Error::msg("Could not build TOTP URI."))?;
            (secret, uri)
        }
        None => {
            let (secret, uri) = mfa_support::new_totp(&user.email)
                .map_err(|_| laravel::Error::msg("Could not create MFA enrollment."))?;
            let secret_encrypted = laravel::crypt::encrypt_string(&secret)?;
            laravel::model::update!(user {
                mfa_secret_encrypted: Some(secret_encrypted),
            })
            .await?;
            (secret, uri)
        }
    };

    Ok(inertia::render(
        "auth/MfaSetup",
        props! { secret, "provisioningUri" => provisioning_uri },
    )
    .encrypt_history(true)
    .with_header("cache-control", "no-store, private"))
}

pub async fn store(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<MfaCodeInput>,
) -> laravel::Result<Page> {
    let user = pending_user(&session).await?;
    if user.mfa_enabled {
        laravel::abort!(404);
    }

    let secret = encrypted_totp_secret(&user)?;
    let timestamp = current_unix_seconds()?;
    let Some(step) = mfa_support::matching_step(&secret, &user.email, &form.code, timestamp) else {
        crate::actions::audit::record(
            Some(user.id),
            None,
            "auth.mfa_enroll_failed",
            "user",
            Some(user.id),
            None,
        )
        .await?;
        laravel::validation::invalid!(code => "The authentication code is invalid or expired.");
    };

    let step = i64::try_from(step).map_err(|_| laravel::Error::msg("Invalid TOTP counter."))?;
    let user_id = user.id;
    let recovery_codes = mfa_support::recovery_codes();
    let now = laravel::now().timestamp();

    let codes = db::transaction(async move |tx| {
        let updated = db::query!(
            tx,
            "UPDATE users SET mfa_enabled = true, mfa_last_step = {step}, updated_at = {now}
             WHERE id = {user_id} AND mfa_enabled = false AND mfa_last_step IS NULL"
        )
        .update()
        .await?;

        if updated != 1 {
            laravel::abort!(422, "This authentication code was already used.");
        }

        for code in &recovery_codes {
            let code_hash = mfa_support::recovery_code_hash(code);
            db::query!(
                tx,
                "INSERT INTO mfa_recovery_codes (user_id, code_hash, created_at, updated_at)
                 VALUES ({user_id}, {code_hash}, {now}, {now})"
            )
            .insert()
            .await?;
        }

        Ok(recovery_codes)
    })
    .await?;

    crate::actions::audit::record(
        Some(user.id),
        None,
        "auth.mfa_enabled",
        "user",
        Some(user.id),
        None,
    )
    .await?;
    complete_session(&auth, &session, &user).await?;

    Ok(
        inertia::render("auth/MfaRecoveryCodes", props! { "recoveryCodes" => codes })
            .encrypt_history(true)
            .with_header("cache-control", "no-store, private"),
    )
}

pub async fn challenge(session: Session) -> laravel::Result<Page> {
    let user = pending_user(&session).await?;
    if !user.mfa_enabled {
        laravel::abort!(404);
    }

    Ok(inertia::render("auth/MfaChallenge", props! {})
        .encrypt_history(true)
        .with_header("cache-control", "no-store, private"))
}

pub async fn verify(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<MfaCodeInput>,
) -> laravel::Result<Redirect> {
    let user = pending_user(&session).await?;
    if !user.mfa_enabled {
        laravel::abort!(404);
    }

    let secret = encrypted_totp_secret(&user)?;
    let timestamp = current_unix_seconds()?;
    let user_id = user.id;
    let now = laravel::now().timestamp();

    let verified = if let Some(step) =
        mfa_support::matching_step(&secret, &user.email, &form.code, timestamp)
    {
        let step = i64::try_from(step).map_err(|_| laravel::Error::msg("Invalid TOTP counter."))?;
        let updated = db::query!(
            "UPDATE users SET mfa_last_step = {step}, updated_at = {now}
             WHERE id = {user_id} AND (mfa_last_step IS NULL OR mfa_last_step < {step})"
        )
        .update()
        .await?;
        updated == 1
    } else {
        let code_hash = mfa_support::recovery_code_hash(&form.code);
        let consumed = db::query!(
            "UPDATE mfa_recovery_codes SET used_at = {now}, updated_at = {now}
             WHERE id = (
                 SELECT id FROM mfa_recovery_codes
                 WHERE user_id = {user_id} AND code_hash = {code_hash} AND used_at IS NULL
                 LIMIT 1
             ) AND used_at IS NULL"
        )
        .update()
        .await?;
        consumed == 1
    };

    if !verified {
        crate::actions::audit::record(
            Some(user.id),
            None,
            "auth.mfa_failed",
            "user",
            Some(user.id),
            None,
        )
        .await?;
        laravel::validation::invalid!(code => "The authentication code is invalid or already used.");
    }

    crate::actions::audit::record(
        Some(user.id),
        None,
        "auth.mfa_verified",
        "user",
        Some(user.id),
        None,
    )
    .await?;

    complete_session(&auth, &session, &user).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

async fn pending_user(session: &Session) -> laravel::Result<User> {
    let Some(user_id) = session.get::<i64>(MFA_PENDING_USER_KEY) else {
        laravel::abort!(
            401,
            "Sign in before completing multi-factor authentication."
        );
    };

    let Some(user) = User::find(user_id).await? else {
        laravel::abort!(401, "Account not found.");
    };

    Ok(user)
}

fn encrypted_totp_secret(user: &User) -> laravel::Result<String> {
    let Some(encrypted) = user.mfa_secret_encrypted.as_deref() else {
        laravel::abort!(422, "MFA enrollment has not been initialized.");
    };

    laravel::crypt::decrypt_string(encrypted)
}

fn current_unix_seconds() -> laravel::Result<u64> {
    u64::try_from(laravel::now().timestamp().as_second())
        .map_err(|_| laravel::Error::msg("System clock is invalid."))
}

async fn complete_session(
    auth: &Auth<User>,
    session: &Session,
    user: &User,
) -> laravel::Result<()> {
    let remember = session.get::<bool>(MFA_REMEMBER_KEY).unwrap_or(false);
    auth.login(user).remember(remember).await?;
    session.regenerate()?;
    session.forget(MFA_PENDING_USER_KEY);
    session.forget(MFA_REMEMBER_KEY);
    session.put(MFA_VERIFIED_KEY, true);

    Ok(())
}
