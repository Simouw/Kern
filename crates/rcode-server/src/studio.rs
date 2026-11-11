//! Studio sessions served by the local server.
//!
//! Each studio session owns an isolated copy, a dedicated loopback preview server
//! (with its own token), optional annotations and a confirmation-gated merge.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rcode_schema::Session;
use rcode_studio::{
    create_workspace, detect_preview_root, diff_workspace, merge_workspace, preview_response,
    preview_router, Annotation, FileChange, PreviewState, Selection,
};
use serde::Deserialize;
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

#[derive(Debug, thiserror::Error)]
pub enum StudioError {
    #[error("studio: {0}")]
    Studio(#[from] rcode_studio::StudioError),
    #[error("session is not in studio state")]
    NotFound,
    #[error("invalid dev server configuration: {0}")]
    Invalid(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioInfo {
    pub session_id: String,
    pub source: String,
    pub workspace: String,
    pub preview_url: String,
    pub token: String,
    pub upstream: Option<String>,
    pub annotations: Vec<Annotation>,
    pub selection: Option<Selection>,
    pub time_created: i64,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartStudio {
    #[serde(default)]
    pub upstream: Option<String>,
    /// Explicit user command for a dev server (run with `sh -lc` in the copy).
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
}

struct Entry {
    source: PathBuf,
    workspace: PathBuf,
    token: String,
    preview_url: String,
    upstream: Option<String>,
    annotations: Vec<Annotation>,
    selection: Option<Selection>,
    shutdown: CancellationToken,
    _server: JoinHandle<()>,
    _dev: Option<tokio::process::Child>,
    time_created: i64,
}

pub struct StudioManager {
    workspaces: PathBuf,
    entries: RwLock<HashMap<String, Entry>>,
    http: reqwest::Client,
}

impl StudioManager {
    pub fn new(workspaces: PathBuf) -> Self {
        Self {
            workspaces,
            entries: RwLock::new(HashMap::new()),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("reqwest client"),
        }
    }

    pub async fn start(
        &self,
        session: &Session,
        options: StartStudio,
    ) -> Result<StudioInfo, StudioError> {
        self.stop(&session.id.to_string()).await;
        let suffix = ulid::Ulid::new().to_string();
        let workspace = create_workspace(
            Path::new(&session.directory),
            &self.workspaces,
            &format!("studio-{}", &suffix[suffix.len() - 8..]),
        )?;
        let root = detect_preview_root(&workspace);
        let token = crate::generate_token();

        let mut dev = None;
        let mut upstream = options.upstream;
        if let Some(command) = options.command.as_deref() {
            if command.trim().is_empty() {
                return Err(StudioError::Invalid("empty command".into()));
            }
            let port = options.port.ok_or_else(|| {
                StudioError::Invalid("a port is required with a dev server command".into())
            })?;
            if port < 1024 {
                return Err(StudioError::Invalid("port must be >= 1024".into()));
            }
            let mut process = tokio::process::Command::new("sh");
            process
                .arg("-lc")
                .arg(command)
                .current_dir(&workspace)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true);
            #[cfg(unix)]
            {
                process.process_group(0);
            }
            dev = Some(process.spawn()?);
            upstream = Some(format!("http://127.0.0.1:{port}"));
        }

        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0u16)).await?;
        let port = listener.local_addr()?.port();
        let shutdown = CancellationToken::new();
        let state = PreviewState {
            root: root.clone(),
            token: token.clone(),
            upstream: upstream.clone(),
            http: self.http.clone(),
        };
        let router = preview_router(state);
        let shutdown_for_task = shutdown.clone();
        let server = tokio::spawn(async move {
            let result = axum::serve(listener, router)
                .with_graceful_shutdown(shutdown_for_task.cancelled_owned())
                .await;
            if let Err(error) = result {
                tracing::warn!(%error, "studio preview server stopped");
            }
        });

        let time_created = rcode_schema::now_ms();
        let preview_url = format!("http://127.0.0.1:{port}/?token={token}");
        let info = StudioInfo {
            session_id: session.id.to_string(),
            source: session.directory.clone(),
            workspace: workspace.to_string_lossy().to_string(),
            preview_url: preview_url.clone(),
            token: token.clone(),
            upstream,
            annotations: Vec::new(),
            selection: None,
            time_created,
        };
        self.entries.write().await.insert(
            session.id.to_string(),
            Entry {
                source: PathBuf::from(&session.directory),
                workspace,
                token,
                preview_url,
                upstream: info.upstream.clone(),
                annotations: Vec::new(),
                selection: None,
                shutdown,
                _server: server,
                _dev: dev,
                time_created,
            },
        );
        Ok(info)
    }

    pub async fn info(&self, session_id: &str) -> Result<StudioInfo, StudioError> {
        let entries = self.entries.read().await;
        let entry = entries.get(session_id).ok_or(StudioError::NotFound)?;
        Ok(info_for(session_id, entry))
    }

    pub async fn stop(&self, session_id: &str) {
        if let Some(entry) = self.entries.write().await.remove(session_id) {
            entry.shutdown.cancel();
            let mut dev = entry._dev;
            if let Some(child) = dev.as_mut() {
                let _ = child.kill().await;
            }
        }
    }

    pub async fn set_selection(
        &self,
        session_id: &str,
        mut selection: Selection,
    ) -> Result<Selection, StudioError> {
        if selection.time == 0 {
            selection.time = rcode_schema::now_ms();
        }
        if selection.summary.is_empty() {
            selection.summary = summarize_selection(&selection);
        }
        let mut entries = self.entries.write().await;
        let entry = entries.get_mut(session_id).ok_or(StudioError::NotFound)?;
        entry.selection = Some(selection.clone());
        Ok(selection)
    }

    pub async fn annotate(
        &self,
        session_id: &str,
        note: String,
        priority: Option<String>,
        selection: Option<Selection>,
    ) -> Result<Annotation, StudioError> {
        if note.trim().is_empty() {
            return Err(StudioError::Invalid("annotation note is empty".into()));
        }
        let mut entries = self.entries.write().await;
        let entry = entries.get_mut(session_id).ok_or(StudioError::NotFound)?;
        let annotation = Annotation {
            id: ulid::Ulid::new().to_string(),
            note,
            priority: priority.unwrap_or_else(|| "normal".into()),
            selection: selection.or_else(|| entry.selection.clone()),
            time_created: rcode_schema::now_ms(),
        };
        entry.annotations.push(annotation.clone());
        Ok(annotation)
    }

    pub async fn annotations(&self, session_id: &str) -> Result<Vec<Annotation>, StudioError> {
        let entries = self.entries.read().await;
        Ok(entries
            .get(session_id)
            .ok_or(StudioError::NotFound)?
            .annotations
            .clone())
    }

    pub async fn diff(&self, session_id: &str) -> Result<Vec<FileChange>, StudioError> {
        let (source, workspace) = {
            let entries = self.entries.read().await;
            let entry = entries.get(session_id).ok_or(StudioError::NotFound)?;
            (entry.source.clone(), entry.workspace.clone())
        };
        Ok(diff_workspace(&source, &workspace)?)
    }

    pub async fn merge(
        &self,
        session_id: &str,
        confirm: bool,
    ) -> Result<Vec<FileChange>, StudioError> {
        let (source, workspace) = {
            let entries = self.entries.read().await;
            let entry = entries.get(session_id).ok_or(StudioError::NotFound)?;
            (entry.source.clone(), entry.workspace.clone())
        };
        Ok(merge_workspace(&source, &workspace, confirm)?)
    }

    /// Minimal context for the model: a line, not the DOM, CSS or a screenshot.
    pub async fn model_context(&self, session_id: &str) -> Option<String> {
        let entries = self.entries.read().await;
        let entry = entries.get(session_id)?;
        let mut context = String::from(
            "# Studio mode\n\nYou are editing an isolated copy of the user's web application.\n",
        );
        context.push_str(&format!(
            "- Isolated workspace: {}\n",
            entry.workspace.display()
        ));
        context.push_str(&format!(
            "- Real source (only changed after an explicit merge): {}\n",
            entry.source.display()
        ));
        if let Some(selection) = &entry.selection {
            context.push_str(&format!("- Selected element: {}\n", selection.summary));
            if let Some(element) = selection.element.as_object() {
                if let Some(tag) = element.get("tag").and_then(serde_json::Value::as_str) {
                    context.push_str(&format!("- Tag: {tag}\n"));
                }
                if let Some(text) = element.get("text").and_then(serde_json::Value::as_str) {
                    let text: String = text.chars().take(160).collect();
                    context.push_str(&format!("- Visible text: {text}\n"));
                }
            }
        }
        if !entry.annotations.is_empty() {
            context.push_str("- Annotations:\n");
            for annotation in entry.annotations.iter().rev().take(8).rev() {
                context.push_str(&format!(
                    "  - [{}] {}\n",
                    annotation.priority, annotation.note
                ));
            }
        }
        context.push_str(
            "\nMake changes in the isolated workspace. Never touch the real source. \
             Show the diff and tell the user what would be merged.\n",
        );
        Some(context)
    }

    pub async fn workspace(&self, session_id: &str) -> Option<PathBuf> {
        self.entries
            .read()
            .await
            .get(session_id)
            .map(|entry| entry.workspace.clone())
    }

    /// Debug/preview helper used by tests and the API.
    pub async fn preview(&self, session_id: &str, path: &str) -> Option<axum::response::Response> {
        let (root, token, upstream) = {
            let entries = self.entries.read().await;
            let entry = entries.get(session_id)?;
            (
                detect_preview_root(&entry.workspace),
                entry.token.clone(),
                entry.upstream.clone(),
            )
        };
        Some(
            preview_response(
                &PreviewState {
                    root,
                    token,
                    upstream,
                    http: self.http.clone(),
                },
                path,
            )
            .await,
        )
    }
}

fn info_for(session_id: &str, entry: &Entry) -> StudioInfo {
    StudioInfo {
        session_id: session_id.to_string(),
        source: entry.source.to_string_lossy().to_string(),
        workspace: entry.workspace.to_string_lossy().to_string(),
        preview_url: entry.preview_url.clone(),
        token: entry.token.clone(),
        upstream: entry.upstream.clone(),
        annotations: entry.annotations.clone(),
        selection: entry.selection.clone(),
        time_created: entry.time_created,
    }
}

fn summarize_selection(selection: &Selection) -> String {
    let element = selection.element.as_object();
    let tag = element
        .and_then(|value| value.get("tag"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("element");
    let id = element
        .and_then(|value| value.get("id"))
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .map(|value| format!("#{value}"))
        .unwrap_or_default();
    let text = element
        .and_then(|value| value.get("text"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .chars()
        .take(80)
        .collect::<String>();
    format!("{tag}{id} · {text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn static_preview_serves_and_injects_inspector() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(
            dir.path().join("index.html"),
            "<html><body>hi</body></html>",
        )
        .expect("html");
        let cache = tempfile::tempdir().expect("cache");
        let manager = StudioManager::new(cache.path().to_path_buf());
        let project = rcode_schema::ProjectId::new();
        let session = Session::new(project, dir.path().to_string_lossy().to_string());
        let info = manager
            .start(&session, StartStudio::default())
            .await
            .expect("start");
        let response = manager
            .preview(&session.id.to_string(), "")
            .await
            .expect("preview");
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        manager.stop(&session.id.to_string()).await;
        assert!(info.preview_url.contains("token="));
    }
}
