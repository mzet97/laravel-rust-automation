use laravel::prelude::*;
use serde_json::json;

use crate::automation::runtime::NodeRegistry;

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
}
