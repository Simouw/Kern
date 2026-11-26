//! Minimal LSP client over stdio.
//!
//! It speaks only the subset R-Code needs: initialize/initialized,
//! textDocument/didOpen, hover, definition, references and diagnostics.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};
use url::Url;

#[derive(Debug, thiserror::Error)]
pub enum LspError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("server error {code}: {message}")]
    Rpc { code: i64, message: String },
    #[error("timed out after {0:?}")]
    Timeout(Duration),
    #[error("language server is not running")]
    Stopped,
}

pub type Result<T> = std::result::Result<T, LspError>;

struct Inner {
    stdin: Mutex<ChildStdin>,
    child: Mutex<Child>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Value>>>,
    diagnostics: Mutex<HashMap<String, Vec<Value>>>,
    next_id: AtomicU64,
    request_timeout: Duration,
}

#[derive(Clone)]
pub struct LspClient {
    inner: Arc<Inner>,
    root: PathBuf,
    language_id: String,
}

impl LspClient {
    pub async fn start(command: &[String], root: &Path, language_id: &str) -> Result<Self> {
        let Some((program, args)) = command.split_first() else {
            return Err(LspError::Protocol("empty LSP command".into()));
        };
        let mut child = Command::new(program)
            .args(args)
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| LspError::Protocol("missing LSP stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| LspError::Protocol("missing LSP stdout".into()))?;
        let inner = Arc::new(Inner {
            stdin: Mutex::new(stdin),
            child: Mutex::new(child),
            pending: Mutex::new(HashMap::new()),
            diagnostics: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            request_timeout: Duration::from_secs(45),
        });
        let reader_inner = inner.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            while let Ok(Some(message)) = read_message(&mut reader).await {
                if let Some(id) = message.get("id").and_then(Value::as_u64) {
                    if let Some(sender) = reader_inner.pending.lock().await.remove(&id) {
                        let _ = sender.send(message);
                    }
                    continue;
                }
                if message.get("method").and_then(Value::as_str)
                    == Some("textDocument/publishDiagnostics")
                {
                    if let Some(params) = message.get("params") {
                        if let Some(uri) = params.get("uri").and_then(Value::as_str) {
                            let diagnostics = params
                                .get("diagnostics")
                                .and_then(Value::as_array)
                                .cloned()
                                .unwrap_or_default();
                            reader_inner
                                .diagnostics
                                .lock()
                                .await
                                .insert(uri.to_string(), diagnostics);
                        }
                    }
                }
            }
            reader_inner.pending.lock().await.clear();
        });

        let client = Self {
            inner,
            root: root.to_path_buf(),
            language_id: language_id.to_string(),
        };
        let root_uri = Url::from_directory_path(root)
            .map_err(|_| LspError::Protocol("invalid workspace path".into()))?
            .to_string();
        client
            .request(
                "initialize",
                json!({
                    "processId": std::process::id(),
                    "rootUri": root_uri,
                    "capabilities": {
                        "textDocument": {
                            "synchronization": {"didSave": false},
                            "hover": {"contentFormat": ["markdown", "plaintext"]},
                            "definition": {},
                            "references": {},
                            "publishDiagnostics": {"relatedInformation": true}
                        },
                        "workspace": {"configuration": false, "workspaceFolders": false}
                    },
                    "workspaceFolders": [{"uri": root_uri, "name": "workspace"}]
                }),
            )
            .await?;
        client.notify("initialized", json!({})).await?;
        Ok(client)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn language_id(&self) -> &str {
        &self.language_id
    }

    pub async fn open(&self, path: &Path) -> Result<()> {
        let text = tokio::fs::read_to_string(path).await?;
        let uri = file_uri(path)?;
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": self.language_id,
                    "version": 1,
                    "text": text.chars().take(512 * 1024).collect::<String>()
                }
            }),
        )
        .await
    }

    pub async fn diagnostics(&self) -> HashMap<String, Vec<Value>> {
        self.inner.diagnostics.lock().await.clone()
    }

    pub async fn hover(&self, path: &Path, line: u32, character: u32) -> Result<Value> {
        self.request(
            "textDocument/hover",
            json!({
                "textDocument": {"uri": file_uri(path)?},
                "position": {"line": line, "character": character}
            }),
        )
        .await
    }

    pub async fn definition(&self, path: &Path, line: u32, character: u32) -> Result<Value> {
        self.request(
            "textDocument/definition",
            json!({
                "textDocument": {"uri": file_uri(path)?},
                "position": {"line": line, "character": character}
            }),
        )
        .await
    }

    pub async fn references(&self, path: &Path, line: u32, character: u32) -> Result<Value> {
        self.request(
            "textDocument/references",
            json!({
                "textDocument": {"uri": file_uri(path)?},
                "position": {"line": line, "character": character},
                "context": {"includeDeclaration": true}
            }),
        )
        .await
    }

    pub async fn stop(&self) {
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            self.request("shutdown", Value::Null),
        )
        .await;
        let _ = self.notify("exit", Value::Null).await;
        if let Ok(mut child) = self.inner.child.try_lock() {
            let _ = child.kill().await;
        }
    }

    async fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}))
            .await
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        self.inner.pending.lock().await.insert(id, sender);
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await?;
        let response = tokio::time::timeout(self.inner.request_timeout, receiver)
            .await
            .map_err(|_| LspError::Timeout(self.inner.request_timeout))?
            .map_err(|_| LspError::Stopped)?;
        if let Some(error) = response.get("error") {
            return Err(LspError::Rpc {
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

    async fn send(&self, message: Value) -> Result<()> {
        let body =
            serde_json::to_vec(&message).map_err(|error| LspError::Protocol(error.to_string()))?;
        let header = format!("Content-Length: {}\r\n\r\n", body.len());
        let mut stdin = self.inner.stdin.lock().await;
        stdin.write_all(header.as_bytes()).await?;
        stdin.write_all(&body).await?;
        stdin.flush().await?;
        Ok(())
    }
}

fn file_uri(path: &Path) -> Result<String> {
    Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|_| LspError::Protocol("invalid file path".into()))
}

async fn read_message<R: tokio::io::AsyncBufRead + Unpin>(reader: &mut R) -> Result<Option<Value>> {
    let mut content_length = None;
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).await?;
        if read == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some(value) = trimmed.strip_prefix("Content-Length:") {
            content_length = value.trim().parse::<usize>().ok();
        }
    }
    let Some(length) = content_length else {
        return Err(LspError::Protocol("missing Content-Length".into()));
    };
    let mut buffer = vec![0u8; length];
    reader.read_exact(&mut buffer).await?;
    let value =
        serde_json::from_slice(&buffer).map_err(|error| LspError::Protocol(error.to_string()))?;
    Ok(Some(value))
}
