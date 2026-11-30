//! Antigravity CLI (`agy`) integration via the Agent Client Protocol (ACP).
//!
//! When `agy` is installed on the user's machine, Kern discovers the models
//! available on their Google AI subscription (`agy models`) and runs turns
//! through `agy acp` over stdio JSON-RPC, streaming updates and permission
//! prompts into Kern's native event bus and SQLite store.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use kern_agent::{ApprovalRequest, Approver};
use kern_provider::Catalog;
use kern_schema::event::EventPayload;
use kern_schema::message::{Message, Part, PartData, Role, ToolStatus};
use kern_schema::model::{ModelCost, ModelInfo, ModelLimit, ModelModalities, ProviderInfo};
use kern_schema::{now_ms, MessageId, PartId, Session, Tokens, KERN_VERSION};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, Command};
use tokio_util::sync::CancellationToken;

use crate::api::{ApiError, ApiResult};
use crate::AppState;

pub const PROVIDER_ID: &str = "antigravity";

/// Locates the `agy` binary on the host (`KERN_AGY_BIN`, `$PATH`, or common
/// user-local install locations).
pub fn find_agy_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("KERN_AGY_BIN") {
        let path = PathBuf::from(explicit.trim());
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(agy_exe_name());
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(home) = dirs_home() {
        for rel in [".local/bin/agy", "bin/agy"] {
            let candidate = home.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for sys in ["/usr/local/bin/agy", "/opt/homebrew/bin/agy"] {
        let candidate = PathBuf::from(sys);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn agy_exe_name() -> &'static str {
    if cfg!(windows) {
        "agy.exe"
    } else {
        "agy"
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Strips ANSI CSI/OSC sequences and carriage-return spinner fragments from
/// `agy models` output and extracts `(model_id, display_name)` pairs.
pub fn parse_agy_models_output(raw: &str) -> Vec<(String, String)> {
    let cleaned = strip_ansi(raw);
    let mut models = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for segment in cleaned.split(['\n', '\r']) {
        let line = segment.trim();
        if line.is_empty()
            || line.starts_with("Fetching")
            || line.contains("Fetching available models")
        {
            continue;
        }
        // Expected format: `<model-id>   <Human Readable Name>`
        let mut parts = line.splitn(2, |c: char| c.is_whitespace());
        let Some(id) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let rest = parts.next().map(str::trim).unwrap_or("");
        // Model IDs are lowercase/digits/hyphens/dots without spaces.
        if !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            continue;
        }
        if rest.is_empty() || !seen.insert(id.to_string()) {
            continue;
        }
        models.push((id.to_string(), rest.to_string()));
    }
    models
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for nc in chars.by_ref() {
                    if ('@'..='~').contains(&nc) {
                        break;
                    }
                }
            }
            continue;
        }
        // Skip Braille spinner characters (`⠋`..`⣿`).
        if ('\u{2800}'..='\u{28FF}').contains(&c) {
            continue;
        }
        out.push(c);
    }
    out
}

/// Queries `agy models` (with a short timeout) to discover available models.
pub async fn discover_models(agy_bin: &Path) -> Vec<(String, String)> {
    let fut = Command::new(agy_bin)
        .arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();

    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(10), fut).await else {
        return Vec::new();
    };
    let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
    if combined.trim().is_empty() {
        combined = String::from_utf8_lossy(&output.stderr).into_owned();
    }
    parse_agy_models_output(&combined)
}

/// Builds a `ProviderInfo` for the Antigravity CLI provider.
pub fn build_provider(models: Vec<(String, String)>) -> ProviderInfo {
    let mut map = BTreeMap::new();
    for (id, name) in models {
        let reasoning = id.contains("thinking")
            || id.ends_with("-high")
            || id.ends_with("-xhigh")
            || id.ends_with("-medium")
            || id.ends_with("-low");
        let family = if id.starts_with("gemini-") {
            Some("gemini".to_string())
        } else if id.starts_with("claude-") {
            Some("claude".to_string())
        } else if id.starts_with("gpt-") {
            Some("gpt".to_string())
        } else {
            None
        };
        map.insert(
            id.clone(),
            ModelInfo {
                id,
                name,
                family,
                api: None,
                cost: ModelCost::default(),
                limit: ModelLimit {
                    context: 1_048_576,
                    output: 65_536,
                },
                modalities: ModelModalities {
                    input: vec!["text".into(), "image".into()],
                    output: vec!["text".into()],
                },
                reasoning,
                tool_call: true,
                attachment: true,
                variants: Vec::new(),
                release_date: None,
                status: None,
            },
        );
    }
    ProviderInfo {
        id: PROVIDER_ID.to_string(),
        name: "Antigravity (Google AI)".to_string(),
        env: Vec::new(),
        api: Some("acp://agy".to_string()),
        doc: None,
        integration_id: Some(PROVIDER_ID.to_string()),
        models: map,
    }
}

/// Discovers `agy` and registers the `antigravity` provider in `catalog`.
pub async fn register_in_catalog(catalog: &mut Catalog) {
    let Some(bin) = find_agy_binary() else {
        return;
    };
    let models = discover_models(&bin).await;
    if models.is_empty() {
        tracing::debug!(path = %bin.display(), "agy found but returned no models");
        return;
    }
    tracing::info!(
        path = %bin.display(),
        count = models.len(),
        "registered Antigravity CLI models"
    );
    catalog
        .models
        .providers
        .insert(PROVIDER_ID.to_string(), build_provider(models));
}

/// `GET /api/auth/antigravity/status`
pub async fn status_handler(State(state): State<AppState>) -> Json<Value> {
    let bin = find_agy_binary();
    let model_count = state
        .catalog
        .read()
        .ok()
        .and_then(|c| c.models.providers.get(PROVIDER_ID).map(|p| p.models.len()))
        .unwrap_or(0);
    Json(json!({
        "installed": bin.is_some(),
        "binary": bin.map(|p| p.display().to_string()),
        "modelCount": model_count,
    }))
}

/// `POST /api/auth/antigravity/login` — triggers `agy acp --login` for Google
/// OAuth and refreshes the Antigravity catalog entries afterwards.
pub async fn login_handler(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let bin = find_agy_binary().ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "Antigravity CLI (agy) is not installed on this machine",
        )
    })?;
    let output = tokio::time::timeout(
        Duration::from_secs(180),
        Command::new(&bin)
            .args(["acp", "--login"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output(),
    )
    .await
    .map_err(|_| ApiError::new(StatusCode::GATEWAY_TIMEOUT, "Google login timed out"))?
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let msg = if err.is_empty() {
            "Antigravity Google login failed".to_string()
        } else {
            err
        };
        return Err(ApiError::new(StatusCode::BAD_GATEWAY, msg));
    }

    let models = discover_models(&bin).await;
    let count = models.len();
    if !models.is_empty() {
        if let Ok(mut catalog) = state.catalog.write() {
            catalog
                .models
                .providers
                .insert(PROVIDER_ID.to_string(), build_provider(models));
        }
    }
    Ok(Json(json!({
        "ok": true,
        "modelCount": count,
    })))
}

struct AcpRpc {
    stdin: ChildStdin,
    next_id: u64,
}

impl AcpRpc {
    async fn send_request(&mut self, method: &str, params: Value) -> Result<u64, String> {
        let id = self.next_id;
        self.next_id += 1;
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        self.write_line(&payload).await?;
        Ok(id)
    }

    async fn send_response(&mut self, id: Value, result: Value) -> Result<(), String> {
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result,
        });
        self.write_line(&payload).await
    }

    async fn send_notification(&mut self, method: &str, params: Value) -> Result<(), String> {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        self.write_line(&payload).await
    }

    async fn write_line(&mut self, payload: &Value) -> Result<(), String> {
        let mut line = serde_json::to_string(payload).map_err(|e| e.to_string())?;
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        self.stdin.flush().await.map_err(|e| e.to_string())
    }
}

/// Runs a single prompt turn through `agy acp` and bridges streaming updates
/// and permission requests to `state.store` and `state.bus`.
pub async fn run_acp_turn(
    state: AppState,
    session: Session,
    prompt: crate::QueuedPrompt,
    approver: Arc<dyn Approver>,
    cancel: CancellationToken,
    workspace: PathBuf,
    model_id: String,
) -> Result<bool, String> {
    let bin = find_agy_binary()
        .ok_or_else(|| "Antigravity CLI (agy) is not installed on this machine".to_string())?;

    let mut child = Command::new(&bin)
        .arg("acp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn agy acp: {e}"))?;

    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "missing stdin on agy acp".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "missing stdout on agy acp".to_string())?;
    let mut lines = BufReader::new(stdout).lines();
    let mut rpc = AcpRpc { stdin, next_id: 1 };

    // 1. Initialize
    let init_id = rpc
        .send_request(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": {},
                "clientInfo": { "name": "kern", "version": KERN_VERSION },
            }),
        )
        .await?;
    wait_for_response(&mut lines, init_id, &cancel).await?;

    // 2. Authenticate with Google OAuth credentials managed by `agy`.
    let auth_id = rpc
        .send_request("authenticate", json!({ "methodId": "oauth-personal" }))
        .await?;
    if let Err(err) = wait_for_response(&mut lines, auth_id, &cancel).await {
        let _ = child.kill().await;
        return Err(format!(
            "Antigravity authentication required ({err}). Sign in from Settings → Antigravity or run `agy acp --login`."
        ));
    }

    // 3. Resume or create ACP session.
    let kv_key = format!("antigravity.acp_session.{}", session.id);
    let cwd = workspace.display().to_string();
    let stored_sid = state
        .store
        .kv_get(&kv_key)
        .ok()
        .flatten()
        .and_then(|v| v.as_str().map(ToOwned::to_owned));

    let acp_session_id = if let Some(existing) = stored_sid {
        let load_id = rpc
            .send_request(
                "session/load",
                json!({ "sessionId": existing, "cwd": cwd, "mcpServers": [] }),
            )
            .await?;
        match wait_for_response(&mut lines, load_id, &cancel).await {
            Ok(_) => existing,
            Err(_) => {
                let new_id = rpc
                    .send_request("session/new", json!({ "cwd": cwd, "mcpServers": [] }))
                    .await?;
                let res = wait_for_response(&mut lines, new_id, &cancel).await?;
                let sid = res
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "missing sessionId from agy acp".to_string())?
                    .to_string();
                let _ = state.store.kv_set(&kv_key, &Value::String(sid.clone()));
                sid
            }
        }
    } else {
        let new_id = rpc
            .send_request("session/new", json!({ "cwd": cwd, "mcpServers": [] }))
            .await?;
        let res = wait_for_response(&mut lines, new_id, &cancel).await?;
        let sid = res
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing sessionId from agy acp".to_string())?
            .to_string();
        let _ = state.store.kv_set(&kv_key, &Value::String(sid.clone()));
        sid
    };

    // 4. Select the requested Antigravity model.
    let set_model_id = rpc
        .send_request(
            "session/set_model",
            json!({ "sessionId": acp_session_id, "modelId": model_id }),
        )
        .await?;
    let _ = wait_for_response(&mut lines, set_model_id, &cancel).await;

    // 5. Create assistant message in Kern store.
    let started = now_ms();
    let assistant = Message {
        id: MessageId::new(),
        session_id: session.id.clone(),
        role: Role::Assistant,
        seq: state.store.next_seq(&session.id).unwrap_or(1),
        time_created: started,
        time_updated: started,
        model: Some(format!("{PROVIDER_ID}/{model_id}")),
        agent: session.agent.clone(),
    };
    state
        .store
        .add_message(&assistant)
        .map_err(|e| e.to_string())?;
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::MessageCreated {
            message: assistant.clone(),
        },
    );

    let mut next_ordinal: u32 = 0;
    let step_start = Part {
        id: PartId::new(),
        message_id: assistant.id.clone(),
        session_id: assistant.session_id.clone(),
        ordinal: next_ordinal,
        data: PartData::StepStart,
        time_created: started,
        time_updated: started,
    };
    next_ordinal += 1;
    let _ = state.store.put_part(&step_start);
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::PartCreated { part: step_start },
    );

    // 6. Build prompt blocks and send `session/prompt`.
    let mut prompt_blocks: Vec<Value> = prompt
        .texts
        .iter()
        .filter(|t| !t.trim().is_empty())
        .map(|t| json!({ "type": "text", "text": t }))
        .collect();
    for img in &prompt.images {
        prompt_blocks.push(json!({
            "type": "image",
            "mimeType": img.mime,
            "data": img.data,
        }));
    }
    if prompt_blocks.is_empty() {
        prompt_blocks.push(json!({ "type": "text", "text": "" }));
    }

    let prompt_req_id = rpc
        .send_request(
            "session/prompt",
            json!({
                "sessionId": acp_session_id,
                "prompt": prompt_blocks,
            }),
        )
        .await?;

    // 7. Stream updates until `prompt_req_id` finishes or is cancelled.
    let mut text_part: Option<Part> = None;
    let mut reasoning_part: Option<Part> = None;
    let mut tool_parts: HashMap<String, Part> = HashMap::new();
    let mut interrupted = false;
    let mut finish_reason: Option<String> = None;
    let mut final_tokens = Tokens::default();

    loop {
        let line_opt = tokio::select! {
            _ = cancel.cancelled() => {
                let _ = rpc.send_notification("session/cancel", json!({ "sessionId": acp_session_id })).await;
                interrupted = true;
                break;
            }
            res = lines.next_line() => {
                match res {
                    Ok(opt) => opt,
                    Err(e) => {
                        let _ = child.kill().await;
                        return Err(format!("agy acp read error: {e}"));
                    }
                }
            }
        };

        let Some(line) = line_opt else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };

        // Final response to `session/prompt`.
        if msg.get("id").and_then(Value::as_u64) == Some(prompt_req_id) {
            if let Some(err) = msg.get("error") {
                let err_msg = err
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Antigravity prompt failed")
                    .to_string();
                let _ = child.kill().await;
                return Err(err_msg);
            }
            if let Some(result) = msg.get("result") {
                finish_reason = result
                    .get("stopReason")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                if let Some(usage) = result.get("usage") {
                    final_tokens = Tokens {
                        input: usage
                            .get("inputTokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        output: usage
                            .get("outputTokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        reasoning: usage
                            .get("thoughtTokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        cache_read: usage
                            .get("cachedReadTokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        cache_write: usage
                            .get("cachedWriteTokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    };
                }
            }
            break;
        }

        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        if method == "session/request_permission" {
            if let Some(req_id) = msg.get("id").cloned() {
                let params = msg.get("params").cloned().unwrap_or(Value::Null);
                let approved =
                    handle_permission_request(&state, &session, &approver, &params).await;
                let option_id = select_permission_option(&params, approved);
                let result = if let Some(oid) = option_id {
                    json!({ "outcome": { "outcome": "selected", "optionId": oid } })
                } else {
                    json!({ "outcome": { "outcome": "cancelled" } })
                };
                let _ = rpc.send_response(req_id, result).await;
            }
            continue;
        }

        if method == "session/update" {
            let Some(update) = msg.pointer("/params/update") else {
                continue;
            };
            let kind = update
                .get("sessionUpdate")
                .and_then(Value::as_str)
                .unwrap_or("");
            match kind {
                "agent_message_chunk" => {
                    if let Some(delta) = update.pointer("/content/text").and_then(Value::as_str) {
                        if !delta.is_empty() {
                            append_text_delta(
                                &state,
                                &assistant,
                                &mut text_part,
                                &mut next_ordinal,
                                delta,
                                false,
                            );
                        }
                    }
                }
                "agent_thought_chunk" => {
                    if let Some(delta) = update.pointer("/content/text").and_then(Value::as_str) {
                        if !delta.is_empty() {
                            append_text_delta(
                                &state,
                                &assistant,
                                &mut reasoning_part,
                                &mut next_ordinal,
                                delta,
                                true,
                            );
                        }
                    }
                }
                "tool_call" | "tool_call_update" => {
                    // Close open streaming text/reasoning parts so tool calls interleave cleanly.
                    text_part = None;
                    reasoning_part = None;
                    handle_tool_update(
                        &state,
                        &assistant,
                        &mut tool_parts,
                        &mut next_ordinal,
                        update,
                    );
                }
                _ => {}
            }
        }
    }

    let finished_at = now_ms();
    let reason = if interrupted {
        "cancelled".to_string()
    } else {
        finish_reason.unwrap_or_else(|| "end_turn".to_string())
    };
    let step_finish = Part {
        id: PartId::new(),
        message_id: assistant.id.clone(),
        session_id: assistant.session_id.clone(),
        ordinal: next_ordinal,
        data: PartData::StepFinish {
            reason,
            cost: 0.0,
            tokens: final_tokens,
        },
        time_created: finished_at,
        time_updated: finished_at,
    };
    let _ = state.store.put_part(&step_finish);
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::PartCreated { part: step_finish },
    );
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::SessionIdle {
            session_id: session.id.clone(),
        },
    );
    let _ = child.kill().await;
    Ok(interrupted)
}

async fn wait_for_response(
    lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    expected_id: u64,
    cancel: &CancellationToken,
) -> Result<Value, String> {
    loop {
        let line_opt = tokio::select! {
            _ = cancel.cancelled() => return Err("cancelled".to_string()),
            res = lines.next_line() => res.map_err(|e| e.to_string())?,
        };
        let Some(line) = line_opt else {
            return Err("agy acp exited unexpectedly".to_string());
        };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if msg.get("id").and_then(Value::as_u64) == Some(expected_id) {
            if let Some(err) = msg.get("error") {
                return Err(err
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("ACP error")
                    .to_string());
            }
            return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
        }
    }
}

fn append_text_delta(
    state: &AppState,
    assistant: &Message,
    slot: &mut Option<Part>,
    next_ordinal: &mut u32,
    delta: &str,
    is_reasoning: bool,
) {
    let now = now_ms();
    if let Some(part) = slot.as_mut() {
        match &mut part.data {
            PartData::Text { text } | PartData::Reasoning { text } => text.push_str(delta),
            _ => {}
        }
        part.time_updated = now;
        let _ = state.store.put_part(part);
        let _ = state.bus.publish(
            assistant.session_id.as_str(),
            EventPayload::PartUpdated { part: part.clone() },
        );
    } else {
        let ordinal = *next_ordinal;
        *next_ordinal += 1;
        let part = Part {
            id: PartId::new(),
            message_id: assistant.id.clone(),
            session_id: assistant.session_id.clone(),
            ordinal,
            data: if is_reasoning {
                PartData::Reasoning {
                    text: delta.to_string(),
                }
            } else {
                PartData::Text {
                    text: delta.to_string(),
                }
            },
            time_created: now,
            time_updated: now,
        };
        let _ = state.store.put_part(&part);
        let _ = state.bus.publish(
            assistant.session_id.as_str(),
            EventPayload::PartCreated { part: part.clone() },
        );
        *slot = Some(part);
    }
}

fn handle_tool_update(
    state: &AppState,
    assistant: &Message,
    tool_parts: &mut HashMap<String, Part>,
    next_ordinal: &mut u32,
    update: &Value,
) {
    let call_id = update
        .get("toolCallId")
        .and_then(Value::as_str)
        .unwrap_or("tool")
        .to_string();
    let title = update
        .get("title")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let kind = update
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("tool")
        .to_string();
    let status = match update.get("status").and_then(Value::as_str) {
        Some("completed") => ToolStatus::Completed,
        Some("failed") | Some("error") => ToolStatus::Error,
        Some("in_progress") => ToolStatus::Running,
        _ => ToolStatus::Running,
    };
    let input = update.get("rawInput").cloned().unwrap_or_else(|| json!({}));
    let output_text = update.get("rawOutput").and_then(|v| {
        v.as_str()
            .map(ToOwned::to_owned)
            .or_else(|| Some(v.to_string()))
    });

    let now = now_ms();
    if let Some(part) = tool_parts.get_mut(&call_id) {
        if let PartData::Tool {
            status: st,
            title: tl,
            output: out,
            time_end,
            ..
        } = &mut part.data
        {
            *st = status;
            if let Some(t) = title {
                *tl = Some(t);
            }
            if let Some(o) = output_text {
                *out = Some(o);
            }
            if matches!(status, ToolStatus::Completed | ToolStatus::Error) {
                *time_end = Some(now);
            }
        }
        part.time_updated = now;
        let _ = state.store.put_part(part);
        let _ = state.bus.publish(
            assistant.session_id.as_str(),
            EventPayload::PartUpdated { part: part.clone() },
        );
    } else {
        let ordinal = *next_ordinal;
        *next_ordinal += 1;
        let part = Part {
            id: PartId::new(),
            message_id: assistant.id.clone(),
            session_id: assistant.session_id.clone(),
            ordinal,
            data: PartData::Tool {
                call_id: call_id.clone(),
                tool: kind,
                status,
                title,
                input,
                output: output_text,
                error: None,
                time_start: Some(now),
                time_end: None,
            },
            time_created: now,
            time_updated: now,
        };
        let _ = state.store.put_part(&part);
        let _ = state.bus.publish(
            assistant.session_id.as_str(),
            EventPayload::PartCreated { part: part.clone() },
        );
        tool_parts.insert(call_id, part);
    }
}

async fn handle_permission_request(
    state: &AppState,
    session: &Session,
    approver: &Arc<dyn Approver>,
    params: &Value,
) -> bool {
    let tool_call = params.get("toolCall").unwrap_or(&Value::Null);
    let title = tool_call
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Antigravity action")
        .to_string();
    let kind = tool_call
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("antigravity")
        .to_string();
    let perm_id = PartId::new().to_string();
    let metadata = json!({ "toolCall": tool_call });
    let req = ApprovalRequest {
        id: perm_id.clone(),
        session_id: session.id.clone(),
        permission: kind.clone(),
        pattern: "*".to_string(),
        title: title.clone(),
        metadata: metadata.clone(),
    };
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::PermissionAsked {
            id: perm_id.clone(),
            session_id: session.id.clone(),
            permission: kind,
            pattern: "*".to_string(),
            title,
            metadata,
        },
    );
    let approved = approver.ask(&req).await;
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::PermissionReplied {
            id: perm_id,
            session_id: session.id.clone(),
            reply: if approved {
                kern_schema::PermissionAction::Allow
            } else {
                kern_schema::PermissionAction::Deny
            },
        },
    );
    approved
}

fn select_permission_option(params: &Value, approved: bool) -> Option<String> {
    let options = params.get("options")?.as_array()?;
    let preferred_kinds: &[&str] = if approved {
        &["allow_once", "allow_always"]
    } else {
        &["reject_once", "reject_always"]
    };
    for target in preferred_kinds {
        if let Some(opt) = options
            .iter()
            .find(|o| o.get("kind").and_then(Value::as_str) == Some(*target))
        {
            if let Some(id) = opt.get("optionId").and_then(Value::as_str) {
                return Some(id.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_models_with_spinner_ansi() {
        let sample = "\r\x1b[2K⠋ Fetching available models...\r\x1b[2Kgemini-4-hydrogen-high    Gemini 4 Hydrogen (High)\nclaude-sonnet-4-6         Claude Sonnet 4.6 (Thinking)\n";
        let parsed = parse_agy_models_output(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[0],
            (
                "gemini-4-hydrogen-high".into(),
                "Gemini 4 Hydrogen (High)".into()
            )
        );
        assert_eq!(
            parsed[1],
            (
                "claude-sonnet-4-6".into(),
                "Claude Sonnet 4.6 (Thinking)".into()
            )
        );
    }

    #[test]
    fn builds_antigravity_provider_with_expected_metadata() {
        let provider = build_provider(vec![(
            "gemini-4-hydrogen-high".into(),
            "Gemini 4 Hydrogen (High)".into(),
        )]);
        assert_eq!(provider.id, "antigravity");
        let model = provider
            .models
            .get("gemini-4-hydrogen-high")
            .expect("model");
        assert!(model.reasoning);
        assert!(model.tool_call);
        assert_eq!(model.family.as_deref(), Some("gemini"));
    }
}
