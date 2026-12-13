//! Built-in M5 Production Connectors (`FR-502`–`FR-505`, `SEC-501`):
//! - `comm.email` (native `laravel::mail`)
//! - `db.postgres_query` (parameterized read-only `SELECT`, row cap 200, blocks platform internal DB)
//! - `db.redis_command` (allowlisted safe commands only: GET, SET, DEL, EXPIRE, EXISTS, TTL)
//! - `integration.github` (SSRF-protected GitHub REST v3)
//! - `integration.slack` (SSRF-protected Slack Web API)
//! - `integration.google_sheets` (SSRF-protected Google Sheets API v4)

use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::automation::expressions::resolve_value;
use crate::automation::graph::RetryPolicy;
use crate::automation::runtime::{
    AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture, NodeOutput,
    PortDescriptor, SideEffectClass,
};
use crate::automation::security::ssrf;
use crate::support::vault;

pub const MAX_PG_QUERY_ROWS: usize = 200;
pub const MAX_REDIS_VALUE_BYTES: usize = 64 * 1024;

fn default_external_retry() -> RetryPolicy {
    RetryPolicy {
        max_attempts: 3,
        backoff_seconds: vec![5, 15],
    }
}

async fn resolve_vault_secret(
    ctx: &NodeExecutionContext,
) -> Result<vault::VaultSecret, NodeExecError> {
    let cred_id = ctx.credential_id.ok_or_else(|| {
        NodeExecError::Fatal("this connector requires an organization-scoped credential_id".into())
    })?;
    vault::decrypt_for_organization(ctx.organization_id, cred_id)
        .await
        .map_err(|e| NodeExecError::Fatal(format!("credential error: {e}")))?
        .ok_or_else(|| {
            NodeExecError::Fatal(
                "referenced credential is missing or revoked for this organization".into(),
            )
        })
}

async fn ssrf_json_request(
    ctx: &NodeExecutionContext,
    method: &str,
    url: &str,
    bearer_token: &str,
    extra_headers: &[(&str, &str)],
    body: Option<Value>,
) -> Result<(u16, Value), NodeExecError> {
    let allowlist = ssrf::allowlist_from_env();
    let timeout = Duration::from_secs(u64::from(ctx.timeout_seconds.clamp(1, 60)));
    let client = ssrf::build_pinned_client(url, timeout, &allowlist)
        .await
        .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

    let mut req = match method {
        "GET" => client.get(url),
        "POST" => client.post(url),
        "PUT" => client.put(url),
        "PATCH" => client.patch(url),
        "DELETE" => client.delete(url),
        other => {
            return Err(NodeExecError::Fatal(format!(
                "unsupported HTTP method `{other}`"
            )));
        }
    };

    req = req
        .header("Authorization", format!("Bearer {bearer_token}"))
        .header("User-Agent", "laravel-rust-automation/0.1");

    for (k, v) in extra_headers {
        req = req.header(k, v);
    }

    if matches!(method, "POST" | "PUT" | "PATCH" | "DELETE") {
        req = req.header("Idempotency-Key", &ctx.idempotency_key);
    }

    if let Some(payload) = body {
        req = req.json(payload);
    }

    let response = req
        .await
        .map_err(|e| NodeExecError::Retryable(format!("connector transport failed: {e}")))?;
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        return Err(NodeExecError::Fatal(format!(
            "HTTP redirect ({status}) blocked by SSRF policy"
        )));
    }
    if status == 429 || status >= 500 {
        return Err(NodeExecError::Retryable(format!(
            "upstream returned transient HTTP {status}"
        )));
    }
    if status >= 400 {
        return Err(NodeExecError::Fatal(format!(
            "upstream rejected request with HTTP {status}"
        )));
    }

    let text = response.text();
    let parsed =
        serde_json::from_str::<Value>(&text).unwrap_or_else(|_| Value::String(text.into_owned()));
    Ok((status, parsed))
}

// ---------------------------------------------------------------------------
// 1. comm.email (v1) — Native `laravel::mail`
// ---------------------------------------------------------------------------

pub struct EmailNode;

impl AutomationNode for EmailNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "comm.email".into(),
            name: "Send Email".into(),
            category: "communication".into(),
            description: "Sends a transactional email using native Laravel for Rust mailers."
                .into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["to", "subject", "body"],
                "properties": {
                    "to": { "type": "string" },
                    "subject": { "type": "string" },
                    "body": { "type": "string" },
                    "html": { "type": "string" }
                }
            }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: default_external_retry(),
            default_timeout_seconds: 15,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

            let to = resolved
                .get("to")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| s.contains('@'))
                .ok_or_else(|| {
                    NodeExecError::Fatal("`comm.email` requires a valid `to` email address".into())
                })?;

            let subject = resolved
                .get("subject")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    NodeExecError::Fatal("`comm.email` requires a non-empty `subject`".into())
                })?;

            let body = resolved
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or_default();

            let mut msg = laravel::mail::Message::new().subject(subject).text(body);

            if let Some(html) = resolved.get("html").and_then(Value::as_str)
                && !html.trim().is_empty()
            {
                msg = msg.html(html);
            }

            laravel::mail::to(to)
                .send(msg)
                .await
                .map_err(|e| NodeExecError::Retryable(format!("mail send failed: {e}")))?;

            Ok(NodeOutput::primary(json!({
                "sent": true,
                "to": to,
                "subject": subject,
            })))
        })
    }
}

// ---------------------------------------------------------------------------
// 2. db.postgres_query (v1) — Read-only parameterized external PostgreSQL
// ---------------------------------------------------------------------------

pub struct PostgresQueryNode;

pub fn validate_readonly_postgres_sql(sql: &str) -> Result<(), String> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err("SQL query cannot be empty".into());
    }
    // Reject multiple statements via semicolon anywhere except optional trailing semicolon.
    let without_trailing = trimmed.trim_end_matches(';').trim();
    if without_trailing.contains(';') {
        return Err("multiple SQL statements are forbidden".into());
    }
    let upper = without_trailing.to_ascii_uppercase();
    if !(upper.starts_with("SELECT ") || upper.starts_with("WITH ")) {
        return Err("only read-only SELECT queries are permitted in `db.postgres_query`".into());
    }
    for forbidden in [
        "INSERT ",
        "UPDATE ",
        "DELETE ",
        "DROP ",
        "ALTER ",
        "TRUNCATE ",
        "CREATE ",
        "GRANT ",
        "REVOKE ",
        "COPY ",
        "CALL ",
        "DO ",
        "SET ",
    ] {
        if upper.contains(forbidden) {
            return Err(format!(
                "forbidden SQL keyword `{}` detected in read-only query",
                forbidden.trim()
            ));
        }
    }
    Ok(())
}

fn is_internal_platform_db(dsn: &str) -> bool {
    let normalized = dsn.trim();
    if let Ok(internal) = std::env::var("DATABASE_URL")
        && !internal.trim().is_empty()
        && normalized == internal.trim()
    {
        return true;
    }
    // Block the platform's own internal database name (default `laravel_rust_automation` or `DB_DATABASE`).
    let platform_db = std::env::var("DB_DATABASE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "laravel_rust_automation".to_string());
    normalized.contains(&format!("/{platform_db}"))
        || normalized.contains(&format!("dbname={platform_db}"))
}

impl AutomationNode for PostgresQueryNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "db.postgres_query".into(),
            name: "PostgreSQL Query (Read-Only)".into(),
            category: "database".into(),
            description: "Executes a parameterized read-only SELECT query against an external vaulted PostgreSQL database (max 200 rows; blocks platform internal DB).".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["sql"],
                "properties": {
                    "sql": { "type": "string" },
                    "params": { "type": "array" },
                    "max_rows": { "type": "integer", "minimum": 1, "maximum": 200, "default": 100 }
                }
            }),
            side_effect: SideEffectClass::ReadOnlyExternal,
            default_retry: default_external_retry(),
            default_timeout_seconds: 15,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

            let sql = resolved.get("sql").and_then(Value::as_str).ok_or_else(|| {
                NodeExecError::Fatal("`db.postgres_query` requires a `sql` string".into())
            })?;

            validate_readonly_postgres_sql(sql).map_err(NodeExecError::Fatal)?;

            let secret = resolve_vault_secret(ctx).await?;
            let dsn = secret.expose().trim();

            if is_internal_platform_db(dsn) {
                return Err(NodeExecError::Fatal(
                    "access to the platform internal PostgreSQL database is forbidden".into(),
                ));
            }

            let max_rows = resolved
                .get("max_rows")
                .and_then(Value::as_u64)
                .map(|n| usize::try_from(n).unwrap_or(100))
                .unwrap_or(100)
                .clamp(1, MAX_PG_QUERY_ROWS);

            let param_strings: Vec<String> = resolved
                .get("params")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            other => other.to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();

            let (client, connection) = tokio_postgres::connect(dsn, tokio_postgres::NoTls)
                .await
                .map_err(|e| NodeExecError::Retryable(format!("postgres connect failed: {e}")))?;

            tokio::spawn(async move {
                let _ = connection.await;
            });

            // Enforce read-only transaction and statement timeout at the DB level as defense-in-depth.
            let _ = client
                .batch_execute(
                    "SET default_transaction_read_only = on; SET statement_timeout = '5000ms';",
                )
                .await;

            let param_refs: Vec<&(dyn tokio_postgres::types::ToSql + Sync)> = param_strings
                .iter()
                .map(|s| s as &(dyn tokio_postgres::types::ToSql + Sync))
                .collect();

            let rows = client
                .query(sql, &param_refs)
                .await
                .map_err(|e| NodeExecError::Fatal(format!("postgres query error: {e}")))?;

            let mut out_rows = Vec::with_capacity(rows.len().min(max_rows));
            for row in rows.into_iter().take(max_rows) {
                let mut obj = Map::new();
                for (i, col) in row.columns().iter().enumerate() {
                    let val = if let Ok(v) = row.try_get::<_, Option<String>>(i) {
                        v.map(Value::String).unwrap_or(Value::Null)
                    } else if let Ok(v) = row.try_get::<_, Option<i64>>(i) {
                        v.map(Value::from).unwrap_or(Value::Null)
                    } else if let Ok(v) = row.try_get::<_, Option<i32>>(i) {
                        v.map(Value::from).unwrap_or(Value::Null)
                    } else if let Ok(v) = row.try_get::<_, Option<bool>>(i) {
                        v.map(Value::from).unwrap_or(Value::Null)
                    } else if let Ok(v) = row.try_get::<_, Option<f64>>(i) {
                        v.and_then(serde_json::Number::from_f64)
                            .map(Value::Number)
                            .unwrap_or(Value::Null)
                    } else {
                        Value::Null
                    };
                    obj.insert(col.name().to_string(), val);
                }
                out_rows.push(Value::Object(obj));
            }

            Ok(NodeOutput::primary(json!({
                "row_count": out_rows.len(),
                "rows": out_rows,
            })))
        })
    }
}

// ---------------------------------------------------------------------------
// 3. db.redis_command (v1) — Allowlisted safe Redis commands only
// ---------------------------------------------------------------------------

pub struct RedisCommandNode;

impl AutomationNode for RedisCommandNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "db.redis_command".into(),
            name: "Redis Command".into(),
            category: "database".into(),
            description: "Executes allowlisted safe Redis commands (GET, SET, DEL, EXPIRE, EXISTS, TTL) against a vaulted Redis URL.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["command", "key"],
                "properties": {
                    "command": { "type": "string", "enum": ["GET", "SET", "DEL", "EXPIRE", "EXISTS", "TTL"] },
                    "key": { "type": "string" },
                    "value": { "type": "string" },
                    "ttl_seconds": { "type": "integer", "minimum": 1, "maximum": 86400 }
                }
            }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: default_external_retry(),
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

            let cmd = resolved
                .get("command")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_uppercase())
                .ok_or_else(|| {
                    NodeExecError::Fatal("`db.redis_command` requires a `command`".into())
                })?;

            if !matches!(
                cmd.as_str(),
                "GET" | "SET" | "DEL" | "EXPIRE" | "EXISTS" | "TTL"
            ) {
                return Err(NodeExecError::Fatal(format!(
                    "Redis command `{cmd}` is not on the security allowlist"
                )));
            }

            let key = resolved
                .get("key")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 256)
                .ok_or_else(|| {
                    NodeExecError::Fatal(
                        "`db.redis_command` requires a `key` (1..=256 chars)".into(),
                    )
                })?;

            let secret = resolve_vault_secret(ctx).await?;
            let client = redis::Client::open(secret.expose().trim())
                .map_err(|e| NodeExecError::Fatal(format!("invalid Redis URL: {e}")))?;
            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| NodeExecError::Retryable(format!("Redis connect failed: {e}")))?;

            let result: Value = match cmd.as_str() {
                "GET" => {
                    let v: Option<String> = redis::cmd("GET")
                        .arg(key)
                        .query_async(&mut conn)
                        .await
                        .map_err(|e| NodeExecError::Retryable(e.to_string()))?;
                    v.map(Value::String).unwrap_or(Value::Null)
                }
                "SET" => {
                    let val = resolved
                        .get("value")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            NodeExecError::Fatal("`SET` requires a string `value`".into())
                        })?;
                    if val.len() > MAX_REDIS_VALUE_BYTES {
                        return Err(NodeExecError::Fatal(format!(
                            "Redis value exceeds {MAX_REDIS_VALUE_BYTES} bytes"
                        )));
                    }
                    let mut c = redis::cmd("SET");
                    c.arg(key).arg(val);
                    if let Some(ttl) = resolved.get("ttl_seconds").and_then(Value::as_u64) {
                        c.arg("EX").arg(ttl.clamp(1, 86_400));
                    }
                    let ok: String = c
                        .query_async(&mut conn)
                        .await
                        .map_err(|e| NodeExecError::Retryable(e.to_string()))?;
                    Value::String(ok)
                }
                "DEL" => {
                    let n: i64 = redis::cmd("DEL")
                        .arg(key)
                        .query_async(&mut conn)
                        .await
                        .map_err(|e| NodeExecError::Retryable(e.to_string()))?;
                    Value::from(n)
                }
                "EXPIRE" => {
                    let ttl = resolved
                        .get("ttl_seconds")
                        .and_then(Value::as_u64)
                        .unwrap_or(60)
                        .clamp(1, 86_400);
                    let n: i64 = redis::cmd("EXPIRE")
                        .arg(key)
                        .arg(ttl)
                        .query_async(&mut conn)
                        .await
                        .map_err(|e| NodeExecError::Retryable(e.to_string()))?;
                    Value::from(n == 1)
                }
                "EXISTS" => {
                    let n: i64 = redis::cmd("EXISTS")
                        .arg(key)
                        .query_async(&mut conn)
                        .await
                        .map_err(|e| NodeExecError::Retryable(e.to_string()))?;
                    Value::from(n > 0)
                }
                "TTL" => {
                    let n: i64 = redis::cmd("TTL")
                        .arg(key)
                        .query_async(&mut conn)
                        .await
                        .map_err(|e| NodeExecError::Retryable(e.to_string()))?;
                    Value::from(n)
                }
                _ => unreachable!(),
            };

            Ok(NodeOutput::primary(json!({
                "command": cmd,
                "key": key,
                "result": result,
            })))
        })
    }
}

// ---------------------------------------------------------------------------
// 4. integration.github (v1)
// ---------------------------------------------------------------------------

pub struct GitHubNode;

impl AutomationNode for GitHubNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "integration.github".into(),
            name: "GitHub".into(),
            category: "integration".into(),
            description: "Interacts with GitHub REST API v3 (create_issue, get_repo, list_issues, create_comment) with SSRF protection and vaulted token.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["operation", "owner", "repo"],
                "properties": {
                    "operation": { "type": "string", "enum": ["create_issue", "get_repo", "list_issues", "create_comment"] },
                    "owner": { "type": "string" },
                    "repo": { "type": "string" },
                    "title": { "type": "string" },
                    "body": { "type": "string" },
                    "issue_number": { "type": "integer" },
                    "base_url": { "type": "string", "default": "https://api.github.com" }
                }
            }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: default_external_retry(),
            default_timeout_seconds: 15,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let secret = resolve_vault_secret(ctx).await?;

            let base_url = resolved
                .get("base_url")
                .and_then(Value::as_str)
                .unwrap_or("https://api.github.com")
                .trim_end_matches('/');
            let owner = resolved
                .get("owner")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`integration.github` requires `owner`".into())
                })?;
            let repo = resolved
                .get("repo")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`integration.github` requires `repo`".into())
                })?;
            let op = resolved
                .get("operation")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`integration.github` requires `operation`".into())
                })?;

            let headers = [
                ("Accept", "application/vnd.github+json"),
                ("X-GitHub-Api-Version", "2022-11-28"),
            ];

            let (status, data) = match op {
                "get_repo" => {
                    ssrf_json_request(
                        ctx,
                        "GET",
                        &format!("{base_url}/repos/{owner}/{repo}"),
                        secret.expose(),
                        &headers,
                        None,
                    )
                    .await?
                }
                "list_issues" => {
                    ssrf_json_request(
                        ctx,
                        "GET",
                        &format!("{base_url}/repos/{owner}/{repo}/issues"),
                        secret.expose(),
                        &headers,
                        None,
                    )
                    .await?
                }
                "create_issue" => {
                    let title = resolved
                        .get("title")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            NodeExecError::Fatal("`create_issue` requires `title`".into())
                        })?;
                    let body = resolved.get("body").and_then(Value::as_str).unwrap_or("");
                    ssrf_json_request(
                        ctx,
                        "POST",
                        &format!("{base_url}/repos/{owner}/{repo}/issues"),
                        secret.expose(),
                        &headers,
                        Some(json!({ "title": title, "body": body })),
                    )
                    .await?
                }
                "create_comment" => {
                    let issue_number = resolved
                        .get("issue_number")
                        .and_then(Value::as_i64)
                        .ok_or_else(|| {
                            NodeExecError::Fatal("`create_comment` requires `issue_number`".into())
                        })?;
                    let body = resolved
                        .get("body")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            NodeExecError::Fatal("`create_comment` requires `body`".into())
                        })?;
                    ssrf_json_request(
                        ctx,
                        "POST",
                        &format!("{base_url}/repos/{owner}/{repo}/issues/{issue_number}/comments"),
                        secret.expose(),
                        &headers,
                        Some(json!({ "body": body })),
                    )
                    .await?
                }
                other => {
                    return Err(NodeExecError::Fatal(format!(
                        "unsupported GitHub operation `{other}`"
                    )));
                }
            };

            Ok(NodeOutput::primary(json!({
                "status": status,
                "operation": op,
                "data": data,
            })))
        })
    }
}

// ---------------------------------------------------------------------------
// 5. integration.slack (v1)
// ---------------------------------------------------------------------------

pub struct SlackNode;

impl AutomationNode for SlackNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "integration.slack".into(),
            name: "Slack".into(),
            category: "integration".into(),
            description:
                "Sends messages or lists channels through Slack Web API with vaulted Bot Token."
                    .into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["operation"],
                "properties": {
                    "operation": { "type": "string", "enum": ["post_message", "list_channels"] },
                    "channel": { "type": "string" },
                    "text": { "type": "string" },
                    "base_url": { "type": "string", "default": "https://slack.com/api" }
                }
            }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: default_external_retry(),
            default_timeout_seconds: 15,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let secret = resolve_vault_secret(ctx).await?;
            let base_url = resolved
                .get("base_url")
                .and_then(Value::as_str)
                .unwrap_or("https://slack.com/api")
                .trim_end_matches('/');
            let op = resolved
                .get("operation")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`integration.slack` requires `operation`".into())
                })?;

            let (status, data) = match op {
                "post_message" => {
                    let channel =
                        resolved
                            .get("channel")
                            .and_then(Value::as_str)
                            .ok_or_else(|| {
                                NodeExecError::Fatal("`post_message` requires `channel`".into())
                            })?;
                    let text = resolved
                        .get("text")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            NodeExecError::Fatal("`post_message` requires `text`".into())
                        })?;
                    ssrf_json_request(
                        ctx,
                        "POST",
                        &format!("{base_url}/chat.postMessage"),
                        secret.expose(),
                        &[],
                        Some(json!({ "channel": channel, "text": text })),
                    )
                    .await?
                }
                "list_channels" => {
                    ssrf_json_request(
                        ctx,
                        "GET",
                        &format!("{base_url}/conversations.list"),
                        secret.expose(),
                        &[],
                        None,
                    )
                    .await?
                }
                other => {
                    return Err(NodeExecError::Fatal(format!(
                        "unsupported Slack operation `{other}`"
                    )));
                }
            };

            Ok(NodeOutput::primary(json!({
                "status": status,
                "operation": op,
                "data": data,
            })))
        })
    }
}

// ---------------------------------------------------------------------------
// 6. integration.google_sheets (v1)
// ---------------------------------------------------------------------------

pub struct GoogleSheetsNode;

impl AutomationNode for GoogleSheetsNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "integration.google_sheets".into(),
            name: "Google Sheets".into(),
            category: "integration".into(),
            description: "Reads ranges or appends rows in Google Sheets API v4 using a vaulted OAuth2 access token.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["operation", "spreadsheet_id", "range"],
                "properties": {
                    "operation": { "type": "string", "enum": ["read_range", "append_row"] },
                    "spreadsheet_id": { "type": "string" },
                    "range": { "type": "string" },
                    "values": { "type": "array" },
                    "base_url": { "type": "string", "default": "https://sheets.googleapis.com/v4" }
                }
            }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: default_external_retry(),
            default_timeout_seconds: 15,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        _input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let secret = resolve_vault_secret(ctx).await?;
            // Support either a raw Bearer token or an OAuth2TokenBundle JSON payload in the vault.
            let access_token = serde_json::from_str::<vault::OAuth2TokenBundle>(secret.expose())
                .map(|b| b.access_token)
                .unwrap_or_else(|_| secret.expose().to_string());

            let base_url = resolved
                .get("base_url")
                .and_then(Value::as_str)
                .unwrap_or("https://sheets.googleapis.com/v4")
                .trim_end_matches('/');
            let sheet_id = resolved
                .get("spreadsheet_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal(
                        "`integration.google_sheets` requires `spreadsheet_id`".into(),
                    )
                })?;
            let range = resolved
                .get("range")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`integration.google_sheets` requires `range`".into())
                })?;
            let op = resolved
                .get("operation")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`integration.google_sheets` requires `operation`".into())
                })?;

            let (status, data) = match op {
                "read_range" => {
                    ssrf_json_request(
                        ctx,
                        "GET",
                        &format!("{base_url}/spreadsheets/{sheet_id}/values/{range}"),
                        &access_token,
                        &[],
                        None,
                    )
                    .await?
                }
                "append_row" => {
                    let row = resolved
                        .get("values")
                        .and_then(Value::as_array)
                        .ok_or_else(|| {
                            NodeExecError::Fatal("`append_row` requires a `values` array".into())
                        })?;
                    ssrf_json_request(
                        ctx,
                        "POST",
                        &format!(
                            "{base_url}/spreadsheets/{sheet_id}/values/{range}:append?valueInputOption=USER_ENTERED"
                        ),
                        &access_token,
                        &[],
                        Some(json!({ "values": [row] })),
                    )
                    .await?
                }
                other => {
                    return Err(NodeExecError::Fatal(format!(
                        "unsupported Google Sheets operation `{other}`"
                    )));
                }
            };

            Ok(NodeOutput::primary(json!({
                "status": status,
                "operation": op,
                "data": data,
            })))
        })
    }
}
