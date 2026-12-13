use laravel::prelude::*;
use serde_json::json;

use crate::automation::graph::WorkflowDefinition;
use crate::automation::graph::validator::{ValidationIssue, validate_for_organization};
use crate::automation::runtime::NodeRegistry;
use crate::models::{User, Workflow};
use crate::support::authorization::Permission;
use crate::support::tenancy::TenantContext;

#[laravel::input]
#[validate(authenticated)]
pub struct ValidateWorkflowInput {
    #[validate(required)]
    pub draft_definition_json: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(workflow_id): Params<i64>,
    Valid(form): Valid<ValidateWorkflowInput>,
) -> laravel::Result<Json<serde_json::Value>> {
    let ctx = TenantContext::from_session(&user, &session).await?;
    ctx.authorize(Permission::WorkflowsRead)?;

    let exists = Workflow::first_where(
        Workflow::id.eq(workflow_id) & Workflow::organization_id.eq(ctx.organization.id),
    )
    .await?
    .is_some();
    if !exists {
        laravel::abort!(404);
    }

    let definition: WorkflowDefinition = match serde_json::from_str(&form.draft_definition_json) {
        Ok(def) => def,
        Err(err) => {
            return Ok(Json(json!({
                "valid": false,
                "issues": [ValidationIssue {
                    code: "invalid_json".into(),
                    path: "$".into(),
                    message: format!("Invalid workflow JSON: {err}"),
                }],
            })));
        }
    };

    let registry = NodeRegistry::with_builtin_nodes();
    match validate_for_organization(ctx.organization.id, &definition, &registry).await? {
        Ok(validated) => Ok(Json(json!({
            "valid": true,
            "issues": [],
            "topological_order": validated.topological_order,
        }))),
        Err(issues) => Ok(Json(json!({
            "valid": false,
            "issues": issues,
        }))),
    }
}
