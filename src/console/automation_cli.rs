//! Native CLI commands built on `laravel::console` (`Master Prompt §20`, `FR-507`).
//!
//! Exposes both short ergonomic `automation` CLI commands (`setup`, `doctor`, `version`,
//! `backup`, `make:node`, `make:trigger`, `make:integration`, `make:workflow`,
//! `workflow:validate`, `workflow:export`, `workflow:import`, `workflow:execute`,
//! `credentials:rotate`) and namespaced `automation:*` aliases.

use std::path::PathBuf;
use std::process::Command;

use laravel::console::{Console, command};
use laravel::db;
use serde_json::Value;

use crate::actions::workflows::{
    ExecuteOutcome, ImportOutcome, default_draft_definition, execute_workflow, export_workflow,
    import_workflow,
};
use crate::automation::graph::WorkflowDefinition;
use crate::automation::graph::validator::validate_graph;
use crate::automation::runtime::NodeRegistry;
use crate::support::{rls, vault};

async fn run_version(console: &mut Console) -> laravel::Result<()> {
    let count = NodeRegistry::with_builtin_nodes().catalog().len();
    console.info(format!(
        "Laravel Rust Automation v{} (MIT) — {} registered node(s)",
        env!("CARGO_PKG_VERSION"),
        count
    ));
    Ok(())
}

async fn run_doctor(console: &mut Console) -> laravel::Result<()> {
    let row = db::query!("SELECT 1 AS ok").select_one().await?;
    if row.is_none() {
        return Err(laravel::Error::msg("PostgreSQL connectivity check failed"));
    }
    console.success("PostgreSQL connectivity: OK");

    let rls_count = rls::count_rls_protected_tables().await.unwrap_or(0);
    console.info(format!(
        "PostgreSQL Row-Level Security (RLS) forced tables: {rls_count}/{}",
        rls::TENANT_RLS_TABLE_COUNT
    ));

    let probe = laravel::crypt::encrypt_string("automation-doctor-probe")
        .and_then(|c| laravel::crypt::decrypt_string(&c))
        .map(|plain| plain == "automation-doctor-probe")
        .unwrap_or(false);
    if !probe {
        return Err(laravel::Error::msg(
            "APP_KEY encryption roundtrip failed; check APP_KEY configuration",
        ));
    }
    console.success("APP_KEY encryption key: OK");

    let allowlist = crate::automation::security::ssrf::allowlist_from_env();
    console.info(format!(
        "SSRF outbound policy: DENY private/loopback/metadata (operator allowlist entries: {})",
        allowlist.len()
    ));

    let nodes = NodeRegistry::with_builtin_nodes().catalog();
    console.success(format!("Registered automation nodes: {}", nodes.len()));
    Ok(())
}

/// Show Laravel Rust Automation version, license, and registered node count.
#[command("version")]
pub async fn cli_version(console: &mut Console) -> laravel::Result<()> {
    run_version(console).await
}

/// Show Laravel Rust Automation version, license, and registered node count.
#[command("automation:version")]
pub async fn version(console: &mut Console) -> laravel::Result<()> {
    run_version(console).await
}

/// Verify and bootstrap environment configuration, database connectivity, APP_KEY, and RLS readiness.
#[command("setup")]
pub async fn cli_setup(console: &mut Console) -> laravel::Result<()> {
    console.info("Running Laravel Rust Automation environment setup checks...");
    run_doctor(console).await?;
    let rls_count = rls::count_rls_protected_tables().await.unwrap_or(0);
    if rls_count < rls::TENANT_RLS_TABLE_COUNT as i64 {
        console
            .warn("PostgreSQL RLS migration not yet applied — run `automation migrate --force`.");
    } else {
        console.success("Setup verified: database, encryption vault, SSRF guard, and PostgreSQL RLS are active.");
    }
    Ok(())
}

/// Run environment, database, RLS, encryption key, SSRF, and node catalog diagnostics.
#[command("doctor")]
pub async fn cli_doctor(console: &mut Console) -> laravel::Result<()> {
    run_doctor(console).await
}

/// Run environment, database, RLS, encryption key, SSRF, and node catalog diagnostics.
#[command("automation:doctor")]
pub async fn doctor(console: &mut Console) -> laravel::Result<()> {
    run_doctor(console).await
}

/// Validate a declarative workflow JSON file against the strict DAG validator.
#[command("workflow:validate")]
pub async fn cli_workflow_validate(file: PathBuf, console: &mut Console) -> laravel::Result<()> {
    workflow_validate(file, console).await
}

/// Validate a declarative workflow JSON file against the strict DAG validator.
#[command("automation:workflow-validate")]
pub async fn workflow_validate(
    /// Path to a workflow definition JSON file.
    file: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    let raw = std::fs::read_to_string(&file)
        .map_err(|e| laravel::Error::msg(format!("failed to read `{}`: {e}", file.display())))?;
    let def: WorkflowDefinition = serde_json::from_str(&raw)
        .map_err(|e| laravel::Error::msg(format!("invalid workflow JSON: {e}")))?;

    let registry = NodeRegistry::with_builtin_nodes();
    match validate_graph(&def, &registry) {
        Ok(validated) => {
            console.success(format!(
                "Workflow valid ({} nodes, {} edges). Topological order: {}",
                def.nodes.len(),
                def.edges.len(),
                validated.topological_order.join(" -> ")
            ));
            Ok(())
        }
        Err(issues) => {
            for issue in &issues {
                console.error(format!(
                    "[{}] {}: {}",
                    issue.code, issue.path, issue.message
                ));
            }
            Err(laravel::Error::msg(format!(
                "workflow validation failed with {} issue(s)",
                issues.len()
            )))
        }
    }
}

/// Export a workflow as a secret-free versioned JSON bundle.
#[command("workflow:export")]
pub async fn cli_workflow_export(
    organization_id: i64,
    workflow_id: i64,
    #[arg(long)] output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    workflow_export(organization_id, workflow_id, output, console).await
}

/// Export a workflow as a secret-free versioned JSON bundle.
#[command("automation:workflow-export")]
pub async fn workflow_export(
    /// Organization ID owning the workflow.
    organization_id: i64,
    /// Workflow ID to export.
    workflow_id: i64,
    /// Optional file path to write the JSON bundle.
    #[arg(long)]
    output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    let Some(bundle) = export_workflow(organization_id, workflow_id).await? else {
        return Err(laravel::Error::msg("workflow not found for organization"));
    };
    let serialized = serde_json::to_string_pretty(&bundle)?;
    if let Some(path) = output {
        std::fs::write(&path, &serialized)?;
        console.success(format!(
            "Exported workflow #{workflow_id} to {}",
            path.display()
        ));
    } else {
        console.line(serialized);
    }
    Ok(())
}

/// Import a workflow JSON bundle as a validated draft (never auto-published).
#[command("workflow:import")]
pub async fn cli_workflow_import(
    organization_id: i64,
    actor_user_id: i64,
    file: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    workflow_import(organization_id, actor_user_id, file, console).await
}

/// Import a workflow JSON bundle as a validated draft (never auto-published).
#[command("automation:workflow-import")]
pub async fn workflow_import(
    /// Organization ID receiving the draft.
    organization_id: i64,
    /// Actor user ID recorded in the audit trail.
    actor_user_id: i64,
    /// Path to the workflow JSON bundle.
    file: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    let raw = std::fs::read_to_string(&file)?;
    match import_workflow(organization_id, actor_user_id, &raw, None).await? {
        ImportOutcome::Imported(wf) => {
            console.success(format!(
                "Imported draft workflow #{} (`{}`)",
                wf.id, wf.name
            ));
            Ok(())
        }
        ImportOutcome::ValidationFailed(issues) => {
            for issue in &issues {
                console.error(format!(
                    "[{}] {}: {}",
                    issue.code, issue.path, issue.message
                ));
            }
            Err(laravel::Error::msg("workflow import validation failed"))
        }
    }
}

/// Dispatch an execution of a published workflow from the CLI.
#[command("workflow:execute")]
pub async fn cli_workflow_execute(
    organization_id: i64,
    workflow_id: i64,
    actor_user_id: i64,
    #[arg(long, default_value = "{}")] input: String,
    console: &mut Console,
) -> laravel::Result<()> {
    workflow_execute(organization_id, workflow_id, actor_user_id, input, console).await
}

/// Dispatch an execution of a published workflow from the CLI.
#[command("automation:workflow-execute")]
pub async fn workflow_execute(
    /// Organization ID owning the workflow.
    organization_id: i64,
    /// Published workflow ID to execute.
    workflow_id: i64,
    /// Actor user ID recorded in the audit trail.
    actor_user_id: i64,
    /// Optional JSON input payload.
    #[arg(long, default_value = "{}")]
    input: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let payload: Value = serde_json::from_str(&input)
        .map_err(|e| laravel::Error::msg(format!("invalid --input JSON: {e}")))?;

    match execute_workflow(organization_id, workflow_id, actor_user_id, payload).await? {
        ExecuteOutcome::NotFound => Err(laravel::Error::msg("workflow not found")),
        ExecuteOutcome::NotPublished => {
            Err(laravel::Error::msg("workflow has no published version"))
        }
        ExecuteOutcome::Started(exec) => {
            console.success(format!(
                "Started execution #{} (status: {})",
                exec.id, exec.status
            ));
            Ok(())
        }
    }
}

/// Rotate an organization's vaulted credential to a new encrypted version.
#[command("credentials:rotate")]
pub async fn cli_credentials_rotate(
    organization_id: i64,
    credential_id: i64,
    actor_user_id: i64,
    #[arg(long)] secret: String,
    console: &mut Console,
) -> laravel::Result<()> {
    credentials_rotate(
        organization_id,
        credential_id,
        actor_user_id,
        secret,
        console,
    )
    .await
}

/// Rotate an organization's vaulted credential to a new encrypted version.
#[command("automation:credentials-rotate")]
pub async fn credentials_rotate(
    /// Organization ID owning the credential.
    organization_id: i64,
    /// Credential ID to rotate.
    credential_id: i64,
    /// Actor user ID recorded in the audit trail.
    actor_user_id: i64,
    /// New plaintext secret value (encrypted before persistence).
    #[arg(long)]
    secret: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let Some(cred) =
        vault::rotate_credential(organization_id, credential_id, actor_user_id, &secret).await?
    else {
        return Err(laravel::Error::msg(
            "credential not found or already revoked for organization",
        ));
    };
    console.success(format!(
        "Rotated credential #{} (`{}`) to version {}",
        cred.id, cred.name, cred.current_version
    ));
    Ok(())
}

/// Scaffold a custom Rust `AutomationNode` implementation.
#[command("make:node")]
pub async fn cli_make_node(
    name: String,
    #[arg(long)] output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    make_node(name, output, console).await
}

/// Scaffold a custom Rust `AutomationNode` implementation.
#[command("automation:make-node")]
pub async fn make_node(
    /// PascalCase node struct name, e.g. `EnrichCustomerNode`.
    name: String,
    /// Optional output file path (prints to stdout if omitted).
    #[arg(long)]
    output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    let clean = sanitize_ident(&name);
    let node_id = format!("custom.{}", to_snake(&clean));
    let code = format!(
        r#"use app::automation::sdk::prelude::*;
use serde_json::{{Value, json}};

pub struct {clean};

impl AutomationNode for {clean} {{
    fn descriptor(&self) -> NodeDescriptor {{
        NodeDescriptor {{
            id: "{node_id}".into(),
            name: "{clean}".into(),
            category: "custom".into(),
            description: "Custom automation node.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({{ "type": "object", "properties": {{}} }}),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
            default_timeout_seconds: 15,
        }}
    }}

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {{
        Box::pin(async move {{
            let _resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            Ok(NodeOutput::primary(input))
        }})
    }}
}}
"#
    );

    if let Some(path) = output {
        std::fs::write(&path, &code)?;
        console.success(format!("Scaffolded `{clean}` at {}", path.display()));
    } else {
        console.line(code);
    }
    Ok(())
}

/// Scaffold a custom Rust trigger `AutomationNode` implementation.
#[command("make:trigger")]
pub async fn cli_make_trigger(
    name: String,
    #[arg(long)] output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    make_trigger(name, output, console).await
}

/// Scaffold a custom Rust trigger `AutomationNode` implementation.
#[command("automation:make-trigger")]
pub async fn make_trigger(
    /// PascalCase trigger struct name, e.g. `OrderPaidTrigger`.
    name: String,
    /// Optional output file path (prints to stdout if omitted).
    #[arg(long)]
    output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    let clean = sanitize_ident(&name);
    let trigger_id = format!("trigger.{}", to_snake(&clean));
    let code = format!(
        r#"use app::automation::sdk::prelude::*;
use serde_json::{{Value, json}};

pub struct {clean};

impl AutomationNode for {clean} {{
    fn descriptor(&self) -> NodeDescriptor {{
        NodeDescriptor {{
            id: "{trigger_id}".into(),
            name: "{clean}".into(),
            category: "trigger".into(),
            description: "Custom automation trigger.".into(),
            version: 1,
            input_ports: vec![],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({{ "type": "object", "properties": {{}} }}),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
            default_timeout_seconds: 10,
        }}
    }}

    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        _config: Value,
        input: Value,
    ) -> NodeFuture<'a> {{
        Box::pin(async move {{ Ok(NodeOutput::primary(input)) }})
    }}
}}
"#
    );

    if let Some(path) = output {
        std::fs::write(&path, &code)?;
        console.success(format!(
            "Scaffolded trigger `{clean}` at {}",
            path.display()
        ));
    } else {
        console.line(code);
    }
    Ok(())
}

/// Scaffold an SSRF-protected external API integration node.
#[command("make:integration")]
pub async fn cli_make_integration(
    /// PascalCase integration struct name, e.g. `StripeChargeNode`.
    name: String,
    /// Optional output file path (prints to stdout if omitted).
    #[arg(long)]
    output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    let clean = sanitize_ident(&name);
    let integration_id = format!("integration.{}", to_snake(&clean));
    let code = format!(
        r#"use std::time::Duration;
use app::automation::sdk::prelude::*;
use app::automation::security::ssrf;
use app::support::vault;
use serde_json::{{Value, json}};

pub struct {clean};

impl AutomationNode for {clean} {{
    fn descriptor(&self) -> NodeDescriptor {{
        NodeDescriptor {{
            id: "{integration_id}".into(),
            name: "{clean}".into(),
            category: "integration".into(),
            description: "SSRF-protected external API integration using vaulted credentials.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({{
                "type": "object",
                "required": ["url"],
                "properties": {{ "url": {{ "type": "string" }} }}
            }}),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: RetryPolicy {{ max_attempts: 3, backoff_seconds: vec![5, 15] }},
            default_timeout_seconds: 15,
        }}
    }}

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {{
        Box::pin(async move {{
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let url = resolved.get("url").and_then(Value::as_str)
                .ok_or_else(|| NodeExecError::Fatal("`url` is required".into()))?;
            let cred_id = ctx.credential_id
                .ok_or_else(|| NodeExecError::Fatal("vaulted credential_id required".into()))?;
            let secret = vault::decrypt_for_organization(ctx.organization_id, cred_id)
                .await
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?
                .ok_or_else(|| NodeExecError::Fatal("credential not found or revoked".into()))?;

            let allowlist = ssrf::allowlist_from_env();
            let client = ssrf::build_pinned_client(url, Duration::from_secs(15), &allowlist)
                .await
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let resp = client
                .get(url)
                .header("Authorization", format!("Bearer {{}}", secret.expose()))
                .await
                .map_err(|e| NodeExecError::Retryable(e.to_string()))?;
            Ok(NodeOutput::primary(json!({{ "status": resp.status().as_u16() }})))
        }})
    }}
}}
"#
    );

    if let Some(path) = output {
        std::fs::write(&path, &code)?;
        console.success(format!(
            "Scaffolded integration `{clean}` at {}",
            path.display()
        ));
    } else {
        console.line(code);
    }
    Ok(())
}

/// Scaffold a valid declarative v1 workflow JSON bundle.
#[command("make:workflow")]
pub async fn cli_make_workflow(
    /// Workflow name, e.g. `CustomerOnboarding`.
    name: String,
    /// Optional output file path (prints to stdout if omitted).
    #[arg(long)]
    output: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<()> {
    let bundle = crate::actions::workflows::WorkflowExportBundle {
        format_version: 1,
        name: name.trim().to_string(),
        description: Some("Declarative Laravel Rust Automation workflow v1.".into()),
        definition: default_draft_definition(),
    };
    let json = serde_json::to_string_pretty(&bundle)?;
    if let Some(path) = output {
        std::fs::write(&path, &json)?;
        console.success(format!(
            "Scaffolded workflow `{name}` at {}",
            path.display()
        ));
    } else {
        console.line(json);
    }
    Ok(())
}

/// Create a consistent PostgreSQL backup dump using `pg_dump` (fails honestly if `pg_dump` is unavailable).
#[command("backup")]
pub async fn cli_backup(
    /// Output `.dump` path.
    #[arg(long, default_value = "automation_backup.dump")]
    output: PathBuf,
    console: &mut Console,
) -> laravel::Result<()> {
    let db_url = std::env::var("DATABASE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            "postgres://automation:automation@127.0.0.1:5439/laravel_rust_automation".into()
        });

    let status = Command::new("pg_dump")
        .args(["--format=custom", "--no-owner", "--file"])
        .arg(&output)
        .arg(&db_url)
        .status()
        .map_err(|e| {
            laravel::Error::msg(format!(
                "failed to invoke `pg_dump` (ensure PostgreSQL client tools are installed on PATH): {e}"
            ))
        })?;

    if !status.success() {
        return Err(laravel::Error::msg(format!(
            "`pg_dump` exited with status {status}"
        )));
    }

    console.success(format!(
        "PostgreSQL backup written to {} (remember to back up APP_KEY separately).",
        output.display()
    ));
    Ok(())
}

fn sanitize_ident(raw: &str) -> String {
    let mut out: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert_str(0, "Custom");
    }
    out
}

fn to_snake(ident: &str) -> String {
    let mut out = String::new();
    for (idx, ch) in ident.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if idx > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}
