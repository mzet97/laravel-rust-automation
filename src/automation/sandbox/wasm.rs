//! Pure-Rust Fuel-Metered, Memory-Bounded, Capability-Denied WebAssembly v1 MVP Sandbox
//! (`SPEC-008`, `ADR-007`).
//!
//! Zero `unsafe` code, zero external runtime dependencies, zero host imports (filesystem,
//! network, environment variables, and credentials are unconditionally denied).

use base64::Engine;
use serde_json::{Value, json};
use thiserror::Error;

use crate::automation::expressions::resolve_value;
use crate::automation::graph::RetryPolicy;
use crate::automation::runtime::{
    AutomationNode, NodeDescriptor, NodeExecError, NodeExecutionContext, NodeFuture, NodeOutput,
    PortDescriptor, SideEffectClass,
};

pub const WASM_PAGE_BYTES: usize = 65_536;
pub const MAX_ALLOWED_PAGES: u32 = 4;
pub const MAX_ALLOWED_FUEL: u64 = 100_000;
pub const MAX_STACK_DEPTH: usize = 256;
pub const MAX_WASM_MODULE_BYTES: usize = 128 * 1024;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WasmSandboxError {
    #[error("invalid WebAssembly magic header or version (expected \\0asm v1)")]
    InvalidHeader,
    #[error("WASM module exceeds maximum size of {MAX_WASM_MODULE_BYTES} bytes")]
    ModuleTooLarge,
    #[error("capability policy violation: host imports are unconditionally denied in WASM sandbox")]
    ImportDenied,
    #[error("memory limit exceeded: module requested {requested} pages (max {max})")]
    MemoryLimitExceeded { requested: u32, max: u32 },
    #[error("exported function `{0}` not found")]
    ExportNotFound(String),
    #[error("argument count mismatch: expected {expected}, got {got}")]
    ArityMismatch { expected: usize, got: usize },
    #[error("execution trapped: CPU fuel budget ({0}) exhausted")]
    OutOfFuel(u64),
    #[error("execution trapped: out-of-bounds linear memory access")]
    OutOfBoundsMemory,
    #[error("execution trapped: operand stack overflow")]
    StackOverflow,
    #[error("execution trapped: unreachable or invalid division")]
    Trap(String),
    #[error("malformed WASM binary: {0}")]
    Malformed(String),
}

#[derive(Debug, Clone)]
pub struct SandboxLimits {
    pub max_fuel: u64,
    pub max_memory_pages: u32,
}

impl Default for SandboxLimits {
    fn default() -> Self {
        Self {
            max_fuel: 10_000,
            max_memory_pages: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SandboxExecution {
    pub result: Option<i32>,
    pub fuel_consumed: u64,
    pub memory_pages: u32,
}

#[derive(Debug, Clone)]
struct FuncType {
    params: usize,
    results: usize,
}

#[derive(Debug, Clone)]
struct FuncBody {
    locals_count: usize,
    code: Vec<u8>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }
    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }
    fn read_u8(&mut self) -> Result<u8, WasmSandboxError> {
        let b = *self
            .bytes
            .get(self.pos)
            .ok_or_else(|| WasmSandboxError::Malformed("unexpected EOF".into()))?;
        self.pos += 1;
        Ok(b)
    }
    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], WasmSandboxError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| WasmSandboxError::Malformed("length overflow".into()))?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| WasmSandboxError::Malformed("unexpected EOF".into()))?;
        self.pos = end;
        Ok(slice)
    }
    fn read_leb_u32(&mut self) -> Result<u32, WasmSandboxError> {
        let mut result = 0u32;
        let mut shift = 0u32;
        for _ in 0..5 {
            let byte = self.read_u8()?;
            result |= u32::from(byte & 0x7F) << shift;
            if (byte & 0x80) == 0 {
                return Ok(result);
            }
            shift += 7;
        }
        Err(WasmSandboxError::Malformed("u32 LEB128 overflow".into()))
    }
    fn read_leb_i32(&mut self) -> Result<i32, WasmSandboxError> {
        let mut result = 0i32;
        let mut shift = 0u32;
        let mut byte;
        for _ in 0..5 {
            byte = self.read_u8()?;
            result |= i32::from(byte & 0x7F) << shift;
            shift += 7;
            if (byte & 0x80) == 0 {
                if shift < 32 && (byte & 0x40) != 0 {
                    result |= !0i32 << shift;
                }
                return Ok(result);
            }
        }
        Err(WasmSandboxError::Malformed("i32 LEB128 overflow".into()))
    }
}

/// Validates and executes an exported WebAssembly v1 MVP function strictly inside
/// bounded fuel, memory, and stack limits with zero host imports.
pub fn execute_wasm(
    wasm_bytes: &[u8],
    export_name: &str,
    args: &[i32],
    limits: &SandboxLimits,
) -> Result<SandboxExecution, WasmSandboxError> {
    if wasm_bytes.len() > MAX_WASM_MODULE_BYTES {
        return Err(WasmSandboxError::ModuleTooLarge);
    }
    if wasm_bytes.len() < 8 || &wasm_bytes[0..8] != b"\0asm\x01\0\0\0" {
        return Err(WasmSandboxError::InvalidHeader);
    }

    let max_pages = limits.max_memory_pages.clamp(1, MAX_ALLOWED_PAGES);
    let max_fuel = limits.max_fuel.clamp(1, MAX_ALLOWED_FUEL);

    let mut r = Reader::new(&wasm_bytes[8..]);
    let mut types: Vec<FuncType> = Vec::new();
    let mut func_type_indices: Vec<usize> = Vec::new();
    let mut exports: Vec<(String, u8, usize)> = Vec::new();
    let mut bodies: Vec<FuncBody> = Vec::new();
    let mut memory_pages: u32 = 0;

    while r.remaining() > 0 {
        let section_id = r.read_u8()?;
        let section_len = r.read_leb_u32()? as usize;
        let section_bytes = r.read_bytes(section_len)?;
        let mut sr = Reader::new(section_bytes);

        match section_id {
            1 => {
                // Type section
                let count = sr.read_leb_u32()? as usize;
                for _ in 0..count {
                    let form = sr.read_u8()?;
                    if form != 0x60 {
                        return Err(WasmSandboxError::Malformed("expected 0x60 functype".into()));
                    }
                    let params = sr.read_leb_u32()? as usize;
                    sr.read_bytes(params)?;
                    let results = sr.read_leb_u32()? as usize;
                    sr.read_bytes(results)?;
                    types.push(FuncType { params, results });
                }
            }
            2 => {
                // Import section: unconditionally denied (no FS, no network, no credentials)!
                let count = sr.read_leb_u32()?;
                if count > 0 {
                    return Err(WasmSandboxError::ImportDenied);
                }
            }
            3 => {
                // Function section
                let count = sr.read_leb_u32()? as usize;
                for _ in 0..count {
                    func_type_indices.push(sr.read_leb_u32()? as usize);
                }
            }
            5 => {
                // Memory section
                let count = sr.read_leb_u32()? as usize;
                for _ in 0..count {
                    let flags = sr.read_u8()?;
                    let initial = sr.read_leb_u32()?;
                    if flags == 1 {
                        let _max = sr.read_leb_u32()?;
                    }
                    if initial > max_pages {
                        return Err(WasmSandboxError::MemoryLimitExceeded {
                            requested: initial,
                            max: max_pages,
                        });
                    }
                    memory_pages = memory_pages.max(initial);
                }
            }
            7 => {
                // Export section
                let count = sr.read_leb_u32()? as usize;
                for _ in 0..count {
                    let name_len = sr.read_leb_u32()? as usize;
                    let name_bytes = sr.read_bytes(name_len)?;
                    let name = std::str::from_utf8(name_bytes)
                        .map_err(|_| WasmSandboxError::Malformed("non-UTF8 export name".into()))?
                        .to_string();
                    let kind = sr.read_u8()?;
                    let idx = sr.read_leb_u32()? as usize;
                    exports.push((name, kind, idx));
                }
            }
            10 => {
                // Code section
                let count = sr.read_leb_u32()? as usize;
                for _ in 0..count {
                    let body_len = sr.read_leb_u32()? as usize;
                    let body_bytes = sr.read_bytes(body_len)?;
                    let mut br = Reader::new(body_bytes);
                    let local_decl_count = br.read_leb_u32()? as usize;
                    let mut extra_locals = 0usize;
                    for _ in 0..local_decl_count {
                        let n = br.read_leb_u32()? as usize;
                        let _valtype = br.read_u8()?;
                        extra_locals = extra_locals.saturating_add(n);
                    }
                    let code = body_bytes[br.pos..].to_vec();
                    bodies.push(FuncBody {
                        locals_count: extra_locals,
                        code,
                    });
                }
            }
            _ => {
                // Ignore custom/other non-import sections safely.
            }
        }
    }

    let func_idx = exports
        .iter()
        .find(|(name, kind, _)| name == export_name && *kind == 0x00)
        .map(|(_, _, idx)| *idx)
        .ok_or_else(|| WasmSandboxError::ExportNotFound(export_name.to_string()))?;

    let type_idx = *func_type_indices
        .get(func_idx)
        .ok_or_else(|| WasmSandboxError::Malformed("missing function type index".into()))?;
    let ftype = types
        .get(type_idx)
        .ok_or_else(|| WasmSandboxError::Malformed("invalid type index".into()))?;
    let body = bodies
        .get(func_idx)
        .ok_or_else(|| WasmSandboxError::Malformed("missing function body".into()))?;

    if args.len() != ftype.params {
        return Err(WasmSandboxError::ArityMismatch {
            expected: ftype.params,
            got: args.len(),
        });
    }

    let mut locals = Vec::with_capacity(ftype.params + body.locals_count);
    locals.extend_from_slice(args);
    locals.resize(ftype.params + body.locals_count, 0i32);

    let mut memory = vec![0u8; (memory_pages as usize) * WASM_PAGE_BYTES];
    let mut stack: Vec<i32> = Vec::new();
    let mut loop_starts: Vec<usize> = Vec::new();
    let mut fuel_consumed: u64 = 0;

    let mut cr = Reader::new(&body.code);

    while cr.remaining() > 0 {
        fuel_consumed += 1;
        if fuel_consumed > max_fuel {
            return Err(WasmSandboxError::OutOfFuel(max_fuel));
        }

        let op = cr.read_u8()?;
        match op {
            0x00 => return Err(WasmSandboxError::Trap("unreachable executed".into())),
            0x01 => {} // nop
            0x02 => {
                let _block_type = cr.read_u8()?;
            }
            0x03 => {
                let _block_type = cr.read_u8()?;
                loop_starts.push(cr.pos);
            }
            0x0B => {
                // end
                if loop_starts.pop().is_none() {
                    break;
                }
            }
            0x0C => {
                // br depth (targets enclosing loop)
                let depth = cr.read_leb_u32()? as usize;
                if depth < loop_starts.len() {
                    let target_idx = loop_starts.len() - 1 - depth;
                    cr.pos = loop_starts[target_idx];
                } else {
                    break;
                }
            }
            0x0D => {
                // br_if depth
                let depth = cr.read_leb_u32()? as usize;
                let cond = pop(&mut stack)?;
                if cond != 0 {
                    if depth < loop_starts.len() {
                        let target_idx = loop_starts.len() - 1 - depth;
                        cr.pos = loop_starts[target_idx];
                    } else {
                        break;
                    }
                }
            }
            0x0F => break, // return
            0x1A => {
                let _ = pop(&mut stack)?;
            }
            0x20 => {
                // local.get
                let idx = cr.read_leb_u32()? as usize;
                let val = *locals
                    .get(idx)
                    .ok_or_else(|| WasmSandboxError::Malformed("local index OOB".into()))?;
                push(&mut stack, val)?;
            }
            0x21 => {
                // local.set
                let idx = cr.read_leb_u32()? as usize;
                let val = pop(&mut stack)?;
                let slot = locals
                    .get_mut(idx)
                    .ok_or_else(|| WasmSandboxError::Malformed("local index OOB".into()))?;
                *slot = val;
            }
            0x22 => {
                // local.tee
                let idx = cr.read_leb_u32()? as usize;
                let val = *stack
                    .last()
                    .ok_or_else(|| WasmSandboxError::Malformed("stack underflow".into()))?;
                let slot = locals
                    .get_mut(idx)
                    .ok_or_else(|| WasmSandboxError::Malformed("local index OOB".into()))?;
                *slot = val;
            }
            0x28 => {
                // i32.load
                let _align = cr.read_leb_u32()?;
                let offset = cr.read_leb_u32()? as usize;
                let base = pop(&mut stack)?;
                let addr = usize::try_from(base)
                    .ok()
                    .and_then(|b| b.checked_add(offset))
                    .ok_or(WasmSandboxError::OutOfBoundsMemory)?;
                let bytes = memory
                    .get(
                        addr..addr
                            .checked_add(4)
                            .ok_or(WasmSandboxError::OutOfBoundsMemory)?,
                    )
                    .ok_or(WasmSandboxError::OutOfBoundsMemory)?;
                let val = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                push(&mut stack, val)?;
            }
            0x36 => {
                // i32.store
                let _align = cr.read_leb_u32()?;
                let offset = cr.read_leb_u32()? as usize;
                let val = pop(&mut stack)?;
                let base = pop(&mut stack)?;
                let addr = usize::try_from(base)
                    .ok()
                    .and_then(|b| b.checked_add(offset))
                    .ok_or(WasmSandboxError::OutOfBoundsMemory)?;
                let end = addr
                    .checked_add(4)
                    .ok_or(WasmSandboxError::OutOfBoundsMemory)?;
                let slice = memory
                    .get_mut(addr..end)
                    .ok_or(WasmSandboxError::OutOfBoundsMemory)?;
                slice.copy_from_slice(&val.to_le_bytes());
            }
            0x41 => {
                // i32.const
                let v = cr.read_leb_i32()?;
                push(&mut stack, v)?;
            }
            0x45 => {
                let a = pop(&mut stack)?;
                push(&mut stack, i32::from(a == 0))?;
            }
            0x46 => bin_cmp(&mut stack, |a, b| a == b)?,
            0x47 => bin_cmp(&mut stack, |a, b| a != b)?,
            0x48 => bin_cmp(&mut stack, |a, b| a < b)?,
            0x4A => bin_cmp(&mut stack, |a, b| a > b)?,
            0x4C => bin_cmp(&mut stack, |a, b| a <= b)?,
            0x4E => bin_cmp(&mut stack, |a, b| a >= b)?,
            0x6A => bin_op(&mut stack, i32::wrapping_add)?,
            0x6B => bin_op(&mut stack, i32::wrapping_sub)?,
            0x6C => bin_op(&mut stack, i32::wrapping_mul)?,
            0x6D => {
                let b = pop(&mut stack)?;
                let a = pop(&mut stack)?;
                if b == 0 || (a == i32::MIN && b == -1) {
                    return Err(WasmSandboxError::Trap(
                        "i32.div_s overflow or divide by zero".into(),
                    ));
                }
                push(&mut stack, a / b)?;
            }
            0x71 => bin_op(&mut stack, |a, b| a & b)?,
            0x72 => bin_op(&mut stack, |a, b| a | b)?,
            0x73 => bin_op(&mut stack, |a, b| a ^ b)?,
            other => {
                return Err(WasmSandboxError::Malformed(format!(
                    "unsupported WASM opcode 0x{other:02X}"
                )));
            }
        }
    }

    let result = if ftype.results > 0 {
        Some(pop(&mut stack)?)
    } else {
        None
    };

    Ok(SandboxExecution {
        result,
        fuel_consumed,
        memory_pages,
    })
}

fn push(stack: &mut Vec<i32>, v: i32) -> Result<(), WasmSandboxError> {
    if stack.len() >= MAX_STACK_DEPTH {
        return Err(WasmSandboxError::StackOverflow);
    }
    stack.push(v);
    Ok(())
}

fn pop(stack: &mut Vec<i32>) -> Result<i32, WasmSandboxError> {
    stack
        .pop()
        .ok_or_else(|| WasmSandboxError::Malformed("operand stack underflow".into()))
}

fn bin_op(stack: &mut Vec<i32>, f: impl FnOnce(i32, i32) -> i32) -> Result<(), WasmSandboxError> {
    let b = pop(stack)?;
    let a = pop(stack)?;
    push(stack, f(a, b))
}

fn bin_cmp(stack: &mut Vec<i32>, f: impl FnOnce(i32, i32) -> bool) -> Result<(), WasmSandboxError> {
    let b = pop(stack)?;
    let a = pop(stack)?;
    push(stack, i32::from(f(a, b)))
}

// ---------------------------------------------------------------------------
// AutomationNode: `code.wasm_sandbox` (v1)
// ---------------------------------------------------------------------------

pub struct WasmSandboxNode;

impl AutomationNode for WasmSandboxNode {
    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor {
            id: "code.wasm_sandbox".into(),
            name: "WASM Sandbox".into(),
            category: "code".into(),
            description: "Executes an untrusted WebAssembly v1 binary inside a fuel-metered, memory-bounded, capability-denied sandbox (zero FS/network/credential access).".into(),
            version: 1,
            input_ports: vec![PortDescriptor::new("input", "Input")],
            output_ports: vec![PortDescriptor::new("output", "Output")],
            config_schema: json!({
                "type": "object",
                "required": ["wasm_base64", "function_name"],
                "properties": {
                    "wasm_base64": { "type": "string" },
                    "function_name": { "type": "string" },
                    "args": { "type": "array", "items": { "type": "integer" } },
                    "max_fuel": { "type": "integer", "minimum": 1, "maximum": 100000, "default": 10000 },
                    "max_memory_pages": { "type": "integer", "minimum": 1, "maximum": 4, "default": 1 }
                }
            }),
            side_effect: SideEffectClass::Pure,
            default_retry: RetryPolicy::default(),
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

            let b64 = resolved
                .get("wasm_base64")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`code.wasm_sandbox` requires `wasm_base64`".into())
                })?;
            let func_name = resolved
                .get("function_name")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NodeExecError::Fatal("`code.wasm_sandbox` requires `function_name`".into())
                })?;
            let wasm_bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map_err(|e| NodeExecError::Fatal(format!("invalid base64 WASM payload: {e}")))?;

            let args: Vec<i32> = resolved
                .get("args")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_i64)
                        .map(|n| i32::try_from(n).unwrap_or(0))
                        .collect()
                })
                .unwrap_or_default();

            let limits = SandboxLimits {
                max_fuel: resolved
                    .get("max_fuel")
                    .and_then(Value::as_u64)
                    .unwrap_or(10_000),
                max_memory_pages: resolved
                    .get("max_memory_pages")
                    .and_then(Value::as_u64)
                    .map(|p| u32::try_from(p).unwrap_or(1))
                    .unwrap_or(1),
            };

            let outcome = execute_wasm(&wasm_bytes, func_name, &args, &limits)
                .map_err(|e| NodeExecError::Fatal(e.to_string()))?;

            Ok(NodeOutput::primary(json!({
                "result": outcome.result,
                "fuel_consumed": outcome.fuel_consumed,
                "memory_pages": outcome.memory_pages,
            })))
        })
    }
}
