//! Built-in M8 Hardened Data Transformation Pipeline Nodes (`FR-801`, `SEC-801`):
//! `data.rename_fields`, `data.remove_fields`, `data.json_parse`, `data.json_serialize`,
//! `data.csv_parse`, `data.csv_export`, `data.xml_parse` (XXE-hardened), `data.aggregate`,
//! `data.sort`, `data.deduplicate`, `data.datetime`, `data.math`, `data.text`,
//! `data.regex` (linear-time bounded), `data.validate`, `data.batch`.

use std::collections::HashSet;

use regex::RegexBuilder;
use serde_json::{Map, Value, json};

use crate::automation::expressions::resolve_value;
use crate::automation::graph::RetryPolicy;
use crate::automation::runtime::{
    AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture, NodeOutput,
    NodeRegistry, PortDescriptor, SideEffectClass,
};

pub const MAX_CSV_ROWS: usize = 1_000;
pub const MAX_REGEX_SIZE_BYTES: usize = 256 * 1024;
pub const MAX_XML_BYTES: usize = 256 * 1024;

pub fn register_data_nodes(registry: &mut NodeRegistry) {
    registry.register(RenameFieldsNode);
    registry.register(RemoveFieldsNode);
    registry.register(JsonParseNode);
    registry.register(JsonSerializeNode);
    registry.register(CsvParseNode);
    registry.register(CsvExportNode);
    registry.register(XmlParseNode);
    registry.register(AggregateNode);
    registry.register(SortNode);
    registry.register(DeduplicateNode);
    registry.register(DateTimeNode);
    registry.register(MathNode);
    registry.register(TextNode);
    registry.register(RegexNode);
    registry.register(ValidateDataNode);
    registry.register(BatchNode);
}

fn pure_desc(id: &str, name: &str, description: &str, config_schema: Value) -> NodeDescriptor {
    NodeDescriptor {
        id: id.into(),
        name: name.into(),
        category: "data".into(),
        description: description.into(),
        version: 1,
        input_ports: vec![PortDescriptor::new("input", "Input")],
        output_ports: vec![PortDescriptor::new("output", "Output")],
        config_schema,
        side_effect: SideEffectClass::Pure,
        default_retry: RetryPolicy::default(),
        default_timeout_seconds: 10,
    }
}

// 1. data.rename_fields
pub struct RenameFieldsNode;
impl AutomationNode for RenameFieldsNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.rename_fields",
            "Rename Fields",
            "Renames keys on a JSON object according to a mapping.",
            json!({ "type": "object", "required": ["mapping"], "properties": { "mapping": { "type": "object" } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let mapping = resolved
                .get("mapping")
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`data.rename_fields` requires a `mapping` object".into())
                })?;
            let mut obj = input.as_object().cloned().unwrap_or_default();
            for (from, to_val) in mapping {
                if let Some(to) = to_val.as_str()
                    && let Some(val) = obj.remove(from)
                {
                    obj.insert(to.to_string(), val);
                }
            }
            Ok(NodeOutput::primary(Value::Object(obj)))
        })
    }
}

// 2. data.remove_fields
pub struct RemoveFieldsNode;
impl AutomationNode for RemoveFieldsNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.remove_fields",
            "Remove Fields",
            "Removes listed keys from a JSON object.",
            json!({ "type": "object", "required": ["fields"], "properties": { "fields": { "type": "array" } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let resolved = resolve_value(&config, &ctx.scope)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            let fields = resolved
                .get("fields")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`data.remove_fields` requires a `fields` array".into())
                })?;
            let mut obj = input.as_object().cloned().unwrap_or_default();
            for f in fields.iter().filter_map(Value::as_str) {
                obj.remove(f);
            }
            Ok(NodeOutput::primary(Value::Object(obj)))
        })
    }
}

// 3. data.json_parse
pub struct JsonParseNode;
impl AutomationNode for JsonParseNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.json_parse",
            "JSON Parse",
            "Parses a JSON string into structured JSON data.",
            json!({ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }),
        )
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
            let text = resolved
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`data.json_parse` requires a `text` string".into())
                })?;
            let parsed: Value = serde_json::from_str(text)
                .map_err(|e| NodeExecError::Fatal(format!("invalid JSON: {e}")))?;
            Ok(NodeOutput::primary(parsed))
        })
    }
}

// 4. data.json_serialize
pub struct JsonSerializeNode;
impl AutomationNode for JsonSerializeNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.json_serialize",
            "JSON Serialize",
            "Serializes a JSON value into a string.",
            json!({ "type": "object", "properties": { "pretty": { "type": "boolean", "default": false } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let pretty = config
                .get("pretty")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let text = if pretty {
                serde_json::to_string_pretty(&input)
            } else {
                serde_json::to_string(&input)
            }
            .map_err(|e| NodeExecError::Fatal(e.to_string()))?;
            Ok(NodeOutput::primary(json!({ "json": text })))
        })
    }
}

// 5. data.csv_parse
pub struct CsvParseNode;
impl AutomationNode for CsvParseNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.csv_parse",
            "CSV Parse",
            "Parses delimited CSV text into an array of JSON objects (max 1000 rows).",
            json!({ "type": "object", "required": ["csv"], "properties": { "csv": { "type": "string" }, "delimiter": { "type": "string", "default": "," } } }),
        )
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
            let csv = resolved.get("csv").and_then(Value::as_str).ok_or_else(|| {
                NodeExecError::Fatal("`data.csv_parse` requires a `csv` string".into())
            })?;
            let delim = resolved
                .get("delimiter")
                .and_then(Value::as_str)
                .and_then(|s| s.chars().next())
                .unwrap_or(',');

            let mut lines = csv.lines().filter(|l| !l.trim().is_empty());
            let Some(header_line) = lines.next() else {
                return Ok(NodeOutput::primary(json!({ "rows": [], "count": 0 })));
            };
            let headers = split_csv_line(header_line, delim);
            let mut rows = Vec::new();
            for line in lines.take(MAX_CSV_ROWS) {
                let cols = split_csv_line(line, delim);
                let mut obj = Map::new();
                for (idx, h) in headers.iter().enumerate() {
                    let v = cols.get(idx).cloned().unwrap_or_default();
                    obj.insert(h.clone(), Value::String(v));
                }
                rows.push(Value::Object(obj));
            }
            Ok(NodeOutput::primary(
                json!({ "count": rows.len(), "rows": rows }),
            ))
        })
    }
}

fn split_csv_line(line: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == delim && !in_quotes {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(cur.trim().to_string());
    out
}

// 6. data.csv_export
pub struct CsvExportNode;
impl AutomationNode for CsvExportNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.csv_export",
            "CSV Export",
            "Exports an array of JSON objects into RFC-4180 CSV text.",
            json!({ "type": "object", "properties": { "columns": { "type": "array" } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let rows = input
                .as_array()
                .or_else(|| input.get("rows").and_then(Value::as_array))
                .ok_or_else(|| {
                    NodeExecError::Fatal(
                        "`data.csv_export` expects an array or `{ rows: [...] }`".into(),
                    )
                })?;
            let cols: Vec<String> = if let Some(c) = config.get("columns").and_then(Value::as_array)
            {
                c.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            } else if let Some(first) = rows.first().and_then(Value::as_object) {
                first.keys().cloned().collect()
            } else {
                vec![]
            };
            let mut out = String::new();
            out.push_str(&cols.join(","));
            out.push('\n');
            for row in rows.iter().take(MAX_CSV_ROWS) {
                let vals: Vec<String> = cols
                    .iter()
                    .map(|c| {
                        let raw = match row.get(c) {
                            Some(Value::String(s)) => s.clone(),
                            Some(Value::Null) | None => String::new(),
                            Some(other) => other.to_string(),
                        };
                        if raw.contains(',') || raw.contains('"') || raw.contains('\n') {
                            format!("\"{}\"", raw.replace('"', "\"\""))
                        } else {
                            raw
                        }
                    })
                    .collect();
                out.push_str(&vals.join(","));
                out.push('\n');
            }
            Ok(NodeOutput::primary(
                json!({ "csv": out, "rows": rows.len() }),
            ))
        })
    }
}

// 7. data.xml_parse (XXE-hardened!)
pub struct XmlParseNode;

pub fn parse_safe_xml(xml: &str) -> Result<Value, String> {
    if xml.len() > MAX_XML_BYTES {
        return Err(format!("XML exceeds maximum size of {MAX_XML_BYTES} bytes"));
    }
    let upper = xml.to_ascii_uppercase();
    for forbidden in ["<!DOCTYPE", "<!ENTITY", "SYSTEM ", "PUBLIC "] {
        if upper.contains(forbidden) {
            return Err(format!(
                "XXE protection: XML containing `{}` is forbidden",
                forbidden.trim()
            ));
        }
    }
    let trimmed = xml.trim();
    let body = if let Some(idx) = trimmed.find("?>") {
        trimmed[idx + 2..].trim()
    } else {
        trimmed
    };
    let (val, _) = parse_xml_element(body, 0)?;
    Ok(val)
}

fn parse_xml_element(input: &str, depth: usize) -> Result<(Value, &str), String> {
    if depth > 32 {
        return Err("XML nesting depth exceeds maximum of 32".into());
    }
    let s = input.trim_start();
    if !s.starts_with('<') {
        return Err("expected `<` at start of XML element".into());
    }
    let close_gt = s
        .find('>')
        .ok_or_else(|| "unterminated XML open tag".to_string())?;
    let tag_header = &s[1..close_gt].trim();
    let self_closing = tag_header.ends_with('/');
    let header_clean = tag_header.trim_end_matches('/').trim();
    let tag_name = header_clean
        .split_whitespace()
        .next()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "empty XML tag name".to_string())?;

    let mut rest = &s[close_gt + 1..];
    if self_closing {
        return Ok((json!({ "tag": tag_name, "text": "", "children": [] }), rest));
    }

    let end_tag = format!("</{tag_name}>");
    let mut children = Vec::new();
    let mut text_parts = Vec::new();

    loop {
        let trimmed_rest = rest.trim_start();
        if let Some(after_end) = trimmed_rest.strip_prefix(&end_tag) {
            rest = after_end;
            break;
        }
        if trimmed_rest.is_empty() {
            return Err(format!("unclosed XML tag `<{tag_name}>`"));
        }
        if trimmed_rest.starts_with("</") {
            return Err(format!("mismatched closing tag inside `<{tag_name}>`"));
        }
        if trimmed_rest.starts_with('<') {
            let (child, next_rest) = parse_xml_element(trimmed_rest, depth + 1)?;
            children.push(child);
            rest = next_rest;
        } else {
            let next_lt = trimmed_rest
                .find('<')
                .ok_or_else(|| format!("unclosed XML tag `<{tag_name}>`"))?;
            let chunk = trimmed_rest[..next_lt].trim();
            if !chunk.is_empty() {
                text_parts.push(chunk.to_string());
            }
            rest = &trimmed_rest[next_lt..];
        }
    }

    Ok((
        json!({
            "tag": tag_name,
            "text": text_parts.join(" "),
            "children": children,
        }),
        rest,
    ))
}

impl AutomationNode for XmlParseNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.xml_parse",
            "XML Parse (XXE-Safe)",
            "Parses XML into structured JSON while rejecting DOCTYPE, ENTITY, and external XXE references.",
            json!({ "type": "object", "required": ["xml"], "properties": { "xml": { "type": "string" } } }),
        )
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
            let xml = resolved.get("xml").and_then(Value::as_str).ok_or_else(|| {
                NodeExecError::Fatal("`data.xml_parse` requires an `xml` string".into())
            })?;
            let parsed = parse_safe_xml(xml).map_err(NodeExecError::Fatal)?;
            Ok(NodeOutput::primary(parsed))
        })
    }
}

// 8. data.aggregate
pub struct AggregateNode;
impl AutomationNode for AggregateNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.aggregate",
            "Aggregate",
            "Computes count, sum, min, max, and avg over numeric items.",
            json!({ "type": "object", "properties": { "field": { "type": "string" } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let items = input
                .as_array()
                .or_else(|| input.get("items").and_then(Value::as_array))
                .or_else(|| input.get("rows").and_then(Value::as_array))
                .ok_or_else(|| NodeExecError::Fatal("`data.aggregate` expects an array".into()))?;
            let field = config.get("field").and_then(Value::as_str);
            let nums: Vec<f64> = items
                .iter()
                .filter_map(|item| {
                    if let Some(f) = field {
                        item.get(f).and_then(Value::as_f64)
                    } else {
                        item.as_f64()
                    }
                })
                .collect();
            let count = nums.len();
            let sum: f64 = nums.iter().sum();
            let min = nums.iter().copied().reduce(f64::min);
            let max = nums.iter().copied().reduce(f64::max);
            let avg = if count > 0 {
                Some(sum / (count as f64))
            } else {
                None
            };
            Ok(NodeOutput::primary(json!({
                "count": count,
                "sum": sum,
                "min": min,
                "max": max,
                "avg": avg,
            })))
        })
    }
}

// 9. data.sort
pub struct SortNode;
impl AutomationNode for SortNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.sort",
            "Sort",
            "Sorts an array ascending or descending by an optional field.",
            json!({ "type": "object", "properties": { "field": { "type": "string" }, "descending": { "type": "boolean", "default": false } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let mut items = input
                .as_array()
                .or_else(|| input.get("items").and_then(Value::as_array))
                .or_else(|| input.get("rows").and_then(Value::as_array))
                .cloned()
                .ok_or_else(|| NodeExecError::Fatal("`data.sort` expects an array".into()))?;
            let field = config.get("field").and_then(Value::as_str);
            let desc = config
                .get("descending")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            items.sort_by(|a, b| {
                let ka = field.and_then(|f| a.get(f)).unwrap_or(a).to_string();
                let kb = field.and_then(|f| b.get(f)).unwrap_or(b).to_string();
                if desc { kb.cmp(&ka) } else { ka.cmp(&kb) }
            });
            Ok(NodeOutput::primary(json!({ "items": items })))
        })
    }
}

// 10. data.deduplicate
pub struct DeduplicateNode;
impl AutomationNode for DeduplicateNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.deduplicate",
            "Deduplicate",
            "Removes duplicate elements from an array by value or key field.",
            json!({ "type": "object", "properties": { "field": { "type": "string" } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let items = input
                .as_array()
                .or_else(|| input.get("items").and_then(Value::as_array))
                .or_else(|| input.get("rows").and_then(Value::as_array))
                .ok_or_else(|| {
                    NodeExecError::Fatal("`data.deduplicate` expects an array".into())
                })?;
            let field = config.get("field").and_then(Value::as_str);
            let mut seen = HashSet::new();
            let mut unique = Vec::new();
            for item in items {
                let key = field.and_then(|f| item.get(f)).unwrap_or(item).to_string();
                if seen.insert(key) {
                    unique.push(item.clone());
                }
            }
            Ok(NodeOutput::primary(
                json!({ "count": unique.len(), "items": unique }),
            ))
        })
    }
}

// 11. data.datetime
pub struct DateTimeNode;
impl AutomationNode for DateTimeNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.datetime",
            "Date and Time",
            "Performs deterministic timestamp arithmetic (`add_seconds`, `diff_seconds`, `format_iso`).",
            json!({ "type": "object", "required": ["operation"], "properties": { "operation": { "type": "string", "enum": ["add_seconds", "diff_seconds", "format_iso"] }, "timestamp": { "type": "integer" }, "seconds": { "type": "integer" }, "other_timestamp": { "type": "integer" } } }),
        )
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
            let op = resolved
                .get("operation")
                .and_then(Value::as_str)
                .unwrap_or("format_iso");
            let ts = resolved
                .get("timestamp")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| laravel::now().timestamp().as_second());
            let out = match op {
                "add_seconds" => {
                    let delta = resolved.get("seconds").and_then(Value::as_i64).unwrap_or(0);
                    let next = ts.saturating_add(delta);
                    let iso = cronexpr::jiff::Timestamp::from_second(next)
                        .map(|t| t.to_string())
                        .unwrap_or_default();
                    json!({ "timestamp": next, "iso": iso })
                }
                "diff_seconds" => {
                    let other = resolved
                        .get("other_timestamp")
                        .and_then(Value::as_i64)
                        .unwrap_or(0);
                    json!({ "diff_seconds": ts.saturating_sub(other) })
                }
                _ => {
                    let iso = cronexpr::jiff::Timestamp::from_second(ts)
                        .map(|t| t.to_string())
                        .unwrap_or_default();
                    json!({ "timestamp": ts, "iso": iso })
                }
            };
            Ok(NodeOutput::primary(out))
        })
    }
}

// 12. data.math
pub struct MathNode;
impl AutomationNode for MathNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.math",
            "Mathematical Operations",
            "Performs safe arithmetic (`add`, `sub`, `mul`, `div`, `round`, `abs`, `min`, `max`).",
            json!({ "type": "object", "required": ["operation", "a"], "properties": { "operation": { "type": "string" }, "a": { "type": "number" }, "b": { "type": "number" } } }),
        )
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
            let op = resolved
                .get("operation")
                .and_then(Value::as_str)
                .unwrap_or("add");
            let a = resolved
                .get("a")
                .and_then(Value::as_f64)
                .ok_or_else(|| NodeExecError::Fatal("`data.math` requires numeric `a`".into()))?;
            let b = resolved.get("b").and_then(Value::as_f64).unwrap_or(0.0);
            let result = match op {
                "add" => a + b,
                "sub" => a - b,
                "mul" => a * b,
                "div" => {
                    if b == 0.0 {
                        return Err(NodeExecError::Fatal("division by zero".into()));
                    }
                    a / b
                }
                "round" => a.round(),
                "abs" => a.abs(),
                "min" => a.min(b),
                "max" => a.max(b),
                other => {
                    return Err(NodeExecError::Fatal(format!(
                        "unsupported math op `{other}`"
                    )));
                }
            };
            Ok(NodeOutput::primary(json!({ "result": result })))
        })
    }
}

// 13. data.text
pub struct TextNode;
impl AutomationNode for TextNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.text",
            "Text Processing",
            "Transforms strings (`lower`, `upper`, `trim`, `replace`, `split`).",
            json!({ "type": "object", "required": ["operation", "text"], "properties": { "operation": { "type": "string" }, "text": { "type": "string" }, "from": { "type": "string" }, "to": { "type": "string" }, "delimiter": { "type": "string" } } }),
        )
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
            let op = resolved
                .get("operation")
                .and_then(Value::as_str)
                .unwrap_or("trim");
            let text = resolved
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let result = match op {
                "lower" => Value::String(text.to_lowercase()),
                "upper" => Value::String(text.to_uppercase()),
                "trim" => Value::String(text.trim().to_string()),
                "replace" => {
                    let from = resolved
                        .get("from")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let to = resolved
                        .get("to")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    Value::String(text.replace(from, to))
                }
                "split" => {
                    let delim = resolved
                        .get("delimiter")
                        .and_then(Value::as_str)
                        .unwrap_or(",");
                    Value::Array(
                        text.split(delim)
                            .map(|p| Value::String(p.to_string()))
                            .collect(),
                    )
                }
                other => {
                    return Err(NodeExecError::Fatal(format!(
                        "unsupported text op `{other}`"
                    )));
                }
            };
            Ok(NodeOutput::primary(json!({ "result": result })))
        })
    }
}

// 14. data.regex (Linear-time DFA/NFA via Rust `regex` crate with size cap — ReDoS-safe!)
pub struct RegexNode;
impl AutomationNode for RegexNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.regex",
            "Regular Expression (Bounded)",
            "Matches or extracts using linear-time Rust regex with a 256 KiB compiled size cap.",
            json!({ "type": "object", "required": ["pattern", "text"], "properties": { "pattern": { "type": "string" }, "text": { "type": "string" } } }),
        )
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
            let pattern = resolved
                .get("pattern")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`data.regex` requires a `pattern` string".into())
                })?;
            let text = resolved
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let re = RegexBuilder::new(pattern)
                .size_limit(MAX_REGEX_SIZE_BYTES)
                .dfa_size_limit(MAX_REGEX_SIZE_BYTES)
                .build()
                .map_err(|e| NodeExecError::Fatal(format!("invalid or oversized regex: {e}")))?;
            let matches: Vec<String> = re
                .find_iter(text)
                .take(100)
                .map(|m| m.as_str().to_string())
                .collect();
            Ok(NodeOutput::primary(json!({
                "matched": !matches.is_empty(),
                "matches": matches,
            })))
        })
    }
}

// 15. data.validate
pub struct ValidateDataNode;
impl AutomationNode for ValidateDataNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "data.validate".into(),
            name: "Data Validation".into(),
            category: "data".into(),
            description:
                "Validates required fields on the input object and routes to `valid` or `invalid`."
                    .into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![
                PortDescriptor::new("valid", "Valid"),
                PortDescriptor::new("invalid", "Invalid"),
            ],
            config_schema: json!({ "type": "object", "required": ["required_fields"], "properties": { "required_fields": { "type": "array" } } }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
            default_timeout_seconds: 10,
        }
    }
    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let required: Vec<String> = config
                .get("required_fields")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            let missing: Vec<String> = required
                .into_iter()
                .filter(|k| input.get(k).is_none_or(Value::is_null))
                .collect();
            if missing.is_empty() {
                Ok(NodeOutput::on_port(
                    "valid",
                    json!({ "valid": true, "input": input }),
                ))
            } else {
                Ok(NodeOutput::on_port(
                    "invalid",
                    json!({ "valid": false, "missing_fields": missing }),
                ))
            }
        })
    }
}

// 16. data.batch
pub struct BatchNode;
impl AutomationNode for BatchNode {
    fn descriptor(&self) -> NodeDescriptor {
        pure_desc(
            "data.batch",
            "Batch Processing",
            "Chunks an array into fixed-size batches (batch_size 1..=100).",
            json!({ "type": "object", "properties": { "batch_size": { "type": "integer", "minimum": 1, "maximum": 100, "default": 10 } } }),
        )
    }
    fn execute<'a>(
        &'a self,
        _ctx: &'a NodeExecutionContext,
        config: Value,
        input: Value,
    ) -> NodeFuture<'a> {
        Box::pin(async move {
            let items = input
                .as_array()
                .or_else(|| input.get("items").and_then(Value::as_array))
                .or_else(|| input.get("rows").and_then(Value::as_array))
                .ok_or_else(|| NodeExecError::Fatal("`data.batch` expects an array".into()))?;
            let batch_size = config
                .get("batch_size")
                .and_then(Value::as_u64)
                .map(|n| usize::try_from(n).unwrap_or(10))
                .unwrap_or(10)
                .clamp(1, 100);
            let batches: Vec<Value> = items
                .chunks(batch_size)
                .map(|c| Value::Array(c.to_vec()))
                .collect();
            Ok(NodeOutput::primary(
                json!({ "batch_count": batches.len(), "batches": batches }),
            ))
        })
    }
}
