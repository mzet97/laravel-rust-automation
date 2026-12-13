use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::workflows::{MAX_IMPORT_BYTES, create_workflow};
use crate::automation::graph::validator::validate_graph;
use crate::automation::importers::n8n::convert_n8n_workflow;
use crate::automation::runtime::NodeRegistry;
use crate::models::User;
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct ImportN8nInput {
    #[validate(required)]
    pub n8n_json: String,
    #[serde(default)]
    pub name_override: Option<String>,
}

/// Converts an n8n workflow JSON export, validates the resulting DAG, returns a full
/// `ConversionReport`, and imports strictly as `status = "draft"` (`FR-803`, `AC-803`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ImportN8nInput>,
) -> laravel::Result<Response> {
    let ctx = TenantContext::from_session_for_write(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsCreate)?;

    if form.n8n_json.len() > MAX_IMPORT_BYTES {
        return Ok(Response::new((
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({
                "error": "import_too_large",
                "message": format!("Import JSON exceeds {MAX_IMPORT_BYTES} bytes."),
            })),
        )));
    }

    let converted = match convert_n8n_workflow(&form.n8n_json) {
        Ok(res) => res,
        Err(msg) => {
            return Ok(Response::new((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "error": "invalid_n8n_json",
                    "message": msg,
                })),
            )));
        }
    };

    let registry = NodeRegistry::with_builtin_nodes();
    if let Err(issues) = validate_graph(&converted.definition, &registry) {
        return Ok(Response::new((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "converted_graph_invalid",
                "issues": issues,
                "report": converted.report,
            })),
        )));
    }

    let final_name = form
        .name_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&converted.name);
    let def_json = serde_json::to_string_pretty(&converted.definition)?;

    let wf = create_workflow(
        ctx.organization.id,
        user.id,
        final_name,
        Some("Imported from n8n JSON (draft only; review conversion report before publishing)."),
        Some(&def_json),
    )
    .await?;

    crate::actions::audit::record(
        Some(user.id),
        Some(ctx.organization.id),
        "workflow.imported_n8n",
        "workflow",
        Some(wf.id),
        Some(json!({
            "converted_count": converted.report.converted_nodes.len(),
            "unsupported_count": converted.report.unsupported_nodes.len(),
            "status": "draft",
        })),
    )
    .await?;

    Ok(Response::new((
        StatusCode::CREATED,
        Json(json!({
            "workflow_id": wf.id,
            "name": wf.name,
            "status": wf.status,
            "published_version_id": wf.published_version_id,
            "report": converted.report,
        })),
    )))
}
