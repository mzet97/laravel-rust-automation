use laravel::prelude::*;
use serde_json::json;

pub fn routes(route: &mut Router) {
    route.get("/version", async || {
        Json(json!({
            "name": "laravel-rust-automation",
            "version": env!("CARGO_PKG_VERSION"),
        }))
    });
}
