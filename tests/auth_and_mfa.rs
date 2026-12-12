use app::models::User;
use app::support::mfa;
use laravel::testing::prelude::*;

#[laravel::test]
async fn registration_enforces_mandatory_mfa_and_protects_dashboard(
    app: Application,
) -> laravel::Result<()> {
    let reg = app
        .post("/register")
        .form([
            ("name", "Alice Builder"),
            ("email", "alice@automation.local"),
            ("password", "StrongPassw0rd!"),
            ("password_confirmation", "StrongPassw0rd!"),
        ])
        .await;
    reg.assert_redirect_to("/mfa/setup");

    // Cannot bypass MFA to reach /dashboard.
    app.get("/dashboard")
        .with_cookies_from(&reg)
        .await
        .assert_redirect_to("/mfa/setup");

    // MFA setup page sets strict security and no-store headers.
    let setup = app.get("/mfa/setup").with_cookies_from(&reg).await;
    setup.assert_ok();
    assert_eq!(setup.header("cache-control"), Some("no-store, private"));
    assert_eq!(setup.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(setup.header("x-frame-options"), Some("DENY"));

    let user = User::first_where(User::email.eq("alice@automation.local"))
        .await?
        .expect("registered user must exist");
    let secret = laravel::crypt::decrypt_string(
        user.mfa_secret_encrypted
            .as_deref()
            .expect("mfa secret initialized"),
    )?;
    let now_secs = u64::try_from(laravel::now().timestamp().as_second()).unwrap();
    let code = mfa::generate_code(&secret, &user.email, now_secs).unwrap();

    let enrolled = app
        .post("/mfa/setup")
        .with_cookies_from(&setup)
        .form([("code", code.as_str())])
        .await;
    enrolled
        .assert_ok()
        .assert_inertia()
        .component("auth/MfaRecoveryCodes");
    assert_eq!(enrolled.header("cache-control"), Some("no-store, private"));

    // After MFA completion, /dashboard is accessible with the regenerated session cookie.
    app.get("/dashboard")
        .with_cookies_from(&enrolled)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard");

    Ok(())
}

#[laravel::test]
async fn totp_replay_is_rejected_and_recovery_codes_are_single_use(
    app: Application,
) -> laravel::Result<()> {
    let reg = app
        .post("/register")
        .form([
            ("name", "Bob Operator"),
            ("email", "bob@automation.local"),
            ("password", "StrongPassw0rd!"),
            ("password_confirmation", "StrongPassw0rd!"),
        ])
        .await;
    reg.assert_redirect_to("/mfa/setup");

    let setup = app.get("/mfa/setup").with_cookies_from(&reg).await;
    setup.assert_ok();

    let user = User::first_where(User::email.eq("bob@automation.local"))
        .await?
        .expect("user exists");
    let secret = laravel::crypt::decrypt_string(
        user.mfa_secret_encrypted.as_deref().expect("secret exists"),
    )?;
    let t0 = u64::try_from(laravel::now().timestamp().as_second()).unwrap();
    let initial_code = mfa::generate_code(&secret, &user.email, t0).unwrap();

    let enrolled = app
        .post("/mfa/setup")
        .with_cookies_from(&setup)
        .form([("code", initial_code.as_str())])
        .await;
    enrolled.assert_ok();
    let body = enrolled.text();

    let recovery_code = extract_first_recovery_code(&body)
        .expect("MfaRecoveryCodes page must include at least one recovery code");

    // Sign out and sign back in -> must hit /mfa/challenge.
    app.post("/logout")
        .with_cookies_from(&enrolled)
        .await
        .assert_redirect_to("/login");

    let login1 = app
        .post("/login")
        .form([
            ("email", "bob@automation.local"),
            ("password", "StrongPassw0rd!"),
        ])
        .await;
    login1.assert_redirect_to("/mfa/challenge");

    // Replaying the exact same TOTP code from the same step MUST fail.
    app.post("/mfa/challenge")
        .with_cookies_from(&login1)
        .form([("code", initial_code.as_str())])
        .await
        .assert_invalid(&["code"]);

    // Using the one-time recovery code succeeds.
    let recovered = app
        .post("/mfa/challenge")
        .with_cookies_from(&login1)
        .form([("code", recovery_code.as_str())])
        .await;
    recovered.assert_redirect_to("/dashboard");

    // Logging out and attempting to reuse the same recovery code MUST fail.
    app.post("/logout")
        .with_cookies_from(&recovered)
        .await
        .assert_redirect_to("/login");

    let login2 = app
        .post("/login")
        .form([
            ("email", "bob@automation.local"),
            ("password", "StrongPassw0rd!"),
        ])
        .await;
    login2.assert_redirect_to("/mfa/challenge");

    app.post("/mfa/challenge")
        .with_cookies_from(&login2)
        .form([("code", recovery_code.as_str())])
        .await
        .assert_invalid(&["code"]);

    // Advancing clock by 35 seconds produces a fresh TOTP step that succeeds.
    app.travel(35.seconds());
    let t1 = u64::try_from(laravel::now().timestamp().as_second()).unwrap();
    let fresh_code = mfa::generate_code(&secret, &user.email, t1).unwrap();
    app.post("/mfa/challenge")
        .with_cookies_from(&login2)
        .form([("code", fresh_code.as_str())])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

fn extract_first_recovery_code(html: &str) -> Option<String> {
    let marker = "recoveryCodes";
    let start = html.find(marker)?;
    let slice = &html[start..];
    for token in slice.split(&['"', '\'', '[', ']', ',', '&', ';'][..]) {
        if token.len() == 14
            && token.as_bytes()[4] == b'-'
            && token.as_bytes()[9] == b'-'
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Some(token.to_string());
        }
    }
    None
}
