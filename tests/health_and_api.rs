use laravel::testing::prelude::*;

#[laravel::test]
async fn welcome_page_renders_with_inertia(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome");
}

#[laravel::test]
async fn health_endpoints_report_live_and_ready(app: Application) {
    app.get("/up").await.assert_ok();

    app.get("/health/live")
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ok" }));

    app.get("/health/ready")
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ready", "database": "ok" }));
}

#[laravel::test]
async fn api_version_returns_package_metadata_and_unknown_api_returns_json_404(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({
            "name": "laravel-rust-automation",
            "version": env!("CARGO_PKG_VERSION"),
        }));

    app.get("/api/does-not-exist")
        .await
        .assert_not_found()
        .assert_json(json!({ "message": "Not Found" }));
}
