use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    admin_health, ai_workflows, audit_logs, auth, credential_rotations, credentials, dashboard,
    docs, execution_cancellations, health, human_approvals, integrations, mfa, n8n_imports,
    organization_invitations, organization_members, organization_switches, organizations,
    preferences, settings, templates, welcome, workflow_executions, workflow_exports,
    workflow_imports, workflow_publications, workflow_triggers, workflow_validations, workflows,
};
use crate::http::middleware::throttle_mfa;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/health/live", health::live);
    route.get("/health/ready", health::ready);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(Throttle::per_minute(10).bucket("auth-register"));

        route.get("/login", auth::show_login);
        route
            .post("/login", auth::login)
            .middleware(Throttle::per_minute(10).bucket("auth-login"));

        route.get("/forgot-password", auth::show_forgot_password);
        route
            .post("/forgot-password", auth::send_reset_link)
            .middleware(Throttle::per_minute(6).bucket("auth-forgot-password"));

        route.get("/reset-password/{token}", auth::show_reset_password);
        route
            .post("/reset-password", auth::reset_password)
            .middleware(Throttle::per_minute(6).bucket("auth-reset-password"));
    });

    route.post("/logout", auth::logout);

    route.get("/mfa/setup", mfa::setup);
    route
        .post("/mfa/setup", mfa::store)
        .middleware(Throttle::per(10, 10.minutes()).bucket("mfa-ip"))
        .middleware(throttle_mfa);
    route.get("/mfa/challenge", mfa::challenge);
    route
        .post("/mfa/challenge", mfa::verify)
        .middleware(Throttle::per(10, 10.minutes()).bucket("mfa-ip"))
        .middleware(throttle_mfa);

    route.middleware(Authenticate).group(|route| {
        route.get("/verify-email", auth::verification_notice);
        route
            .post("/verify-email", auth::verification_resend)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", auth::verify_email)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        route.get("/dashboard", dashboard::show);

        route.get("/organizations", organizations::index);
        route.post("/organizations", organizations::store);
        route.post("/organizations/switch", organization_switches::store);
        route.patch(
            "/organizations/members/{member_id}",
            organization_members::update,
        );
        route.delete(
            "/organizations/members/{member_id}",
            organization_members::destroy,
        );
        route.post(
            "/organizations/invitations",
            organization_invitations::store,
        );
        route.post(
            "/organizations/invitations/accept",
            organization_invitations::accept,
        );

        route.get("/credentials", credentials::index);
        route.post("/credentials", credentials::store);
        route.post(
            "/credentials/{credential_id}/rotations",
            credential_rotations::store,
        );
        route.delete("/credentials/{credential_id}", credentials::destroy);

        route.get("/audit-logs", audit_logs::index);

        route.get("/workflows", workflows::index);
        route.post("/workflows", workflows::store);
        route.post("/workflows/import", workflow_imports::store);
        route.post("/workflows/import/n8n", n8n_imports::store);
        route.post("/workflows/ai-draft", ai_workflows::store);
        route.get("/workflows/{workflow_id}", workflows::show);
        route.put("/workflows/{workflow_id}", workflows::update);
        route.delete("/workflows/{workflow_id}", workflows::destroy);
        route.get("/workflows/{workflow_id}/export", workflow_exports::show);
        route.post(
            "/workflows/{workflow_id}/validations",
            workflow_validations::store,
        );
        route.post(
            "/workflows/{workflow_id}/publications",
            workflow_publications::store,
        );
        route.post(
            "/workflows/{workflow_id}/executions",
            workflow_executions::store,
        );
        route.post(
            "/workflows/{workflow_id}/webhooks",
            workflow_triggers::store_webhook,
        );
        route.post(
            "/workflows/{workflow_id}/schedules",
            workflow_triggers::store_schedule,
        );
        route.post(
            "/workflows/{workflow_id}/events",
            workflow_triggers::store_domain_event,
        );

        route.get("/approvals", human_approvals::index);
        route.post(
            "/approvals/{approval_id}/decisions",
            human_approvals::decide,
        );

        route.get("/integrations", integrations::index);
        route.get("/settings", settings::index);
        route.get("/admin/health", admin_health::show);
        route.get("/docs", docs::index);

        route.get("/templates", templates::index);
        route.post("/templates/{slug}/install", templates::store);

        route.get("/executions", workflow_executions::index);
        route.get("/executions/{execution_id}", workflow_executions::show);
        route.post(
            "/executions/{execution_id}/cancellations",
            execution_cancellations::store,
        );

        route.patch("/preferences/locale", preferences::update);
    });
}
