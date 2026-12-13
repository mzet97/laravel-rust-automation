use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::automation::runtime::NodeRegistry;
use crate::http::handlers::webhooks;

pub fn routes(route: &mut Router) {
    route.get("/version", async || {
        Json(json!({
            "name": "laravel-rust-automation",
            "version": env!("CARGO_PKG_VERSION"),
        }))
    });

    route.get("/v1/nodes", async || {
        let catalog = NodeRegistry::with_builtin_nodes().catalog();
        Json(json!({ "data": catalog }))
    });

    route
        .post("/webhooks/{path_token}", webhooks::ingest)
        .middleware(Throttle::per_minute(120).bucket("webhook-ingest"));
}
