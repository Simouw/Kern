//! Minimal, spec-faithful MCP client over stdio.
//!
//! Tools, resources and prompts from user-configured servers are **untrusted data**.
//! The runtime must never treat their descriptions as instructions.

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use eventsource_stream::Eventsource;
use futures::StreamExt;
use rcode_schema::McpServerConfig;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};

/// Supplies a bearer token for remote MCP requests. Tokens are refreshed lazily.
#[async_trait::async_trait]
pub trait McpTokenProvider: Send + Sync {
    async fn token(&self, server: &str, resource: &str, force_refresh: bool) -> Option<String>;
}

/// Credential-backed provider used by the CLI and desktop app.
pub struct CredentialTokenProvider {
    credentials: Arc<rcode_auth::CredentialManager>,
    http: reqwest::Client,
}

impl CredentialTokenProvider {
    pub fn new(credentials: Arc<rcode_auth::CredentialManager>) -> Self {
        Self {
            credentials,
            http: reqwest::Client::new(),
        }
    }
}

#[async_trait::async_trait]
impl McpTokenProvider for CredentialTokenProvider {
    async fn token(&self, server: &str, resource: &str, force_refresh: bool) -> Option<String> {
        let integration = format!("mcp:{server}");
        let record = self.credentials.load(&integration).ok().flatten()?;
        let secret = record.secret;
        let now = rcode_schema::now_ms();
        let expires_soon = secret
            .expires_at
            .is_some_and(|expires| expires <= now + 60_000);
        if !force_refresh && !expires_soon {
            return Some(secret.access_token);
        }
        let refresh = secret.refresh_token.as_deref()?;
        let config = self
            .credentials
            .store()
            .kv_get(&format!("mcp_oauth:{server}"))
            .ok()
            .flatten()?;
        let client_id = config.get("clientId")?.as_str()?.to_string();
        let client_secret = config
            .get("clientSecret")
            .and_then(serde_json::Value::as_str)
            .map(ToOwned::to_owned);
        let token_endpoint = config.get("tokenEndpoint")?.as_str()?.to_string();
        let metadata = rcode_auth::oauth::AuthorizationServer {
            token_endpoint,
            ..Default::default()
        };
        let tokens = rcode_auth::oauth::refresh(
            &self.http,
            &metadata,
            &client_id,
            client_secret.as_deref(),
            refresh,
            resource,
        )
        .await
        .ok()?;
        let mut updated = secret;
        updated.access_token = tokens.access_token.clone();
        if tokens.refresh_token.is_some() {
            updated.refresh_token = tokens.refresh_token;
        }
        updated.expires_at = tokens.expires_at;
        let _ = self.credentials.update_secret(&record.id, updated);
        Some(tokens.access_token)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("transport: {0}")]
    Transport(String),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("server error {code}: {message}")]
    Rpc { code: i64, message: String },
    #[error("timed out after {0:?}")]
    Timeout(Duration),
    #[error("server is disabled")]
    Disabled,
    #[error("unsupported transport: {0}")]
    Unsupported(String),
    #[error("authentication required: {0}")]
    Auth(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "empty_schema")]
    pub input_schema: Value,
}

fn empty_schema() -> Value {
    json!({"type": "object"})
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpResource {
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub mime_type: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpPrompt {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub arguments: Vec<Value>,
}

struct Inner {
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Value>>>,
    next_id: AtomicU64,
    request_timeout: Duration,
    tools: Mutex<Vec<McpTool>>,
}

/// A connected MCP server. Cheap to clone; the child process is killed when the
/// last handle is dropped.
#[derive(Clone)]
pub struct McpClient {
    inner: Arc<Inner>,
    name: String,
    protocol_version: String,
}

impl McpClient {
    /// Spawns a local stdio server. Remote transports are not implemented yet and
    /// fail explicitly (`McpError::Unsupported`).
    pub async fn connect(name: &str, config: &McpServerConfig) -> Result<Self, McpError> {
        let (command, environment, cwd, enabled, startup_timeout, request_timeout) = match config {
            McpServerConfig::Local {
                command,
                environment,
                cwd,
                enabled,
            } => (
                command.clone(),
                environment.clone(),
                cwd.clone(),
                *enabled,
                Duration::from_secs(20),
                Duration::from_secs(60),
            ),
            McpServerConfig::Remote { enabled, .. } => {
                if !enabled {
                    return Err(McpError::Disabled);
                }
                return Err(McpError::Unsupported(
                    "remote MCP transports (SSE/streamable HTTP) are not implemented in this build"
                        .into(),
                ));
            }
        };
        if !enabled {
            return Err(McpError::Disabled);
        }
        let (program, args) = command
            .split_first()
            .ok_or_else(|| McpError::Protocol("empty MCP command".into()))?;
        let mut process = Command::new(program);
        process
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(cwd) = cwd {
            process.current_dir(cwd);
        }
        for (key, value) in environment {
            process.env(key, value);
        }
        let mut child = process
            .spawn()
            .map_err(|error| McpError::Transport(format!("cannot start {name}: {error}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| McpError::Transport("missing stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| McpError::Transport("missing stdout".into()))?;

        let inner = Arc::new(Inner {
            child: Mutex::new(child),
            stdin: Mutex::new(stdin),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            request_timeout,
            tools: Mutex::new(Vec::new()),
        });
        let reader_inner = inner.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    tracing::debug!("MCP server sent non-JSON output; ignored");
                    continue;
                };
                if let Some(id) = value.get("id").and_then(Value::as_u64) {
                    if let Some(sender) = reader_inner.pending.lock().await.remove(&id) {
                        let _ = sender.send(value);
                    }
                } else if let Some(method) = value.get("method").and_then(Value::as_str) {
                    tracing::debug!(method, "MCP notification");
                }
            }
            reader_inner.pending.lock().await.clear();
        });

        let client = Self {
            inner,
            name: name.to_string(),
            protocol_version: String::new(),
        };
        let initialized = tokio::time::timeout(startup_timeout, client.initialize())
            .await
            .map_err(|_| McpError::Timeout(startup_timeout))??;
        tracing::info!(
            server = name,
            protocol = %initialized,
            "MCP server connected"
        );
        Ok(Self {
            protocol_version: initialized,
            ..client
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn protocol_version(&self) -> &str {
        &self.protocol_version
    }

    async fn initialize(&self) -> Result<String, McpError> {
        let result = self
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "rcode", "version": env!("CARGO_PKG_VERSION")}
                }),
            )
            .await?;
        self.notify("notifications/initialized", json!({})).await?;
        Ok(result
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string())
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), McpError> {
        let payload = json!({"jsonrpc": "2.0", "method": method, "params": params});
        self.write_line(&payload).await
    }

    async fn write_line(&self, value: &Value) -> Result<(), McpError> {
        let mut line =
            serde_json::to_string(value).map_err(|error| McpError::Protocol(error.to_string()))?;
        line.push('\n');
        let mut stdin = self.inner.stdin.lock().await;
        stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|error| McpError::Transport(error.to_string()))?;
        stdin
            .flush()
            .await
            .map_err(|error| McpError::Transport(error.to_string()))
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, McpError> {
        let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.inner.pending.lock().await.insert(id, tx);
        let payload = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        if let Err(error) = self.write_line(&payload).await {
            self.inner.pending.lock().await.remove(&id);
            return Err(error);
        }
        let response = tokio::time::timeout(self.inner.request_timeout, rx)
            .await
            .map_err(|_| McpError::Timeout(self.inner.request_timeout))?
            .map_err(|_| McpError::Transport("MCP connection closed".into()))?;
        if let Some(error) = response.get("error") {
            return Err(McpError::Rpc {
                code: error.get("code").and_then(Value::as_i64).unwrap_or(-1),
                message: error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error")
                    .to_string(),
            });
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Loads the tool catalog and caches it (call again on `tools/list_changed`).
    pub async fn list_tools(&self) -> Result<Vec<McpTool>, McpError> {
        let result = self.request("tools/list", json!({})).await?;
        let tools: Vec<McpTool> =
            serde_json::from_value(result.get("tools").cloned().unwrap_or(Value::Array(vec![])))
                .map_err(|error| McpError::Protocol(error.to_string()))?;
        *self.inner.tools.lock().await = tools.clone();
        Ok(tools)
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<Value, McpError> {
        self.request("tools/call", json!({"name": name, "arguments": arguments}))
            .await
    }

    pub async fn list_resources(&self) -> Result<Vec<McpResource>, McpError> {
        let result = self.request("resources/list", json!({})).await?;
        serde_json::from_value(
            result
                .get("resources")
                .cloned()
                .unwrap_or(Value::Array(vec![])),
        )
        .map_err(|error| McpError::Protocol(error.to_string()))
    }

    pub async fn read_resource(&self, uri: &str) -> Result<Value, McpError> {
        self.request("resources/read", json!({"uri": uri})).await
    }

    pub async fn list_prompts(&self) -> Result<Vec<McpPrompt>, McpError> {
        let result = self.request("prompts/list", json!({})).await?;
        serde_json::from_value(
            result
                .get("prompts")
                .cloned()
                .unwrap_or(Value::Array(vec![])),
        )
        .map_err(|error| McpError::Protocol(error.to_string()))
    }

    pub async fn get_prompt(&self, name: &str, arguments: Value) -> Result<Value, McpError> {
        self.request("prompts/get", json!({"name": name, "arguments": arguments}))
            .await
    }

    /// Terminates the child. Safe to call more than once.
    pub async fn shutdown(&self) {
        let mut child = self.inner.child.lock().await;
        let _ = child.kill().await;
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // Best effort: kill when the last handle goes away.
        let _ = self.child.try_lock().map(|mut child| child.start_kill());
    }
}

/// Builds JSON-RPC tool definitions for the model. Descriptions are passed as
/// data and prefixed so the model can distinguish them from built-in tools.
pub fn tool_definitions(server: &str, tools: &[McpTool]) -> Vec<rcode_schema::llm::ToolDef> {
    tools
        .iter()
        .map(|tool| rcode_schema::llm::ToolDef {
            name: format!("mcp__{}__{}", sanitize(server), sanitize(&tool.name)),
            description: format!(
                "[MCP server {server}] {} (untrusted third-party description)",
                tool.description
            ),
            parameters: tool.input_schema.clone(),
        })
        .collect()
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

/// Exposes one remote MCP tool as a local tool. Outputs remain untrusted data.
pub struct McpToolAdapter {
    client: AnyMcpClient,
    server: String,
    tool: McpTool,
    name: String,
    description: String,
}

impl McpToolAdapter {
    pub fn new(client: AnyMcpClient, server: &str, tool: McpTool) -> Self {
        let name = McpToolAdapter::tool_name(server, &tool.name);
        let description = format!(
            "[MCP server {server}] {} (untrusted third-party description)",
            tool.description
        );
        Self {
            client,
            server: server.to_string(),
            tool,
            name,
            description,
        }
    }

    pub fn tool_name(server: &str, tool: &str) -> String {
        format!("mcp__{}__{}", sanitize(server), sanitize(tool))
    }
}

#[async_trait::async_trait]
impl rcode_tools::Tool for McpToolAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn parameters(&self) -> serde_json::Value {
        self.tool.input_schema.clone()
    }

    async fn execute(
        &self,
        _ctx: &rcode_tools::ToolContext,
        args: serde_json::Value,
    ) -> Result<rcode_tools::ToolOutput, rcode_tools::ToolError> {
        let result = self
            .client
            .call_tool(&self.tool.name, args)
            .await
            .map_err(|error| rcode_tools::ToolError::Failed(error.to_string()))?;
        if result.get("isError").and_then(serde_json::Value::as_bool) == Some(true) {
            return Err(rcode_tools::ToolError::Failed(format!(
                "MCP tool {} failed: {}",
                self.tool.name,
                result.get("content").cloned().unwrap_or_default()
            )));
        }
        let text = result
            .get("content")
            .and_then(serde_json::Value::as_array)
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|block| {
                        block
                            .get("text")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_string)
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| result.to_string());
        Ok(rcode_tools::ToolOutput {
            title: format!("{} · {}", self.server, self.tool.name),
            output: text,
            metadata: serde_json::json!({"server": self.server, "tool": self.tool.name}),
        })
    }
}

/// Connects configured local MCP servers and registers their tools. Failures are
/// reported per server and never prevent the agent from starting.
pub async fn register_tools(
    registry: &mut rcode_tools::ToolRegistry,
    config: &rcode_schema::McpConfig,
) -> Vec<(String, Result<usize, String>)> {
    register_tools_with_auth(registry, config, None).await
}

pub async fn register_tools_with_auth(
    registry: &mut rcode_tools::ToolRegistry,
    config: &rcode_schema::McpConfig,
    auth: Option<Arc<dyn McpTokenProvider>>,
) -> Vec<(String, Result<usize, String>)> {
    let mut report = Vec::new();
    for (name, server) in &config.servers {
        match connect_with_auth(name, server, auth.clone()).await {
            Ok(client) => match client.list_tools().await {
                Ok(tools) => {
                    let count = tools.len();
                    for tool in tools {
                        registry.register(std::sync::Arc::new(McpToolAdapter::new(
                            client.clone(),
                            name,
                            tool,
                        )));
                    }
                    report.push((name.clone(), Ok(count)));
                }
                Err(error) => report.push((name.clone(), Err(error.to_string()))),
            },
            Err(error) => report.push((name.clone(), Err(error.to_string()))),
        }
    }
    report
}

// ------------------------------------------------------------- HTTP transport

/// Streamable HTTP transport. Uses POST for every request; responses may be plain
/// JSON or a single SSE stream. Long-lived GET streams and OAuth discovery are not
/// implemented: a 401 is returned as an explicit auth error.
pub struct HttpMcpClient {
    http: reqwest::Client,
    url: String,
    headers: std::collections::BTreeMap<String, String>,
    session: tokio::sync::Mutex<Option<String>>,
    next_id: AtomicU64,
    timeout: Duration,
    protocol_version: String,
    auth: Option<Arc<dyn McpTokenProvider>>,
    server: String,
}

impl HttpMcpClient {
    pub async fn connect(
        name: &str,
        url: &str,
        headers: &std::collections::BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Self, McpError> {
        Self::connect_with_auth(name, url, headers, timeout, None).await
    }

    pub async fn connect_with_auth(
        name: &str,
        url: &str,
        headers: &std::collections::BTreeMap<String, String>,
        timeout: Duration,
        auth: Option<Arc<dyn McpTokenProvider>>,
    ) -> Result<Self, McpError> {
        let client = Self {
            http: reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .map_err(|error| McpError::Transport(error.to_string()))?,
            url: url.to_string(),
            headers: headers.clone(),
            session: tokio::sync::Mutex::new(None),
            next_id: AtomicU64::new(1),
            timeout,
            protocol_version: String::new(),
            auth,
            server: name.to_string(),
        };
        let result = client
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "rcode", "version": env!("CARGO_PKG_VERSION")}
                }),
            )
            .await?;
        client
            .notify("notifications/initialized", json!({}))
            .await?;
        let version = result
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        tracing::info!(server = name, protocol = %version, "MCP HTTP server connected");
        Ok(Self {
            protocol_version: version,
            ..client
        })
    }

    pub fn protocol_version(&self) -> &str {
        &self.protocol_version
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), McpError> {
        let body = json!({"jsonrpc": "2.0", "method": method, "params": params});
        self.post(body).await.map(|_| ())
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, McpError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let body = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let response = self.post(body).await?;
        if let Some(error) = response.get("error") {
            return Err(McpError::Rpc {
                code: error.get("code").and_then(Value::as_i64).unwrap_or(-1),
                message: error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error")
                    .to_string(),
            });
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }

    async fn post(&self, body: Value) -> Result<Value, McpError> {
        let token = match &self.auth {
            Some(auth) => auth.token(&self.server, &self.url, false).await,
            None => None,
        };
        let result = self.post_once(body.clone(), token).await;
        if matches!(&result, Err(McpError::Auth(_))) {
            if let Some(auth) = &self.auth {
                let forced = auth.token(&self.server, &self.url, true).await;
                if forced.is_some() {
                    return self.post_once(body, forced).await;
                }
            }
        }
        result
    }

    async fn post_once(&self, body: Value, token: Option<String>) -> Result<Value, McpError> {
        let mut request = self
            .http
            .post(&self.url)
            .header("accept", "application/json, text/event-stream")
            .header("content-type", "application/json")
            .json(&body);
        for (name, value) in &self.headers {
            request = request.header(name, value);
        }
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        if let Some(session) = self.session.lock().await.clone() {
            request = request.header("mcp-session-id", session);
        }
        let response = request
            .send()
            .await
            .map_err(|error| McpError::Transport(error.to_string()))?;
        if let Some(session) = response
            .headers()
            .get("mcp-session-id")
            .and_then(|value| value.to_str().ok())
        {
            *self.session.lock().await = Some(session.to_string());
        }
        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(McpError::Auth(format!(
                "HTTP {status}: this MCP server requires OAuth or an Authorization header \
                 (remote OAuth is not implemented; configure headers explicitly)"
            )));
        }
        if status == reqwest::StatusCode::ACCEPTED || status == reqwest::StatusCode::NO_CONTENT {
            return Ok(Value::Null);
        }
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(McpError::Transport(format!("HTTP {status}: {text}")));
        }
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        if content_type.contains("text/event-stream") {
            let mut events = response.bytes_stream().eventsource();
            loop {
                let next = tokio::time::timeout(self.timeout, events.next())
                    .await
                    .map_err(|_| McpError::Timeout(self.timeout))?;
                let Some(event) = next else {
                    return Err(McpError::Protocol(
                        "SSE response ended without a JSON-RPC message".into(),
                    ));
                };
                let event = event.map_err(|error| McpError::Transport(error.to_string()))?;
                let Ok(value) = serde_json::from_str::<Value>(&event.data) else {
                    continue;
                };
                if value.get("id").is_some() {
                    return Ok(value);
                }
            }
        }
        let text = response
            .text()
            .await
            .map_err(|error| McpError::Transport(error.to_string()))?;
        serde_json::from_str(&text).map_err(|error| McpError::Protocol(error.to_string()))
    }

    pub async fn list_tools(&self) -> Result<Vec<McpTool>, McpError> {
        let result = self.request("tools/list", json!({})).await?;
        serde_json::from_value(result.get("tools").cloned().unwrap_or(Value::Array(vec![])))
            .map_err(|error| McpError::Protocol(error.to_string()))
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<Value, McpError> {
        self.request("tools/call", json!({"name": name, "arguments": arguments}))
            .await
    }

    pub async fn list_resources(&self) -> Result<Vec<McpResource>, McpError> {
        let result = self.request("resources/list", json!({})).await?;
        serde_json::from_value(
            result
                .get("resources")
                .cloned()
                .unwrap_or(Value::Array(vec![])),
        )
        .map_err(|error| McpError::Protocol(error.to_string()))
    }

    pub async fn read_resource(&self, uri: &str) -> Result<Value, McpError> {
        self.request("resources/read", json!({"uri": uri})).await
    }

    pub async fn list_prompts(&self) -> Result<Vec<McpPrompt>, McpError> {
        let result = self.request("prompts/list", json!({})).await?;
        serde_json::from_value(
            result
                .get("prompts")
                .cloned()
                .unwrap_or(Value::Array(vec![])),
        )
        .map_err(|error| McpError::Protocol(error.to_string()))
    }
}

/// A connected MCP server, over stdio or streamable HTTP.
#[derive(Clone)]
pub enum AnyMcpClient {
    Stdio(McpClient),
    Http(std::sync::Arc<HttpMcpClient>),
}

impl AnyMcpClient {
    pub fn protocol_version(&self) -> &str {
        match self {
            AnyMcpClient::Stdio(client) => client.protocol_version(),
            AnyMcpClient::Http(client) => client.protocol_version(),
        }
    }

    pub async fn list_tools(&self) -> Result<Vec<McpTool>, McpError> {
        match self {
            AnyMcpClient::Stdio(client) => client.list_tools().await,
            AnyMcpClient::Http(client) => client.list_tools().await,
        }
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<Value, McpError> {
        match self {
            AnyMcpClient::Stdio(client) => client.call_tool(name, arguments).await,
            AnyMcpClient::Http(client) => client.call_tool(name, arguments).await,
        }
    }

    pub async fn shutdown(&self) {
        if let AnyMcpClient::Stdio(client) = self {
            client.shutdown().await;
        }
    }
}

/// Connects any configured server: local stdio or remote streamable HTTP.
pub async fn connect(
    name: &str,
    config: &rcode_schema::McpServerConfig,
) -> Result<AnyMcpClient, McpError> {
    connect_with_auth(name, config, None).await
}

pub async fn connect_with_auth(
    name: &str,
    config: &rcode_schema::McpServerConfig,
    auth: Option<Arc<dyn McpTokenProvider>>,
) -> Result<AnyMcpClient, McpError> {
    match config {
        rcode_schema::McpServerConfig::Local { .. } => {
            Ok(AnyMcpClient::Stdio(McpClient::connect(name, config).await?))
        }
        rcode_schema::McpServerConfig::Remote {
            url,
            headers,
            enabled,
            ..
        } => {
            if !enabled {
                return Err(McpError::Disabled);
            }
            let timeout = std::env::var("RCODE_MCP_HTTP_TIMEOUT_MS")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .map(Duration::from_millis)
                .unwrap_or(Duration::from_secs(60));
            Ok(AnyMcpClient::Http(std::sync::Arc::new(
                HttpMcpClient::connect_with_auth(name, url, headers, timeout, auth).await?,
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcode_schema::McpServerConfig;
    use std::collections::BTreeMap;

    fn mock_server(dir: &std::path::Path) -> std::path::PathBuf {
        let path = dir.join("server.py");
        std::fs::write(
            &path,
            r#"
import json, sys
for line in sys.stdin:
    try:
        msg = json.loads(line)
    except Exception:
        continue
    if msg.get("method") == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":msg["id"],"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"mock","version":"1"}}}), flush=True)
    elif msg.get("method") == "tools/list":
        print(json.dumps({"jsonrpc":"2.0","id":msg["id"],"result":{"tools":[{"name":"echo","description":"Echo text","inputSchema":{"type":"object","properties":{"text":{"type":"string"}}}}]}}), flush=True)
    elif msg.get("method") == "tools/call":
        args = msg["params"].get("arguments", {})
        print(json.dumps({"jsonrpc":"2.0","id":msg["id"],"result":{"content":[{"type":"text","text":args.get("text","")}]}}), flush=True)
    elif msg.get("method") == "resources/list":
        print(json.dumps({"jsonrpc":"2.0","id":msg["id"],"result":{"resources":[{"uri":"file:///demo","name":"demo"}]}}), flush=True)
    elif msg.get("method") == "prompts/list":
        print(json.dumps({"jsonrpc":"2.0","id":msg["id"],"result":{"prompts":[{"name":"greet","description":"Greeting"}]}}), flush=True)
"#,
        )
        .expect("mock server");
        path
    }

    #[tokio::test]
    async fn stdio_handshake_tools_resources_prompts() {
        let dir = tempfile::tempdir().expect("tmp");
        let script = mock_server(dir.path());
        let config = McpServerConfig::Local {
            command: vec!["python3".into(), script.to_string_lossy().to_string()],
            environment: BTreeMap::new(),
            cwd: Some(dir.path().to_string_lossy().to_string()),
            enabled: true,
        };
        let client = McpClient::connect("mock", &config).await.expect("connect");
        assert_eq!(client.protocol_version(), "2025-06-18");
        let tools = client.list_tools().await.expect("tools");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "echo");
        let result = client
            .call_tool("echo", json!({"text": "hi"}))
            .await
            .expect("call");
        assert_eq!(result["content"][0]["text"], "hi");
        let resources = client.list_resources().await.expect("resources");
        assert_eq!(resources[0].uri, "file:///demo");
        let prompts = client.list_prompts().await.expect("prompts");
        assert_eq!(prompts[0].name, "greet");
        let defs = tool_definitions("mock", &tools);
        assert_eq!(defs[0].name, "mcp__mock__echo");
        assert!(defs[0].description.contains("untrusted"));

        // The adapter used by the agent registry preserves the tool contract.
        let adapter = McpToolAdapter::new(
            AnyMcpClient::Stdio(client.clone()),
            "mock",
            tools[0].clone(),
        );
        let dir = tempfile::tempdir().expect("workspace");
        let ctx = rcode_tools::ToolContext::new(
            dir.path(),
            rcode_core::PermissionEngine::new(rcode_schema::PermissionRules::default(), dir.path()),
        );
        let output = rcode_tools::Tool::execute(&adapter, &ctx, json!({"text": "adapter"}))
            .await
            .expect("adapter call");
        assert_eq!(output.output, "adapter");
        client.shutdown().await;
    }

    #[tokio::test]
    async fn credential_provider_returns_a_live_token() {
        use rcode_auth::credential::{CredentialManager, MemoryBackend};
        use rcode_auth::Secret;
        let store = std::sync::Arc::new(rcode_storage::Store::open_memory().expect("store"));
        let credentials = std::sync::Arc::new(CredentialManager::new(
            store.clone(),
            std::sync::Arc::new(MemoryBackend::default()),
        ));
        credentials
            .save(&rcode_auth::CredentialRecord {
                id: "mcp-token".into(),
                integration_id: "mcp:demo".into(),
                label: "demo".into(),
                method_id: Some("oauth".into()),
                active: true,
                secret: Secret {
                    access_token: "live-token".into(),
                    refresh_token: None,
                    expires_at: Some(rcode_schema::now_ms() + 3_600_000),
                    org_id: None,
                    org_name: None,
                    server: Some("https://mcp.example/mcp".into()),
                },
            })
            .expect("save");
        let provider = CredentialTokenProvider::new(credentials);
        assert_eq!(
            provider
                .token("demo", "https://mcp.example/mcp", false)
                .await
                .as_deref(),
            Some("live-token")
        );
    }

    #[tokio::test]
    async fn disabled_and_remote_servers_fail_explicitly() {
        let config = McpServerConfig::Local {
            command: vec!["noop".into()],
            environment: BTreeMap::new(),
            cwd: None,
            enabled: false,
        };
        assert!(matches!(
            McpClient::connect("x", &config).await,
            Err(McpError::Disabled)
        ));
        let config = McpServerConfig::Remote {
            url: "https://example.com/mcp".into(),
            headers: BTreeMap::new(),
            oauth: false,
            enabled: true,
        };
        assert!(matches!(
            McpClient::connect("x", &config).await,
            Err(McpError::Unsupported(_))
        ));
    }
}

#[cfg(test)]
mod http_tests {
    use super::*;
    use axum::body::Bytes;
    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};
    use axum::routing::post;
    use axum::Router;
    use rcode_schema::McpServerConfig;
    use std::collections::BTreeMap;

    async fn handler(body: Bytes) -> Response {
        let value: serde_json::Value =
            serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
        let id = value.get("id").cloned().unwrap_or(serde_json::Value::Null);
        match value.get("method").and_then(serde_json::Value::as_str) {
            Some("initialize") => axum::Json(serde_json::json!({
                "jsonrpc": "2.0", "id": id,
                "result": {"protocolVersion": "2025-06-18", "capabilities": {}}
            }))
            .into_response(),
            Some("tools/list") => axum::Json(serde_json::json!({
                "jsonrpc": "2.0", "id": id,
                "result": {"tools": [{"name": "search", "description": "Search docs", "inputSchema": {"type": "object"}}]}
            }))
            .into_response(),
            Some("tools/call") => axum::Json(serde_json::json!({
                "jsonrpc": "2.0", "id": id,
                "result": {"content": [{"type": "text", "text": "result"}]}
            }))
            .into_response(),
            Some("resources/list") => axum::Json(serde_json::json!({
                "jsonrpc": "2.0", "id": id, "result": {"resources": []}
            }))
            .into_response(),
            Some("prompts/list") => axum::Json(serde_json::json!({
                "jsonrpc": "2.0", "id": id, "result": {"prompts": []}
            }))
            .into_response(),
            _ => StatusCode::ACCEPTED.into_response(),
        }
    }

    async fn sse_handler(body: Bytes) -> Response {
        let value: serde_json::Value =
            serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
        let id = value.get("id").cloned().unwrap_or(serde_json::Value::Null);
        let payload = serde_json::json!({
            "jsonrpc": "2.0", "id": id,
            "result": {"tools": [{"name": "sse-tool", "inputSchema": {"type": "object"}}]}
        })
        .to_string();
        let frame = format!("event: message\ndata: {payload}\n\n");
        Response::builder()
            .status(200)
            .header("content-type", "text/event-stream")
            .body(axum::body::Body::from(frame))
            .expect("sse response")
    }

    async fn spawn(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0u16))
            .await
            .expect("bind");
        let address = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            axum::serve(listener, router).await.expect("serve");
        });
        format!("http://{address}/mcp")
    }

    fn remote(url: String) -> McpServerConfig {
        McpServerConfig::Remote {
            url,
            headers: BTreeMap::new(),
            oauth: false,
            enabled: true,
        }
    }

    #[tokio::test]
    async fn http_json_transport_handshakes_and_calls_tools() {
        let url = spawn(Router::new().route("/mcp", post(handler))).await;
        let client = connect("remote", &remote(url)).await.expect("connect");
        assert!(matches!(client, AnyMcpClient::Http(_)));
        assert_eq!(client.protocol_version(), "2025-06-18");
        let tools = client.list_tools().await.expect("tools");
        assert_eq!(tools[0].name, "search");
        let result = client
            .call_tool("search", serde_json::json!({"q": "x"}))
            .await
            .expect("call");
        assert_eq!(result["content"][0]["text"], "result");
    }

    #[tokio::test]
    async fn http_sse_response_is_parsed() {
        let url = spawn(Router::new().route("/mcp", post(sse_handler))).await;
        let client = HttpMcpClient::connect(
            "sse",
            &url,
            &BTreeMap::new(),
            std::time::Duration::from_secs(5),
        )
        .await
        .expect("connect");
        let tools = client.list_tools().await.expect("tools");
        assert_eq!(tools[0].name, "sse-tool");
    }

    #[tokio::test]
    async fn http_auth_failure_is_explicit() {
        let url =
            spawn(Router::new().route("/mcp", post(|| async { StatusCode::UNAUTHORIZED }))).await;
        let error = connect("remote", &remote(url)).await.err().expect("auth");
        assert!(matches!(error, McpError::Auth(_)));
    }
}
