//! Process-isolated bridge used by T0 native executables and the T3 Node bridge.
//!
//! Protocol: one JSON object per line over stdio. The host sends requests with
//! an id and waits for the matching response. stdout is reserved for JSON-RPC;
//! plugins must log to stderr.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use rcode_tools::{Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;

use crate::quickjs::{QuickJsPluginRuntime, QuickJsToolAdapter};
use crate::wasm::{WasmPluginRuntime, WasmToolAdapter};
use crate::{triage, PluginManifest, RuntimeLevel};

#[derive(Debug, thiserror::Error)]
pub enum PluginRuntimeError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("timeout")]
    Timeout,
    #[error("plugin returned an error: {0}")]
    Remote(String),
}

struct Inner {
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    stdout: Mutex<BufReader<ChildStdout>>,
    next_id: AtomicU64,
}

pub struct PluginRuntime {
    inner: Arc<Inner>,
    timeout: Duration,
}

impl PluginRuntime {
    pub async fn start(
        manifest: &PluginManifest,
        workspace: &PathBuf,
        config: Value,
    ) -> Result<Self, PluginRuntimeError> {
        let (program, args) = manifest
            .entrypoint
            .split_first()
            .ok_or_else(|| PluginRuntimeError::Protocol("empty plugin entrypoint".into()))?;
        let mut child = Command::new(program)
            .args(args)
            .current_dir(workspace)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("RCODE_PLUGIN", "1")
            .kill_on_drop(true)
            .spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| PluginRuntimeError::Protocol("missing plugin stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| PluginRuntimeError::Protocol("missing plugin stdout".into()))?;
        let runtime = Self {
            inner: Arc::new(Inner {
                child: Mutex::new(child),
                stdin: Mutex::new(stdin),
                stdout: Mutex::new(BufReader::new(stdout)),
                next_id: AtomicU64::new(1),
            }),
            timeout: Duration::from_secs(30),
        };
        runtime
            .request(
                "initialize",
                json!({
                    "manifest": manifest,
                    "capabilities": manifest.capabilities,
                    "config": config,
                }),
            )
            .await?;
        Ok(runtime)
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<ToolOutput, ToolError> {
        let result = self
            .request("tool", json!({"name": name, "arguments": arguments}))
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        let output = result
            .get("output")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        Ok(ToolOutput {
            title: result
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(name)
                .to_string(),
            output,
            metadata: result.get("metadata").cloned().unwrap_or(Value::Null),
        })
    }

    pub async fn call_hook(&self, name: &str, payload: Value) -> Result<Value, PluginRuntimeError> {
        self.request("hook", json!({"name": name, "payload": payload}))
            .await
    }

    pub async fn shutdown(&self) {
        let _ = self.request("shutdown", Value::Null).await;
        if let Ok(mut child) = self.inner.child.try_lock() {
            let _ = child.kill().await;
        }
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, PluginRuntimeError> {
        let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        {
            let mut stdin = self.inner.stdin.lock().await;
            let mut line = serde_json::to_vec(&message)
                .map_err(|error| PluginRuntimeError::Protocol(error.to_string()))?;
            line.push(b'\n');
            stdin.write_all(&line).await?;
            stdin.flush().await?;
        }
        let read = async {
            let mut stdout = self.inner.stdout.lock().await;
            loop {
                let mut line = String::new();
                if stdout.read_line(&mut line).await? == 0 {
                    return Err(PluginRuntimeError::Protocol(
                        "plugin exited without a response".into(),
                    ));
                }
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if value.get("id").and_then(Value::as_u64) == Some(id) {
                    if let Some(error) = value.get("error") {
                        return Err(PluginRuntimeError::Remote(
                            error
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("plugin error")
                                .to_string(),
                        ));
                    }
                    return Ok(value.get("result").cloned().unwrap_or(Value::Null));
                }
            }
        };
        tokio::time::timeout(self.timeout, read)
            .await
            .map_err(|_| PluginRuntimeError::Timeout)?
    }
}

pub struct PluginToolAdapter {
    runtime: Arc<PluginRuntime>,
    name: String,
    call_name: String,
    description: String,
    schema: Value,
}

impl PluginToolAdapter {
    pub fn new(runtime: Arc<PluginRuntime>, plugin_id: &str, tool: &crate::PluginTool) -> Self {
        Self {
            runtime,
            name: format!(
                "plugin__{}__{}",
                plugin_id.replace(['/', '.', ':'], "_"),
                tool.name
            ),
            call_name: tool.name.clone(),
            description: tool.description.clone(),
            schema: if tool.input_schema.is_null() {
                json!({"type": "object"})
            } else {
                tool.input_schema.clone()
            },
        }
    }
}

#[async_trait]
impl Tool for PluginToolAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn parameters(&self) -> Value {
        self.schema.clone()
    }

    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        self.runtime.call_tool(&self.call_name, args).await
    }
}

/// Loads enabled T1/T3 plugins from config and registers their declared tools.
pub async fn register_tools(
    registry: &mut ToolRegistry,
    plugins: &[rcode_schema::PluginConfig],
    t3_enabled: bool,
    workspace: &std::path::Path,
) -> Vec<(String, Result<usize, String>)> {
    let mut report = Vec::new();
    for plugin in plugins.iter().filter(|plugin| plugin.enabled) {
        let Some(path) = plugin.manifest.as_deref() else {
            report.push((plugin.id.clone(), Err("no manifest path".into())));
            continue;
        };
        let manifest: PluginManifest = match std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
        {
            Some(manifest) => manifest,
            None => {
                report.push((plugin.id.clone(), Err("invalid manifest".into())));
                continue;
            }
        };
        if manifest.id != plugin.id {
            report.push((
                plugin.id.clone(),
                Err("manifest id does not match configuration".into()),
            ));
            continue;
        }
        let level = match triage(&manifest, t3_enabled) {
            Ok(level) => level,
            Err(error) => {
                report.push((plugin.id.clone(), Err(error)));
                continue;
            }
        };
        let count = manifest.tools.len();
        match level {
            RuntimeLevel::T0 | RuntimeLevel::T3 => {
                let runtime = match PluginRuntime::start(
                    &manifest,
                    &workspace.to_path_buf(),
                    plugin.config.clone(),
                )
                .await
                {
                    Ok(runtime) => Arc::new(runtime),
                    Err(error) => {
                        report.push((plugin.id.clone(), Err(error.to_string())));
                        continue;
                    }
                };
                for tool in &manifest.tools {
                    registry.register(Arc::new(PluginToolAdapter::new(
                        runtime.clone(),
                        &plugin.id,
                        tool,
                    )));
                }
            }
            RuntimeLevel::T2 => {
                let Some(script) = manifest.entrypoint.first() else {
                    report.push((plugin.id.clone(), Err("T2 plugin has no script".into())));
                    continue;
                };
                let script = if std::path::Path::new(script).is_absolute() {
                    std::path::PathBuf::from(script)
                } else {
                    workspace.join(script)
                };
                let runtime = Arc::new(QuickJsPluginRuntime::start(script));
                for tool in &manifest.tools {
                    registry.register(Arc::new(QuickJsToolAdapter::new(
                        runtime.clone(),
                        &plugin.id,
                        tool,
                    )));
                }
            }
            RuntimeLevel::T1 => {
                let runtime = match WasmPluginRuntime::start(&manifest, workspace) {
                    Ok(runtime) => Arc::new(runtime),
                    Err(error) => {
                        report.push((plugin.id.clone(), Err(error.to_string())));
                        continue;
                    }
                };
                for tool in &manifest.tools {
                    registry.register(Arc::new(WasmToolAdapter::new(
                        runtime.clone(),
                        &plugin.id,
                        tool,
                    )));
                }
            }
        }
        report.push((plugin.id.clone(), Ok(count)));
    }
    report
}
