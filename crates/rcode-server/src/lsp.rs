//! Language-server lifecycle for each session workspace.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use axum::extract::{Path as AxumPath, State};
use axum::Json;
use rcode_lsp::LspClient;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use url::Url;

use crate::api::{ApiError, ApiResult};
use crate::snapshot::excluded;
use crate::AppState;

struct Entry {
    client: LspClient,
    language: String,
}

#[derive(Default)]
pub struct LspManager {
    entries: Mutex<HashMap<String, Entry>>,
}

impl LspManager {
    pub async fn stop_session(&self, id: &str) {
        if let Some(entry) = self.entries.lock().await.remove(id) {
            entry.client.stop().await;
        }
    }
}

#[derive(Clone, Debug)]
struct Language {
    id: String,
    extensions: &'static [&'static str],
    command: Vec<String>,
}

fn language_for(extension: &str) -> Option<Language> {
    let env_command = |key: &str| {
        std::env::var(key)
            .ok()
            .map(|value| {
                value
                    .split_whitespace()
                    .map(ToOwned::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|parts| !parts.is_empty())
    };
    match extension {
        "rs" => Some(Language {
            id: "rust".into(),
            extensions: &["rs"],
            command: env_command("RCODE_LSP_RUST").unwrap_or_else(|| vec!["rust-analyzer".into()]),
        }),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(Language {
            id: "typescript".into(),
            extensions: &["ts", "tsx", "js", "jsx", "mjs", "cjs"],
            command: env_command("RCODE_LSP_TYPESCRIPT")
                .unwrap_or_else(|| vec!["typescript-language-server".into(), "--stdio".into()]),
        }),
        "py" => Some(Language {
            id: "python".into(),
            extensions: &["py"],
            command: env_command("RCODE_LSP_PYTHON")
                .unwrap_or_else(|| vec!["pyright-langserver".into(), "--stdio".into()]),
        }),
        _ => None,
    }
}

fn scan(root: &Path, extensions: &[&str], depth: usize, files: &mut Vec<PathBuf>) {
    if depth > 8 || files.len() >= 200 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if excluded(&name) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() {
            scan(&path, extensions, depth + 1, files);
            continue;
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if extensions.contains(&extension)
            && std::fs::metadata(&path)
                .map(|meta| meta.len() <= 512 * 1024)
                .unwrap_or(false)
        {
            files.push(path);
        }
        if files.len() >= 200 {
            return;
        }
    }
}

fn detect_language(root: &Path) -> Option<Language> {
    let ranked = ["rs", "ts", "tsx", "js", "jsx", "py"];
    for extension in ranked {
        let Some(language) = language_for(extension) else {
            continue;
        };
        let mut files = Vec::new();
        scan(root, language.extensions, 0, &mut files);
        if !files.is_empty() {
            return Some(language);
        }
    }
    None
}

pub async fn start(state: AppState, id: &str, requested: Option<PathBuf>) -> ApiResult<Value> {
    let session_id = rcode_schema::SessionId::parse(id)
        .ok_or_else(|| ApiError::bad_request("invalid session id"))?;
    let session = state
        .store
        .get_session(&session_id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let root = std::path::PathBuf::from(&session.directory)
        .canonicalize()
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let language = requested
        .as_deref()
        .and_then(|path| path.extension())
        .and_then(|ext| ext.to_str())
        .and_then(language_for)
        .or_else(|| detect_language(&root))
        .ok_or_else(|| {
            ApiError::bad_request(
                "no supported language server detected (rust-analyzer, typescript-language-server, pyright-langserver)",
            )
        })?;

    let mut entries = state.lsp.entries.lock().await;
    if let Some(entry) = entries.get(id) {
        if entry.language == language.id {
            return Ok(json!({"language": language.id, "started": false}));
        }
        entry.client.stop().await;
        entries.remove(id);
    }
    let client = LspClient::start(&language.command, &root, &language.id)
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let mut files = Vec::new();
    scan(&root, language.extensions, 0, &mut files);
    for file in &files {
        if let Err(error) = client.open(file).await {
            tracing::warn!(%error, path = %file.display(), "LSP did not open file");
        }
    }
    let count = files.len();
    entries.insert(
        id.to_string(),
        Entry {
            client,
            language: language.id.clone(),
        },
    );
    Ok(json!({"language": language.id, "files": count, "command": language.command}))
}

pub async fn stop(state: AppState, id: &str) -> ApiResult<Value> {
    if let Some(entry) = state.lsp.entries.lock().await.remove(id) {
        entry.client.stop().await;
    }
    Ok(json!({"stopped": true}))
}

pub async fn diagnostics(state: AppState, id: &str) -> ApiResult<Value> {
    let entries = state.lsp.entries.lock().await;
    let Some(entry) = entries.get(id) else {
        return Ok(json!({"running": false, "diagnostics": []}));
    };
    let raw = entry.client.diagnostics().await;
    let mut diagnostics = Vec::new();
    for (uri, items) in raw {
        let path = Url::parse(&uri)
            .ok()
            .and_then(|url| url.to_file_path().ok())
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or(uri);
        for item in items {
            diagnostics.push(json!({
                "path": path,
                "range": item.get("range").cloned().unwrap_or(Value::Null),
                "severity": item.get("severity").cloned().unwrap_or(Value::Null),
                "message": item.get("message").cloned().unwrap_or(Value::Null),
                "source": item.get("source").cloned().unwrap_or(Value::Null),
            }));
        }
    }
    Ok(json!({"running": true, "language": entry.language, "diagnostics": diagnostics}))
}

#[derive(Deserialize)]
pub struct LspQuery {
    pub path: String,
    pub line: u32,
    pub character: u32,
}

pub async fn hover(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(query): Json<LspQuery>,
) -> ApiResult<Json<Value>> {
    query_result(state, id, query, "hover").await
}

pub async fn definition(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(query): Json<LspQuery>,
) -> ApiResult<Json<Value>> {
    query_result(state, id, query, "definition").await
}

pub async fn references(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(query): Json<LspQuery>,
) -> ApiResult<Json<Value>> {
    query_result(state, id, query, "references").await
}

async fn query_result(
    state: AppState,
    id: String,
    query: LspQuery,
    method: &str,
) -> ApiResult<Json<Value>> {
    let entries = state.lsp.entries.lock().await;
    let entry = entries
        .get(&id)
        .ok_or_else(|| ApiError::conflict("language server is not running"))?;
    let path = PathBuf::from(query.path);
    let result = match method {
        "hover" => entry.client.hover(&path, query.line, query.character).await,
        "definition" => {
            entry
                .client
                .definition(&path, query.line, query.character)
                .await
        }
        _ => {
            entry
                .client
                .references(&path, query.line, query.character)
                .await
        }
    }
    .map_err(|error| ApiError::bad_request(error.to_string()))?;
    Ok(Json(result))
}

pub async fn start_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<StartLsp>,
) -> ApiResult<Json<Value>> {
    start(state, &id, body.path.map(PathBuf::from))
        .await
        .map(Json)
}

#[derive(Deserialize)]
pub struct StartLsp {
    #[serde(default)]
    pub path: Option<String>,
}

pub async fn stop_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    stop(state, &id).await.map(Json)
}

pub async fn diagnostics_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    diagnostics(state, &id).await.map(Json)
}
