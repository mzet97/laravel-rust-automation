use laravel::db;
use laravel::prelude::*;
use serde_json::json;

pub async fn live() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

pub async fn ready() -> (StatusCode, Json<serde_json::Value>) {
    let db_ok = db::query!("SELECT 1").statement().await.is_ok();

    if db_ok {
        (
            StatusCode::OK,
            Json(json!({ "status": "ready", "database": "ok" })),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "not_ready", "database": "unavailable" })),
        )
    }
}
