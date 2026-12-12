//! Built-in M2 Automation Nodes:
//! - `trigger.manual` (v1)
//! - `data.set_fields` (v1)
//! - `data.json_transform` (v1)
//! - `logic.if` (v1)
//! - `network.http_request` (v1 — DNS-pinned SSRF-safe + idempotency + vaulted credentials)

use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::automation::expressions::{eval_expression, is_truthy, resolve_value};
use crate::automation::graph::RetryPolicy;
use crate::automation::runtime::{
    AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture, NodeOutput,
    PortDescriptor, SideEffectClass,
};
use crate::automation::security::ssrf;
use crate::support::vault;

pub const MAX_HTTP_RESPONSE_BYTES: usize = 1024 * 1024;

// ---------------------------------------------------------------------------
// 1. trigger.manual (v1)
// ---------------------------------------------------------------------------

pub struct ManualTriggerNode;

impl AutomationNode for ManualTriggerNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "trigger.manual".into(),
            name: "Manual Trigger".into(),
            category: "trigger".into(),
            description: "Starts a workflow manually with an optional JSON input payload.".into(),
            version: 1,
            input_ports: vec![],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "properties": {
                    "default_input": { "type": "object" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy {
                max_attempts: 1,
                backoff_seconds: vec![1],
            },
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let output = if !input.is_null() {
                input
            } else if let Some(default_input) = config.get("default_input") {
                resolve_value(default_input, &ctx.scope)
                    .map_err(|e| NodeExecError::Fatal(e.to_string()))?
            } else {
                json!({})
            };
            Ok(NodeOutput::primary(output))
        })
    }
}

// ---------------------------------------------------------------------------
// 2. data.set_fields (v1)
// ---------------------------------------------------------------------------

pub struct SetFieldsNode;

impl AutomationNode for SetFieldsNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "data.set_fields".into(),
            name: "Set Fields".into(),
            category: "data".into(),
            description: "Sets or merges evaluated fields onto the current JSON payload.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["fields"],
                "properties": {
                    "fields": { "type": "object" },
                    "keep_existing": { "type": "boolean", "default": true }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy {
                max_attempts: 1,
                backoff_seconds: vec![1],
            },
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let keep_existing = config
                .get("keep_existing")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let mut result = if keep_existing {
                input.as_object().cloned().unwrap_or_default()
            } else {
                Map::new()
            };

            let fields = config
                .get("fields")
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`data.set_fields` requires a `fields` object".into())
                })?;

            for (key, raw_value) in fields {
                let evaluated = resolve_value(raw_value, &ctx.scope)
                    .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
                result.insert(key.clone(), evaluated);
            }

            Ok(NodeOutput::primary(Value::Object(result)))
        })
    }
}

// ---------------------------------------------------------------------------
// 3. data.json_transform (v1)
// ---------------------------------------------------------------------------

pub struct JsonTransformNode;

impl AutomationNode for JsonTransformNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "data.json_transform".into(),
            name: "JSON Transform".into(),
            category: "data".into(),
            description: "Projects and reshapes data using a declarative JSON template.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["template"],
                "properties": {
                    "template": {}
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy {
                max_attempts: 1,
                backoff_seconds: vec![1],
            },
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
            let template = config.get("template").ok_or_else(|| {
                NodeExecError::Fatal("`data.json_transform` requires a `template` field".into())
            })?;
            let resolved = resolve_value(template, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            Ok(NodeOutput::primary(resolved))
        })
    }
}

// ---------------------------------------------------------------------------
// 4. logic.if (v1)
// ---------------------------------------------------------------------------

pub struct IfNode;

impl AutomationNode for IfNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "logic.if".into(),
            name: "IF Condition".into(),
            category: "flow".into(),
            description: "Routes execution to the `true` or `false` branch based on an expression."
                .into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![
                PortDescriptor::new("true", "True"),
                PortDescriptor::new("false", "False"),
            ],
            config_schema: json!({
                "type": "object",
                "required": ["condition"],
                "properties": {
                    "condition": { "type": "string" }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy {
                max_attempts: 1,
                backoff_seconds: vec![1],
            },
            default_timeout_seconds: 10,
        }
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let raw_cond = config
                .get("condition")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`logic.if` requires a string `condition`".into())
                })?;

            let trimmed = raw_cond.trim();
            let evaluated = if trimmed.starts_with("{{") && trimmed.ends_with("}}") {
                resolve_value(&Value::String(trimmed.to_string()), &ctx.scope)
            } else {
                eval_expression(trimmed, &ctx.scope)
            }
            .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

            let matched = is_truthy(&evaluated);
            let port = if matched { "true" } else { "false" };

            Ok(NodeOutput::on_port(
                port,
                json!({
                    "matched": matched,
                    "input": input,
                }),
            ))
        })
    }
}

// ---------------------------------------------------------------------------
// 5. network.http_request (v1) — DNS-pinned SSRF-safe HTTP client
// ---------------------------------------------------------------------------

pub struct HttpRequestNode;

impl AutomationNode for HttpRequestNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "network.http_request".into(),
            name: "HTTP Request".into(),
            category: "network".into(),
            description: "Executes an SSRF-protected outbound HTTP request with optional vaulted credential injection and deterministic idempotency keys.".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["url"],
                "properties": {
                    "method": { "type": "string", "enum": ["GET", "POST", "PUT", "PATCH", "DELETE"], "default": "GET" },
                    "url": { "type": "string" },
                    "headers": { "type": "object" },
                    "body": {},
                    "auth_header": { "type": "string", "default": "Authorization" },
                    "auth_prefix": { "type": "string", "default": "Bearer " },
                    "send_idempotency_key": { "type": "boolean" }
                }
            }),
            side_effect: SideEffectClass::MutatingExternal,
            default_retry: RetryPolicy {
                max_attempts: 3,
                backoff_seconds: vec![5, 15],
            },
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
            let resolved_config = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

            let method_str = resolved_config
                .get("method")
                .and_then(Value::as_str)
                .unwrap_or("GET")
                .to_ascii_uppercase();

            let url = resolved_config
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`network.http_request` requires a `url`".into())
                })?;

            let allowlist = ssrf::allowlist_from_env();
            let timeout = Duration::from_secs(u64::from(ctx.timeout_seconds.clamp(1, 60)));
            let client = ssrf::build_pinned_client(url, timeout, &allowlist)
                .await
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

            let mut request = match method_str.as_str() {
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

            if let Some(headers) = resolved_config.get("headers").and_then(Value::as_object) {
                for (k, v) in headers {
                    if let Some(val_str) = v.as_str() {
                        request = request.header(k, val_str);
                    }
                }
            }

            // Server-side vaulted credential injection (never persisted to output/logs).
            if let Some(cred_id) = ctx.credential_id {
                let secret = vault::decrypt_for_organization(ctx.organization_id, cred_id)
                    .await
                    .map_err(|e| NodeExecError::Fatal(format!("credential error: {e}")))?
                    .ok_or_else(|| {
                        NodeExecError::Fatal(
                            "referenced credential is missing or revoked for this organization"
                                .into(),
                        )
                    })?;

                let header_name = resolved_config
                    .get("auth_header")
                    .and_then(Value::as_str)
                    .unwrap_or("Authorization");
                let prefix = resolved_config
                    .get("auth_prefix")
                    .and_then(Value::as_str)
                    .unwrap_or("Bearer ");
                request = request.header(header_name, format!("{prefix}{}", secret.expose()));
            }

            let is_mutating = matches!(method_str.as_str(), "POST" | "PUT" | "PATCH" | "DELETE");
            let send_idem = resolved_config
                .get("send_idempotency_key")
                .and_then(Value::as_bool)
                .unwrap_or(is_mutating);
            if send_idem {
                request = request.header("Idempotency-Key", &ctx.idempotency_key);
            }

            if let Some(body) = resolved_config.get("body")
                && !body.is_null()
            {
                request = request.json(body.clone());
            }

            let response = request
                .await
                .map_err(|e| NodeExecError::Retryable(format!("HTTP transport failed: {e}")))?;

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

            let content_type = response
                .header("content-type")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let raw_text = response.text();
            if raw_text.len() > MAX_HTTP_RESPONSE_BYTES {
                return Err(NodeExecError::Fatal(format!(
                    "HTTP response exceeded maximum size of {MAX_HTTP_RESPONSE_BYTES} bytes"
                )));
            }

            let parsed_body = if content_type.contains("application/json") {
                serde_json::from_str::<Value>(&raw_text)
                    .unwrap_or_else(|_| Value::String(raw_text.into_owned()))
            } else {
                Value::String(raw_text.into_owned())
            };

            Ok(NodeOutput::primary(json!({
                "status": status,
                "ok": true,
                "body": parsed_body,
            })))
        })
    }
}
