//! M0 Technical Proof: Verifies `laravel-rust 0.3.0` `ServiceProvider` package integration
//! required for Embedded Mode (ADR-001, M6).

use laravel::config::{Config, Env, Section};
use laravel::container::{Container, Inject, Registrar};
use laravel::foundation::{ApplicationBuilder, ServiceProvider};
use laravel::prelude::*;
use laravel::queue::Queueable;
use laravel::testing::prelude::*;
use laravel::workflow::{Run, workflow};
use serde_json::json;

#[derive(Debug, Clone, Section)]
struct AutomationPluginConfig {
    #[env("AUTOMATION_PLUGIN_PREFIX", default = "automation-plugin")]
    prefix: String,
    #[env("AUTOMATION_PLUGIN_ENABLED", default = true)]
    enabled: bool,
}

#[derive(Clone)]
struct PluginNodeCatalog {
    prefix: String,
    nodes: Vec<&'static str>,
}

#[derive(Queueable)]
struct PluginPingWorkflow {
    payload: String,
}

#[workflow(name = "automation_plugin.ping")]
impl PluginPingWorkflow {
    async fn handle(self, run: &Run) -> laravel::Result<String> {
        let payload = self.payload;
        run.step("echo", async move { Ok(format!("pong:{payload}")) })
            .await
    }
}

struct AutomationProofProvider;

impl ServiceProvider for AutomationProofProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(AutomationPluginConfig {
            prefix: env
                .get::<String>("AUTOMATION_PLUGIN_PREFIX")
                .unwrap_or_else(|| "automation-plugin".to_string()),
            enabled: env.get::<bool>("AUTOMATION_PLUGIN_ENABLED").unwrap_or(true),
        });
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| {
            let cfg = app.config().section::<AutomationPluginConfig>();
            Ok(PluginNodeCatalog {
                prefix: cfg.prefix.clone(),
                nodes: vec!["trigger.manual", "action.set_fields", "logic.if"],
            })
        });

        app.routing().api(|route| {
            route.get(
                "/plugin/nodes",
                async |catalog: Inject<PluginNodeCatalog>| {
                    Json(json!({
                        "prefix": catalog.prefix,
                        "nodes": catalog.nodes,
                    }))
                },
            );
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let cfg = app.config().section::<AutomationPluginConfig>();
        if !cfg.enabled {
            return Err(laravel::Error::msg("automation plugin is disabled"));
        }
        Ok(())
    }
}

fn host_app_builder() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("CACHE_STORE", "memory"),
            ("MAIL_MAILER", "log"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_providers(|providers| {
            providers.add(AutomationProofProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get(
                    "/host/catalog-count",
                    async |catalog: Inject<PluginNodeCatalog>| {
                        Json(json!({ "count": catalog.nodes.len() }))
                    },
                );
            });
        })
}

fn host_app() -> Application {
    host_app_builder().create()
}

#[laravel::test(app = host_app)]
async fn service_provider_registers_config_services_routes_and_workflows_in_host(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/plugin/nodes")
        .await
        .assert_ok()
        .assert_json(json!({
            "prefix": "automation-plugin",
            "nodes": ["trigger.manual", "action.set_fields", "logic.if"],
        }));

    app.get("/api/host/catalog-count")
        .await
        .assert_ok()
        .assert_json(json!({ "count": 3 }));

    let run = app
        .workflow(PluginPingWorkflow {
            payload: "m0".into(),
        })
        .await;
    run.assert_completed_with("pong:m0".to_string());

    Ok(())
}

#[laravel::test]
async fn host_can_override_provider_config_and_boot_check_enforces_invariants() {
    let err = host_app_builder()
        .with_config(|config, _| {
            config.section_mut::<AutomationPluginConfig>().enabled = false;
        })
        .create()
        .boot()
        .await
        .expect_err("boot should fail when plugin is disabled")
        .to_string();

    assert!(err.contains("automation plugin is disabled"));
}
