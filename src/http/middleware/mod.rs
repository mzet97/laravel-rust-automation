pub mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::http::middleware::Throttle;
use laravel::http::{HeaderValue, IntoResponse, Next, Redirect, Response, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

use crate::http::handlers::mfa::{MFA_PENDING_USER_KEY, MFA_VERIFIED_KEY};
use crate::models::User;

/// Require TOTP MFA enrollment and verification before accessing protected web routes.
#[middleware]
pub async fn require_mfa(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let path = request.path();
    if is_public_path(path) {
        return Ok(next.run(request).await);
    }

    let user = match auth.user().await? {
        Some(user) => Some(user),
        None => match session.get::<i64>(MFA_PENDING_USER_KEY) {
            Some(user_id) => User::find(user_id).await?,
            None => None,
        },
    };

    let Some(user) = user else {
        return Ok(next.run(request).await);
    };

    if session.get::<bool>(MFA_VERIFIED_KEY) == Some(true) {
        return Ok(next.run(request).await);
    }

    if session.get::<i64>(MFA_PENDING_USER_KEY) != Some(user.id) {
        auth.logout().await?;
        return Ok(Redirect::to("/login").into_response());
    }

    let destination = if user.mfa_enabled {
        "/mfa/challenge"
    } else {
        "/mfa/setup"
    };

    if path == destination || path == "/logout" {
        return Ok(next.run(request).await);
    }

    Ok(Redirect::to(destination).into_response())
}

/// Account-scoped MFA rate limiter (in addition to IP-level route throttling).
#[middleware]
pub async fn throttle_mfa(
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let account = session
        .get::<i64>(MFA_PENDING_USER_KEY)
        .map(|user_id| format!("user:{user_id}"))
        .unwrap_or_else(|| "no-pending-user".to_string());

    Throttle::per(5, 10.minutes())
        .bucket("mfa-account")
        .by(account)
        .handle(request, next)
        .await
}

/// Baseline HTTP security headers (non-overwriting).
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let is_authenticated = request
        .session()
        .ok()
        .and_then(|s| s.get::<bool>(MFA_VERIFIED_KEY))
        .unwrap_or(false);

    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    insert_if_absent(headers, "x-content-type-options", "nosniff");
    insert_if_absent(headers, "x-frame-options", "DENY");
    insert_if_absent(
        headers,
        "referrer-policy",
        "strict-origin-when-cross-origin",
    );
    insert_if_absent(
        headers,
        "permissions-policy",
        "camera=(), microphone=(), geolocation=()",
    );

    if is_authenticated {
        insert_if_absent(headers, "cache-control", "no-store, private");
    }

    response
}

fn insert_if_absent(
    headers: &mut laravel::http::HeaderMap,
    name: &'static str,
    value: &'static str,
) {
    if !headers.contains_key(name) {
        headers.insert(name, HeaderValue::from_static(value));
    }
}

fn is_public_path(path: &str) -> bool {
    matches!(
        path,
        "/" | "/up"
            | "/health/live"
            | "/health/ready"
            | "/login"
            | "/register"
            | "/logout"
            | "/forgot-password"
            | "/reset-password"
            | "/broadcasting/auth"
    ) || path.starts_with("/reset-password/")
}
