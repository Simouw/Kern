//! Agent tools exposing Kern AI Reverse Engineering (`re_*`) backed by `rcode_re::ReManager`.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use rcode_re::{CreateUnknownInput, ReManager, ReMode, UpdateUnknownInput};
use rcode_tools::{arg_opt_str, arg_str, Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};
use serde_json::{json, Value};

fn format_val(title: impl Into<String>, val: Value) -> ToolOutput {
    let text = serde_json::to_string_pretty(&val).unwrap_or_default();
    ToolOutput {
        title: title.into(),
        output: if text.len() > 48_000 {
            let clipped: String = text.chars().take(48_000).collect();
            format!("{clipped}\n... [truncated; refine query/offset]")
        } else {
            text
        },
        metadata: Value::Null,
    }
}

fn resolve_open_path(ctx: &ToolContext, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw.trim());
    if p.is_absolute() {
        p
    } else {
        ctx.workspace.join(p)
    }
}

pub struct ReOverviewTool(Arc<ReManager>);
pub struct ReModeTool(Arc<ReManager>);
pub struct ReOpenTool(Arc<ReManager>);
pub struct ReTriageTool(Arc<ReManager>);
pub struct ReFunctionsTool(Arc<ReManager>);
pub struct ReDisasmTool(Arc<ReManager>);
pub struct RePseudocodeTool(Arc<ReManager>);
pub struct ReXrefsTool(Arc<ReManager>);
pub struct ReCallPathTool(Arc<ReManager>);
pub struct ReFeaturePathsTool(Arc<ReManager>);
pub struct ReStringsTool(Arc<ReManager>);
pub struct ReBinaryTool(Arc<ReManager>);
pub struct ReJsAnalyzeTool(Arc<ReManager>);
pub struct ReJsSourceTool(Arc<ReManager>);
pub struct ReJsTraceTool(Arc<ReManager>);
pub struct ReJsDiffSourceTool(Arc<ReManager>);
pub struct ReArchiveTool(Arc<ReManager>);
pub struct ReFormatTool(Arc<ReManager>);
pub struct ReCompareTool(Arc<ReManager>);
pub struct ReAnnotateTool(Arc<ReManager>);
pub struct ReWebStudyTool(Arc<ReManager>);
pub struct ReEvidenceTool(Arc<ReManager>);
pub struct ReUnknownsTool(Arc<ReManager>);
pub struct ReRebuildPlanTool(Arc<ReManager>);
pub struct ReHostEngineTool(Arc<ReManager>);

#[async_trait]
impl Tool for ReOverviewTool {
    fn name(&self) -> &str {
        "re_overview"
    }
    fn description(&self) -> &str {
        "Inspect RE mode (clean_room vs deep), open targets, detected host engines (ghidra/jadx/frida/gdb/rizin/objdump/tshark/chromium), evidence & unknowns counts."
    }
    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    }
    async fn execute(&self, _ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
        let ov = self.0.overview().await;
        Ok(format_val("RE Overview", json!(ov)))
    }
}

#[async_trait]
impl Tool for ReModeTool {
    fn name(&self) -> &str {
        "re_mode"
    }
    fn description(&self) -> &str {
        "Switch RE analysis mode between 'clean_room' (external web/behavior study & spec only) and 'deep' (binary/ASAR/sourcemap/host RE inspection)."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "mode": {"type": "string", "enum": ["clean_room", "deep"]}
            },
            "required": ["mode"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let raw = arg_str(&args, "mode")?;
        let mode = ReMode::parse(&raw)
            .ok_or_else(|| ToolError::InvalidArgs("mode must be clean_room or deep".into()))?;
        let active = self.0.set_mode(mode).await;
        Ok(format_val(
            format!("RE mode: {}", active.as_str()),
            json!({ "mode": active }),
        ))
    }
}

#[async_trait]
impl Tool for ReOpenTool {
    fn name(&self) -> &str {
        "re_open"
    }
    fn description(&self) -> &str {
        "Open and auto-parse a file or folder for reverse engineering (ELF, PE, Mach-O, ASAR, APK, DEX, WASM, SQLite, HAR, PCAP, Apple bundle/plist/car/nib, AI GGUF/Safetensors, EVM, ZIP/TAR, firmware, JS/Electron folder)."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Absolute path or workspace-relative path."}
            },
            "required": ["path"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let raw = arg_str(&args, "path")?;
        let path = resolve_open_path(ctx, &raw);
        let summary = self
            .0
            .open_target(&path)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(
            format!("Opened · {}", summary.name),
            json!(summary),
        ))
    }
}

#[async_trait]
impl Tool for ReTriageTool {
    fn name(&self) -> &str {
        "re_triage"
    }
    fn description(&self) -> &str {
        "Run fast pure-Rust triage on an open target: format, arch, compiler/language hints (Go, Rust, Flutter, Swift, Electron, .NET), security mitigations, and next steps."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string", "description": "Optional target id; defaults to active RE target."}
            },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let rep = self
            .0
            .triage(tid.as_deref())
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("RE Triage", rep))
    }
}

#[async_trait]
impl Tool for ReFunctionsTool {
    fn name(&self) -> &str {
        "re_functions"
    }
    fn description(&self) -> &str {
        "List and search recovered functions in a native binary with size, blocks, callers, and analyst renames."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "query": {"type": "string", "description": "Substring or hex address filter."},
                "offset": {"type": "integer", "minimum": 0},
                "limit": {"type": "integer", "minimum": 1, "maximum": 500}
            },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let q = arg_opt_str(&args, "query")?.unwrap_or_default();
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(80) as usize;
        let val = self
            .0
            .functions(tid.as_deref(), &q, offset, limit)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Native Functions", val))
    }
}

#[async_trait]
impl Tool for ReDisasmTool {
    fn name(&self) -> &str {
        "re_disasm"
    }
    fn description(&self) -> &str {
        "Disassemble a native function (x86/x64/ARM64/ARM32/Thumb/sBPF) with blocks and jump tables."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "function": {"type": "string", "description": "Function name or hex address."}
            },
            "required": ["function"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let fn_ref = arg_str(&args, "function")?;
        let val = self
            .0
            .disasm(tid.as_deref(), &fn_ref)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("Disasm · {fn_ref}"), val))
    }
}

#[async_trait]
impl Tool for RePseudocodeTool {
    fn name(&self) -> &str {
        "re_pseudocode"
    }
    fn description(&self) -> &str {
        "Lift a native function into structured pseudo-C with calling-convention signature, def-use flow summary, callers, callees, and string references."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "function": {"type": "string", "description": "Function name or hex address."}
            },
            "required": ["function"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let fn_ref = arg_str(&args, "function")?;
        let val = self
            .0
            .pseudocode(tid.as_deref(), &fn_ref)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("Pseudo-C · {fn_ref}"), val))
    }
}

#[async_trait]
impl Tool for ReXrefsTool {
    fn name(&self) -> &str {
        "re_xrefs"
    }
    fn description(&self) -> &str {
        "Get callers, callees, call-graph neighborhood, and cross-references to a function or symbol/import name."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "target": {"type": "string", "description": "Function name, hex address, or import name."}
            },
            "required": ["target"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let target = arg_str(&args, "target")?;
        let val = self
            .0
            .xrefs(tid.as_deref(), &target)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("Xrefs · {target}"), val))
    }
}

#[async_trait]
impl Tool for ReCallPathTool {
    fn name(&self) -> &str {
        "re_call_path"
    }
    fn description(&self) -> &str {
        "Trace the shortest static call path from one function to a destination function or library import."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "from": {"type": "string"},
                "to": {"type": "string"}
            },
            "required": ["from", "to"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let from = arg_str(&args, "from")?;
        let to = arg_str(&args, "to")?;
        let val = self
            .0
            .call_path(tid.as_deref(), &from, &to)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("Call path · {from} -> {to}"), val))
    }
}

#[async_trait]
impl Tool for ReFeaturePathsTool {
    fn name(&self) -> &str {
        "re_feature_paths"
    }
    fn description(&self) -> &str {
        "Find functions referencing a string pattern and trace call chains reaching them."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "query": {"type": "string"}
            },
            "required": ["query"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let q = arg_str(&args, "query")?;
        let val = self
            .0
            .feature_paths(tid.as_deref(), &q)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("Feature paths · {q}"), val))
    }
}

#[async_trait]
impl Tool for ReStringsTool {
    fn name(&self) -> &str {
        "re_strings"
    }
    fn description(&self) -> &str {
        "Search extracted strings in the active binary, JS bundle, or firmware image."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "query": {"type": "string"},
                "offset": {"type": "integer", "minimum": 0},
                "limit": {"type": "integer", "minimum": 1, "maximum": 500}
            },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let q = arg_opt_str(&args, "query")?.unwrap_or_default();
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(100) as usize;
        let val = self
            .0
            .strings(tid.as_deref(), &q, offset, limit)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Strings", val))
    }
}

#[async_trait]
impl Tool for ReBinaryTool {
    fn name(&self) -> &str {
        "re_binary_details"
    }
    fn description(&self) -> &str {
        "Read ELF/PE/Mach-O headers, sections, segments, imports, exports, mitigations, and Go/Rust/ObjC/Swift/packed metadata."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "target_id": {"type": "string"} },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let val = self
            .0
            .binary_info(tid.as_deref())
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Binary Details", val))
    }
}

#[async_trait]
impl Tool for ReJsAnalyzeTool {
    fn name(&self) -> &str {
        "re_js_analyze"
    }
    fn description(&self) -> &str {
        "Analyze a JavaScript, Electron ASAR, or web bundle directory: entry points, windows, paired IPC channels, exposed preload APIs, HTTP endpoints, routes, GraphQL/tRPC ops, bundlers, and rebuild expectations."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "target_id": {"type": "string"} },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let val = self
            .0
            .js_analyze(tid.as_deref())
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("JS / App Graph", val))
    }
}

#[async_trait]
impl Tool for ReJsSourceTool {
    fn name(&self) -> &str {
        "re_js_source"
    }
    fn description(&self) -> &str {
        "Read JS/TS module text from an ASAR, ZIP, or folder, or recover original source from embedded .map sourcesContent."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "path": {"type": "string"},
                "offset": {"type": "integer", "minimum": 0},
                "limit": {"type": "integer", "minimum": 10, "maximum": 600}
            },
            "required": ["path"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let path = arg_str(&args, "path")?;
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
        let val = self
            .0
            .js_source(tid.as_deref(), &path, offset, limit)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("JS Source · {path}"), val))
    }
}

#[async_trait]
impl Tool for ReJsTraceTool {
    fn name(&self) -> &str {
        "re_js_trace"
    }
    fn description(&self) -> &str {
        "Trace an Electron/web feature across renderer, preload, IPC channels, main handlers, and network endpoints."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "seed_kind": {"type": "string", "enum": ["any", "module", "function", "string", "ipc", "endpoint", "route", "api", "node"]},
                "query": {"type": "string"},
                "direction": {"type": "string", "enum": ["both", "outgoing", "incoming"]}
            },
            "required": ["query"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let sk = arg_opt_str(&args, "seed_kind")?.unwrap_or_else(|| "any".into());
        let q = arg_str(&args, "query")?;
        let dir = arg_opt_str(&args, "direction")?.unwrap_or_else(|| "both".into());
        let val = self
            .0
            .js_trace(tid.as_deref(), &sk, &q, &dir)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("JS Trace · {q}"), val))
    }
}

#[async_trait]
impl Tool for ReJsDiffSourceTool {
    fn name(&self) -> &str {
        "re_js_diff_source"
    }
    fn description(&self) -> &str {
        "Compare a local source repository directory against a built/shipped JS/Electron bundle target."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "source_dir": {"type": "string"}
            },
            "required": ["source_dir"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let raw = arg_str(&args, "source_dir")?;
        let dir = resolve_open_path(ctx, &raw);
        let val = self
            .0
            .js_diff_source(tid.as_deref(), &dir)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Source vs Bundle Diff", val))
    }
}

#[async_trait]
impl Tool for ReArchiveTool {
    fn name(&self) -> &str {
        "re_archive"
    }
    fn description(&self) -> &str {
        "List archive entries (ASAR, ZIP, APK, TAR, PyInstaller, Bun, Godot PCK) or read one entry's contents."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "entry_path": {"type": "string", "description": "If set, read that entry; otherwise list entries."},
                "query": {"type": "string"},
                "offset": {"type": "integer", "minimum": 0},
                "limit": {"type": "integer", "minimum": 1, "maximum": 500}
            },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        if let Some(entry_path) = arg_opt_str(&args, "entry_path")? {
            let val = self
                .0
                .archive_read(tid.as_deref(), &entry_path, 128 * 1024)
                .await
                .map_err(|e| ToolError::Failed(e.to_string()))?;
            return Ok(format_val(format!("Archive entry · {entry_path}"), val));
        }
        let q = arg_opt_str(&args, "query")?.unwrap_or_default();
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(120) as usize;
        let val = self
            .0
            .archive_list(tid.as_deref(), &q, offset, limit)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Archive Entries", val))
    }
}

#[async_trait]
impl Tool for ReFormatTool {
    fn name(&self) -> &str {
        "re_format_detail"
    }
    fn description(&self) -> &str {
        "Inspect format-specific structure: APK manifest/signing/DEX, SQLite schema/rows (pass table), HAR HTTP summary/Stand-In mock, PCAP flows, WASM/WAT, Apple plist/CAR/nib, AI GGUF/Safetensors, or EVM."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "sqlite_table": {"type": "string", "description": "Optional table name to read sample rows from a SQLite target."},
                "offset": {"type": "integer", "minimum": 0},
                "limit": {"type": "integer", "minimum": 1, "maximum": 200}
            },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        if let Some(tbl) = arg_opt_str(&args, "sqlite_table")? {
            let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
            let val = self
                .0
                .sqlite_rows(tid.as_deref(), &tbl, offset, limit)
                .await
                .map_err(|e| ToolError::Failed(e.to_string()))?;
            return Ok(format_val(format!("SQLite · {tbl}"), val));
        }
        let val = self
            .0
            .format_details(tid.as_deref())
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Format Details", val))
    }
}

#[async_trait]
impl Tool for ReCompareTool {
    fn name(&self) -> &str {
        "re_compare"
    }
    fn description(&self) -> &str {
        "Diff two opened targets/versions: pairs matching native functions by bytes/masked-bytes/name/CFG fingerprint + import/string delta, or diffs two JS/Electron app graphs."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "left_id": {"type": "string"},
                "right_id": {"type": "string"}
            },
            "required": ["left_id", "right_id"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let left = arg_str(&args, "left_id")?;
        let right = arg_str(&args, "right_id")?;
        let val = self
            .0
            .compare(&left, &right)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Target Diff", val))
    }
}

#[async_trait]
impl Tool for ReAnnotateTool {
    fn name(&self) -> &str {
        "re_annotate"
    }
    fn description(&self) -> &str {
        "Persist a function rename, comment, or bookmark for an open target (reflected automatically in pseudo-C, callers/callees, and xrefs)."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "key": {"type": "string", "description": "Hex address (e.g. 0x401000) or symbol key."},
                "name": {"type": "string", "description": "Custom function name (empty clears)."},
                "comment": {"type": "string", "description": "Analyst note (empty clears)."},
                "bookmark": {"type": "boolean"}
            },
            "required": ["key"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let key = arg_str(&args, "key")?;
        let name = arg_opt_str(&args, "name")?;
        let comment = arg_opt_str(&args, "comment")?;
        let bookmark = args.get("bookmark").and_then(Value::as_bool);
        let ann = self
            .0
            .annotate(
                tid.as_deref(),
                &key,
                name.as_deref(),
                comment.as_deref(),
                bookmark,
            )
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("Annotated · {key}"), json!(ann)))
    }
}

#[async_trait]
impl Tool for ReWebStudyTool {
    fn name(&self) -> &str {
        "re_web_study"
    }
    fn description(&self) -> &str {
        "Clean-Room Study a public website/web app: SSRF-safe HTML & same-origin JS bundle analysis (stack/framework detection, routes, endpoints, GraphQL/tRPC ops, colors, fonts, optional headless Chromium screenshot, rebuild expectations)."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "url": {"type": "string"},
                "screenshot": {"type": "boolean"}
            },
            "required": ["url"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let url = arg_str(&args, "url")?;
        let shot = args
            .get("screenshot")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let mut rep = self
            .0
            .web_study(&url, shot)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        // Avoid dumping megabytes of base64 PNG into LLM context; return path + specs.
        rep.screenshot_base64 = None;
        Ok(format_val(format!("Web Study · {}", rep.title), json!(rep)))
    }
}

#[async_trait]
impl Tool for ReEvidenceTool {
    fn name(&self) -> &str {
        "re_evidence"
    }
    fn description(&self) -> &str {
        "List SHA-256 verified Evidence records produced during analysis."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "query": {"type": "string"} },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let q = arg_opt_str(&args, "query")?.unwrap_or_default();
        let items = self.0.list_evidence(&q).await;
        Ok(format_val(
            format!("Evidence ({})", items.len()),
            json!({ "evidence": items }),
        ))
    }
}

#[async_trait]
impl Tool for ReUnknownsTool {
    fn name(&self) -> &str {
        "re_unknowns"
    }
    fn description(&self) -> &str {
        "Track open RE questions ('Unknowns') with optimistic revision verification: resolving requires BOTH a resolution statement and a verified evidence_for ID from re_evidence."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ["list", "create", "update"]},
                "status": {"type": "string"},
                "id": {"type": "string"},
                "question": {"type": "string"},
                "domain": {"type": "string"},
                "severity": {"type": "string", "enum": ["low", "medium", "high", "critical"]},
                "based_on_revision": {"type": "integer"},
                "add_evidence_for": {"type": "string"},
                "add_evidence_against": {"type": "string"},
                "resolution": {"type": "string"}
            },
            "required": ["action"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let action = arg_str(&args, "action")?;
        match action.as_str() {
            "list" => {
                let st = arg_opt_str(&args, "status")?;
                let items = self.0.list_unknowns(st.as_deref()).await;
                Ok(format_val(
                    format!("Unknowns ({})", items.len()),
                    json!({ "unknowns": items }),
                ))
            }
            "create" => {
                let q = arg_str(&args, "question")?;
                let dom = arg_opt_str(&args, "domain")?.unwrap_or_else(|| "general".into());
                let sev = arg_opt_str(&args, "severity")?;
                let unk = self
                    .0
                    .create_unknown(CreateUnknownInput {
                        question: q,
                        domain: dom,
                        severity: sev,
                        probes: Vec::new(),
                    })
                    .await
                    .map_err(|e| ToolError::Failed(e.to_string()))?;
                Ok(format_val(
                    format!("Unknown created · {}", unk.id),
                    json!(unk),
                ))
            }
            "update" => {
                let id = arg_str(&args, "id")?;
                let rev = args
                    .get("based_on_revision")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| {
                        ToolError::InvalidArgs("based_on_revision is required".into())
                    })?;
                let unk = self
                    .0
                    .update_unknown(
                        &id,
                        UpdateUnknownInput {
                            based_on_revision: rev,
                            status: arg_opt_str(&args, "status")?,
                            severity: arg_opt_str(&args, "severity")?,
                            probes: None,
                            add_evidence_for: arg_opt_str(&args, "add_evidence_for")?,
                            add_evidence_against: arg_opt_str(&args, "add_evidence_against")?,
                            resolution: arg_opt_str(&args, "resolution")?,
                        },
                    )
                    .await
                    .map_err(|e| ToolError::Failed(e.to_string()))?;
                Ok(format_val(
                    format!("Unknown updated · {}", unk.id),
                    json!(unk),
                ))
            }
            other => Err(ToolError::InvalidArgs(format!(
                "unknown action '{other}' (expected list, create, update)"
            ))),
        }
    }
}

#[async_trait]
impl Tool for ReRebuildPlanTool {
    fn name(&self) -> &str {
        "re_rebuild_plan"
    }
    fn description(&self) -> &str {
        "Build the Study -> Resolve Unknowns -> Build & Verify expectations plan for an analyzed app or web study."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "target_id": {"type": "string"} },
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let val = self
            .0
            .rebuild_plan(tid.as_deref())
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val("Rebuild Plan", val))
    }
}

#[async_trait]
impl Tool for ReHostEngineTool {
    fn name(&self) -> &str {
        "re_host_engine"
    }
    fn description(&self) -> &str {
        "Run an optional installed host RE tool read-only on the active target (objdump, rizin, tshark)."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "target_id": {"type": "string"},
                "engine": {"type": "string", "enum": ["objdump", "rizin", "tshark"]},
                "args": {"type": "array", "items": {"type": "string"}}
            },
            "required": ["engine"],
            "additionalProperties": false
        })
    }
    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let tid = arg_opt_str(&args, "target_id")?;
        let eng = arg_str(&args, "engine")?;
        let extra: Vec<String> = args
            .get("args")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let val = self
            .0
            .run_host_tool(tid.as_deref(), &eng, &extra)
            .await
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(format_val(format!("Host Engine · {eng}"), val))
    }
}

pub fn register(registry: &mut ToolRegistry, manager: Arc<ReManager>) {
    registry.register(Arc::new(ReOverviewTool(manager.clone())));
    registry.register(Arc::new(ReModeTool(manager.clone())));
    registry.register(Arc::new(ReOpenTool(manager.clone())));
    registry.register(Arc::new(ReTriageTool(manager.clone())));
    registry.register(Arc::new(ReFunctionsTool(manager.clone())));
    registry.register(Arc::new(ReDisasmTool(manager.clone())));
    registry.register(Arc::new(RePseudocodeTool(manager.clone())));
    registry.register(Arc::new(ReXrefsTool(manager.clone())));
    registry.register(Arc::new(ReCallPathTool(manager.clone())));
    registry.register(Arc::new(ReFeaturePathsTool(manager.clone())));
    registry.register(Arc::new(ReStringsTool(manager.clone())));
    registry.register(Arc::new(ReBinaryTool(manager.clone())));
    registry.register(Arc::new(ReJsAnalyzeTool(manager.clone())));
    registry.register(Arc::new(ReJsSourceTool(manager.clone())));
    registry.register(Arc::new(ReJsTraceTool(manager.clone())));
    registry.register(Arc::new(ReJsDiffSourceTool(manager.clone())));
    registry.register(Arc::new(ReArchiveTool(manager.clone())));
    registry.register(Arc::new(ReFormatTool(manager.clone())));
    registry.register(Arc::new(ReCompareTool(manager.clone())));
    registry.register(Arc::new(ReAnnotateTool(manager.clone())));
    registry.register(Arc::new(ReWebStudyTool(manager.clone())));
    registry.register(Arc::new(ReEvidenceTool(manager.clone())));
    registry.register(Arc::new(ReUnknownsTool(manager.clone())));
    registry.register(Arc::new(ReRebuildPlanTool(manager.clone())));
    registry.register(Arc::new(ReHostEngineTool(manager)));
}
