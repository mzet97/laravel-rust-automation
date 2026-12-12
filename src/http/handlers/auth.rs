use laravel::auth::{Auth, EmailVerification, MustVerifyEmail, Passwords};
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::http::handlers::mfa::{MFA_PENDING_USER_KEY, MFA_REMEMBER_KEY, MFA_VERIFIED_KEY};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPasswordInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPasswordInput {
    #[validate(required)]
    pub token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::query]
pub struct ResetLinkQuery {
    #[default]
    pub email: String,
}

pub async fn show_register() -> Page {
    inertia::render("auth/Register", props! {})
}

pub async fn register(
    session: Session,
    verification: EmailVerification<User>,
    Valid(form): Valid<RegisterInput>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        locale: "en-US".to_string(),
    })
    .await?;

    let _ = crate::actions::tenancy::ensure_initial_organization(&user).await?;
    verification.send_link(&user).await?;

    session.regenerate()?;
    session.put(MFA_PENDING_USER_KEY, user.id);
    session.put(MFA_REMEMBER_KEY, false);
    session.forget(MFA_VERIFIED_KEY);

    crate::actions::audit::record(
        Some(user.id),
        None,
        "auth.registered",
        "user",
        Some(user.id),
        None,
    )
    .await?;

    Ok(Redirect::to("/mfa/setup"))
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("auth/Login", props! {})
}

pub async fn login(session: Session, Valid(form): Valid<LoginInput>) -> laravel::Result<Redirect> {
    let Some(user) = User::first_where(User::email.eq(&form.email)).await? else {
        laravel::validation::invalid!(email => "These credentials do not match our records.");
    };

    if !hash::check(&form.password, &user.password).await {
        crate::actions::audit::record(
            Some(user.id),
            None,
            "auth.login_failed",
            "user",
            Some(user.id),
            None,
        )
        .await?;
        laravel::validation::invalid!(email => "These credentials do not match our records.");
    }

    session.regenerate()?;
    session.put(MFA_PENDING_USER_KEY, user.id);
    session.put(MFA_REMEMBER_KEY, form.remember);
    session.forget(MFA_VERIFIED_KEY);

    let destination = if user.mfa_enabled {
        "/mfa/challenge"
    } else {
        "/mfa/setup"
    };

    Ok(Redirect::to(destination))
}

pub async fn logout(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let user_id = auth.user().await?.map(|u| u.id);
    auth.logout().await?;
    session.invalidate()?;

    if let Some(id) = user_id {
        crate::actions::audit::record(Some(id), None, "auth.logout", "user", Some(id), None)
            .await?;
    }

    Ok(Redirect::to("/login"))
}

#[laravel::auth::page(verification_notice)]
pub async fn verification_notice(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(dashboard::show, ()).into_response();
    }

    inertia::render("auth/VerifyEmail", props! { "email" => &user.email }).into_response()
}

pub async fn verification_resend(
    user: Authenticated<User>,
    verification: EmailVerification<User>,
) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(dashboard::show, ()));
    }

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", "Verification link sent."))
}

#[laravel::auth::page(verify_email)]
pub async fn verify_email(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    verification.verify().await?;

    Ok(Redirect::intended(dashboard::show, ()).with("status", "Your email is verified."))
}

pub async fn show_forgot_password() -> Page {
    inertia::render("auth/ForgotPassword", props! {})
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(form): Valid<ForgotPasswordInput>,
) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&form.email).await?;

    Ok(Redirect::back().with(
        "status",
        "If that email has an account, we have sent a password reset link.",
    ))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset_password(
    Params(token): Params<String>,
    Query(ResetLinkQuery { email }): Query<ResetLinkQuery>,
) -> Page {
    inertia::render(
        "auth/ResetPassword",
        props! { "token" => token, "email" => email },
    )
}

pub async fn reset_password(
    passwords: Passwords<User>,
    Valid(form): Valid<ResetPasswordInput>,
) -> laravel::Result<Redirect> {
    passwords
        .reset(&form.email, &form.token, &form.password)
        .await?;

    Ok(redirect!(show_login).with("status", "Your password has been reset."))
}
