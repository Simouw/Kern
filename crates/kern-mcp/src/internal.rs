//! Kern's built-in internal MCP server (`kern`) bundling reverse engineering
//! (`rea`) and external UI engineering skills alongside workspace tools.
//!
//! Works two ways:
//! 1. In-process inside every Kern agent session (`kern_skills_*` tools).
//! 2. Over stdio JSON-RPC 2.0 via `kern mcp-server` (`tools/list`, `tools/call`,
//!    `resources/list`, `resources/read` with `kern://skill/<slug>` URIs).

use std::path::{Path, PathBuf};

use kern_core::PermissionEngine;
use kern_schema::PermissionRules;
use kern_tools::{ToolContext, ToolRegistry};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinSkillBadge {
    pub slug: String,
    pub display_name: String,
    pub category: String,
    pub file_count: usize,
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinMcpInfo {
    pub name: String,
    pub protocol_version: String,
    pub status: String,
    pub skill_count: usize,
    pub re_skill_count: usize,
    pub ui_skill_count: usize,
    pub host_rea_cli: Option<String>,
    pub tools: Vec<String>,
    pub skills: Vec<BuiltinSkillBadge>,
}

/// Detects whether an external `rea` / `rea-agents` binary exists on `$PATH`.
pub fn detect_host_rea() -> Option<String> {
    let path_var = std::env::var_os("PATH")?;
    let candidates = if cfg!(windows) {
        ["rea.exe", "rea.cmd", "rea-agents.exe", "rea-agents.cmd"].as_slice()
    } else {
        ["rea", "rea-agents"].as_slice()
    };
    for dir in std::env::split_paths(&path_var) {
        for bin in candidates {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// Metadata snapshot for CLI (`kern mcp`), API (`/api/mcp/builtin`), and UI Settings.
pub fn builtin_mcp_info(workspace: Option<&Path>) -> BuiltinMcpInfo {
    let mut dirs = Vec::new();
    if let Some(ws) = workspace {
        dirs.push(ws.join(".kern/skills"));
        dirs.push(ws.join(".agents/skills"));
    }
    let skills_full = kern_skills::list_skills(None, None, &dirs);
    let (_, re_count, ui_count) = kern_skills::builtin_counts();
    let skills = skills_full
        .into_iter()
        .map(|s| BuiltinSkillBadge {
            slug: s.slug,
            display_name: s.display_name,
            category: s.category,
            file_count: s.file_count,
            description: s.description,
        })
        .collect::<Vec<_>>();

    BuiltinMcpInfo {
        name: "kern-internal".to_string(),
        protocol_version: "2025-06-18".to_string(),
        status: "active".to_string(),
        skill_count: skills.len(),
        re_skill_count: re_count,
        ui_skill_count: ui_count,
        host_rea_cli: detect_host_rea(),
        tools: vec![
            "kern_skills_list".to_string(),
            "kern_skill_load".to_string(),
            "kern_skills_search".to_string(),
        ],
        skills,
    }
}

/// Runs Kern's built-in internal MCP server over newline-delimited stdio JSON-RPC 2.0.
pub async fn run_stdio_server(workspace: PathBuf, tools: ToolRegistry) -> Result<(), String> {
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();
    let permissions = PermissionEngine::new(PermissionRules::default(), &workspace);
    let ctx = ToolContext::new(&workspace, permissions);

    while let Some(line) = lines
        .next_line()
        .await
        .map_err(|err| format!("read stdio MCP frame: {err}"))?
    {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(err) => {
                let resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {"code": -32700, "message": format!("parse error: {err}")}
                });
                write_frame(&mut stdout, &resp).await?;
                continue;
            }
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        if method == "notifications/initialized" || id.is_none() {
            continue;
        }
        let req_id = id.unwrap_or(Value::Null);

        let response = match dispatch(method, &params, &tools, &ctx, &workspace).await {
            Ok(result) => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": result,
            }),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {"code": code, "message": message},
            }),
        };
        write_frame(&mut stdout, &response).await?;
    }

    Ok(())
}

async fn write_frame(stdout: &mut tokio::io::Stdout, value: &Value) -> Result<(), String> {
    let mut payload =
        serde_json::to_string(value).map_err(|err| format!("serialize MCP response: {err}"))?;
    payload.push('\n');
    stdout
        .write_all(payload.as_bytes())
        .await
        .map_err(|err| format!("write MCP response: {err}"))?;
    stdout
        .flush()
        .await
        .map_err(|err| format!("flush MCP response: {err}"))?;
    Ok(())
}

async fn dispatch(
    method: &str,
    params: &Value,
    tools: &ToolRegistry,
    ctx: &ToolContext,
    workspace: &Path,
) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {
                "tools": {"listChanged": false},
                "resources": {"subscribe": false, "listChanged": false}
            },
            "serverInfo": {
                "name": "kern-internal",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let defs: Vec<Value> = tools
                .definitions()
                .into_iter()
                .map(|def| {
                    json!({
                        "name": def.name,
                        "description": def.description,
                        "inputSchema": def.parameters,
                    })
                })
                .collect();
            Ok(json!({"tools": defs}))
        }
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .ok_or((-32602, "missing tool name".to_string()))?;
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let tool = tools
                .get(name)
                .ok_or((-32601, format!("unknown tool: {name}")))?;
            match tool.execute(ctx, args).await {
                Ok(out) => Ok(json!({
                    "content": [{"type": "text", "text": out.output}],
                    "isError": false,
                })),
                Err(err) => Ok(json!({
                    "content": [{"type": "text", "text": err.to_string()}],
                    "isError": true,
                })),
            }
        }
        "resources/list" => {
            let dirs = vec![
                workspace.join(".kern/skills"),
                workspace.join(".agents/skills"),
            ];
            let resources: Vec<Value> = kern_skills::list_skills(None, None, &dirs)
                .into_iter()
                .map(|skill| {
                    json!({
                        "uri": format!("kern://skill/{}", skill.slug),
                        "name": skill.display_name,
                        "description": skill.description,
                        "mimeType": "text/markdown",
                    })
                })
                .collect();
            Ok(json!({"resources": resources}))
        }
        "resources/read" => {
            let uri = params
                .get("uri")
                .and_then(Value::as_str)
                .ok_or((-32602, "missing resource uri".to_string()))?;
            let slug = uri
                .strip_prefix("kern://skill/")
                .ok_or((-32602, format!("unsupported resource URI: {uri}")))?;
            let (skill_slug, rel_path) = match slug.split_once('/') {
                Some((s, p)) => (s, Some(p)),
                None => (slug, None),
            };
            let dirs = vec![
                workspace.join(".kern/skills"),
                workspace.join(".agents/skills"),
            ];
            let doc = kern_skills::read_skill(skill_slug, rel_path, None, &dirs)
                .map_err(|err| (-32004, err))?;
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "text/markdown",
                    "text": doc.content,
                }]
            }))
        }
        _ => Err((-32601, format!("unsupported MCP method: {method}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn builtin_mcp_exposes_skill_tools_and_resources() {
        let info = builtin_mcp_info(None);
        assert_eq!(info.name, "kern-internal");
        assert!(info.skill_count >= 35);
        assert!(info.re_skill_count >= 1);
        assert!(info.ui_skill_count >= 30);

        let dir = tempfile::tempdir().expect("tmp");
        let tools = ToolRegistry::builtin();
        let permissions = PermissionEngine::new(PermissionRules::default(), dir.path());
        let ctx = ToolContext::new(dir.path(), permissions);

        let res = dispatch(
            "resources/read",
            &json!({"uri": "kern://skill/rea"}),
            &tools,
            &ctx,
            dir.path(),
        )
        .await
        .expect("read rea resource");
        let text = res["contents"][0]["text"].as_str().unwrap_or_default();
        assert!(text.contains("REA"));
    }
}
