use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::triggers::{WebhookAuthError, WebhookIngestOutcome, ingest_webhook};

pub async fn ingest(
    Params(path_token): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let raw_body: &[u8] = request.content().map(|b| b.as_ref()).unwrap_or(&[]);
    let timestamp = request.header("x-automation-timestamp");
    let signature = request.header("x-automation-signature");
    let idem_key = request.header("idempotency-key");

    match ingest_webhook(&path_token, timestamp, signature, idem_key, raw_body).await? {
        WebhookIngestOutcome::NotFound => Ok(Response::new((
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "webhook_not_found",
                "message": "Webhook endpoint not found or inactive."
            })),
        ))),
        WebhookIngestOutcome::PayloadTooLarge => Ok(Response::new((
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({
                "error": "payload_too_large",
                "message": "Webhook payload exceeds the 256 KiB limit."
            })),
        ))),
        WebhookIngestOutcome::Unauthorized(reason) => {
            let code = match reason {
                WebhookAuthError::MissingHeaders => "missing_signature_headers",
                WebhookAuthError::InvalidTimestamp => "invalid_timestamp",
                WebhookAuthError::ExpiredTimestamp => "expired_timestamp",
                WebhookAuthError::InvalidSignature => "invalid_signature",
            };
            Ok(Response::new((
                StatusCode::UNAUTHORIZED,
                Json(json!({
                    "error": code,
                    "message": "Webhook authentication failed."
                })),
            )))
        }
        WebhookIngestOutcome::WorkflowNotPublished => Ok(Response::new((
            StatusCode::CONFLICT,
            Json(json!({
                "error": "workflow_not_published",
                "message": "Target workflow has no published version."
            })),
        ))),
        WebhookIngestOutcome::Duplicate { execution_id } => Ok(Response::new((
            StatusCode::OK,
            Json(json!({
                "status": "duplicate",
                "execution_id": execution_id,
            })),
        ))),
        WebhookIngestOutcome::Accepted(execution) => Ok(Response::new((
            StatusCode::ACCEPTED,
            Json(json!({
                "status": "accepted",
                "execution_id": execution.id,
                "workflow_id": execution.workflow_id,
                "execution_status": execution.status,
            })),
        ))),
    }
}
