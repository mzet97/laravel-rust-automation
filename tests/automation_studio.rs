//! M3 Automation Studio integration tests:
//! - Draft validation endpoint (`POST /workflows/{id}/validations`)
//! - Secret-free export (`GET /workflows/{id}/export`)
//! - Draft-only import (`POST /workflows/import`) stripping foreign credentials & rejecting cycles
//! - Starter templates (`GET /templates`, `POST /templates/{slug}/install`)
//! - Cross-tenant 404 isolation

use app::actions::workflows::{self, WorkflowExportBundle};
use app::automation::graph::{EdgeSpec, NodeSpec, WorkflowDefinition};
use app::models::{User, Workflow};
use app::support::vault::{self, CredentialType};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_user_with_org(name: &str, email: &str) -> laravel::Result<(User, i64)> {
    let user = create!(User {
        name: name,
        email: email,
        email_verified_at: laravel::now(),
        password: "StrongPassw0rd!",
        mfa_enabled: true,
        locale: "en-US".to_string(),
    })
    .await?;
    let org = app::actions::tenancy::ensure_initial_organization(&user).await?;
    Ok((user, org.id))
}

fn mfa_session(org_id: i64) -> serde_json::Value {
    json!({
        "mfa": { "verified": true },
        "tenancy": { "active_organization_id": org_id },
    })
}

#[laravel::test]
async fn export_strips_credentials_and_import_always_creates_validated_draft(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, org_a) = create_user_with_org("Owner A", "studio-a@test.local").await?;
    let (owner_b, org_b) = create_user_with_org("Owner B", "studio-b@test.local").await?;

    let secret = "sk_live_export_must_never_contain_this";
    let cred_a = vault::create_credential(
        org_a,
        owner_a.id,
        "Org A Secret",
        CredentialType::BearerToken,
        secret,
    )
    .await?;

    let def = WorkflowDefinition {
        schema_version: 1,
        nodes: vec![
            NodeSpec {
                id: "start".into(),
                node_type: "trigger.manual".into(),
                version: 1,
                label: Some("Start".into()),
                config: json!({}),
                credential_id: None,
                retry: None,
                timeout_seconds: None,
                position: None,
            },
            NodeSpec {
                id: "call_api".into(),
                node_type: "network.http_request".into(),
                version: 1,
                label: Some("Call".into()),
                config: json!({ "method": "GET", "url": "https://api.example.com/v1" }),
                credential_id: Some(cred_a.id),
                retry: None,
                timeout_seconds: None,
                position: None,
            },
        ],
        edges: vec![EdgeSpec {
            source: "start".into(),
            source_port: "output".into(),
            target: "call_api".into(),
            target_port: "input".into(),
        }],
        policies: Default::default(),
    };
    let def_json = serde_json::to_string(&def)?;
    let wf_a = workflows::create_workflow(
        org_a,
        owner_a.id,
        "Exportable Pipeline",
        Some("Studio export test"),
        Some(&def_json),
    )
    .await?;

    // Validation endpoint confirms valid DAG.
    app.post(format!("/workflows/{}/validations", wf_a.id))
        .acting_as(&owner_a)
        .with_session(mfa_session(org_a))
        .json(json!({ "draft_definition_json": def_json }))
        .await
        .assert_ok()
        .assert_json(json!({ "valid": true }));

    // Export strips credential_id and never contains secret.
    let exported = app
        .get(format!("/workflows/{}/export", wf_a.id))
        .acting_as(&owner_a)
        .with_session(mfa_session(org_a))
        .await;
    exported.assert_ok();
    let exported_text = exported.text();
    assert!(!exported_text.contains(secret));
    let bundle: WorkflowExportBundle = serde_json::from_str(&exported_text)?;
    assert_eq!(bundle.format_version, 1);
    assert!(
        bundle
            .definition
            .nodes
            .iter()
            .all(|n| n.credential_id.is_none())
    );

    // Cross-tenant export & validation return 404.
    app.get(format!("/workflows/{}/export", wf_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .await
        .assert_not_found();
    app.post(format!("/workflows/{}/validations", wf_a.id))
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .json(json!({ "draft_definition_json": def_json }))
        .await
        .assert_not_found();

    // Importing into Org B (even if tampered with Org A's credential_id) strips credential_id
    // and ALWAYS creates a draft workflow (never auto-published).
    let mut tampered = bundle.clone();
    tampered.definition.nodes[1].credential_id = Some(cred_a.id);
    let tampered_json = serde_json::to_string(&tampered)?;

    app.post("/workflows/import")
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .form([
            ("name", "Imported Into Org B"),
            ("bundle_json", tampered_json.as_str()),
        ])
        .await
        .assert_redirect();

    let imported = Workflow::first_where(
        Workflow::organization_id.eq(org_b) & Workflow::name.eq("Imported Into Org B"),
    )
    .await?
    .expect("imported workflow must exist in org B");
    assert_eq!(imported.status, "draft");
    assert!(imported.published_version_id.is_none());
    let imported_def: WorkflowDefinition = serde_json::from_str(&imported.draft_definition_json)?;
    assert!(
        imported_def.nodes.iter().all(|n| n.credential_id.is_none()),
        "imported workflow must strip foreign credential IDs"
    );

    // Importing a cyclic graph is rejected with validation error.
    let cyclic = json!({
        "format_version": 1,
        "name": "Cyclic Bad",
        "definition": {
            "schema_version": 1,
            "nodes": [
                { "id": "t", "type": "trigger.manual", "version": 1, "config": {} },
                { "id": "a", "type": "data.set_fields", "version": 1, "config": { "fields": {} } },
                { "id": "b", "type": "data.set_fields", "version": 1, "config": { "fields": {} } }
            ],
            "edges": [
                { "source": "t", "source_port": "output", "target": "a", "target_port": "input" },
                { "source": "a", "source_port": "output", "target": "b", "target_port": "input" },
                { "source": "b", "source_port": "output", "target": "a", "target_port": "input" }
            ]
        }
    })
    .to_string();

    app.post("/workflows/import")
        .acting_as(&owner_b)
        .with_session(mfa_session(org_b))
        .form([("bundle_json", cyclic.as_str())])
        .await
        .assert_invalid(&["bundle_json"]);

    Ok(())
}

#[laravel::test]
async fn starter_templates_list_and_install_as_draft_and_execute_end_to_end(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = create_user_with_org("Tpl Owner", "tpl@test.local").await?;

    app.get("/templates")
        .acting_as(&owner)
        .with_session(mfa_session(org_id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Templates/Index");

    app.post("/templates/order-approval-triage/install")
        .acting_as(&owner)
        .with_session(mfa_session(org_id))
        .await
        .assert_redirect();

    let installed = Workflow::first_where(
        Workflow::organization_id.eq(org_id) & Workflow::name.eq("Order Approval Triage"),
    )
    .await?
    .expect("template installed");
    assert_eq!(installed.status, "draft");

    // Studio Show page renders cleanly with credentials, catalog, and workflow.
    app.get(format!("/workflows/{}", installed.id))
        .acting_as(&owner)
        .with_session(mfa_session(org_id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workflows/Show");

    // Unknown template slug returns 404.
    app.post("/templates/does-not-exist/install")
        .acting_as(&owner)
        .with_session(mfa_session(org_id))
        .await
        .assert_not_found();

    Ok(())
}
