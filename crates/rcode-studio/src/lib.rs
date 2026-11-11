//! Studio: isolated workspace copies, preview proxy, diffs and confirmed merges.
//!
//! The agent always edits a copy. Nothing is written back to the real project
//! without an explicit confirmation and a local backup.

use std::path::{Component, Path, PathBuf};

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use similar::TextDiff;

#[derive(Debug, thiserror::Error)]
pub enum StudioError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("path escapes the workspace: {0}")]
    Escape(String),
    #[error("merge requires explicit confirmation")]
    ConfirmationRequired,
    #[error("source and copy do not both exist")]
    Missing,
}

pub type Result<T> = std::result::Result<T, StudioError>;

const EXCLUDED: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    ".next",
    ".turbo",
    ".cache",
    ".rcode-workspace",
    ".rcode",
    ".env",
    ".env.local",
    "id_rsa",
    "id_ed25519",
];

fn excluded(path: &Path) -> bool {
    path.components().any(|component| match component {
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            EXCLUDED.contains(&name.as_ref()) || name.ends_with(".pem") || name.ends_with(".key")
        }
        _ => false,
    })
}

/// Creates an isolated copy under `<cache>/<hash-of-source>/<mission>`.
pub fn create_workspace(source: &Path, cache: &Path, mission: &str) -> Result<PathBuf> {
    let source = source.canonicalize().map_err(|_| StudioError::Missing)?;
    let digest = hex::encode(&Sha256::digest(source.to_string_lossy().as_bytes())[..8]);
    let target = cache.join(digest).join(mission);
    if target.exists() {
        std::fs::remove_dir_all(&target)?;
    }
    std::fs::create_dir_all(&target)?;
    copy_tree(&source, &target)?;
    Ok(target)
}

fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        if excluded(&path) {
            continue;
        }
        let file_type = entry.file_type()?;
        // Symlinks are never followed: they are the classic workspace escape.
        if file_type.is_symlink() {
            continue;
        }
        let destination = target.join(entry.file_name());
        if file_type.is_dir() {
            std::fs::create_dir_all(&destination)?;
            copy_tree(&path, &destination)?;
        } else if file_type.is_file() {
            std::fs::copy(&path, &destination)?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    pub kind: String,
    pub diff: String,
    pub binary: bool,
}

/// Compares the isolated copy against its source.
pub fn diff_workspace(source: &Path, workspace: &Path) -> Result<Vec<FileChange>> {
    let mut source_files = Vec::new();
    let mut workspace_files = Vec::new();
    walk_files(source, source, &mut source_files)?;
    walk_files(workspace, workspace, &mut workspace_files)?;
    let mut paths: Vec<String> = source_files
        .iter()
        .chain(workspace_files.iter())
        .cloned()
        .collect();
    paths.sort();
    paths.dedup();
    let mut changes = Vec::new();
    for relative in paths {
        let in_source = source_files.binary_search(&relative).is_ok();
        let in_workspace = workspace_files.binary_search(&relative).is_ok();
        match (in_source, in_workspace) {
            (true, false) => changes.push(FileChange {
                path: relative,
                kind: "deleted".into(),
                diff: String::new(),
                binary: false,
            }),
            (false, true) => changes.push(FileChange {
                path: relative,
                kind: "added".into(),
                diff: String::new(),
                binary: false,
            }),
            (true, true) => {
                let before = std::fs::read(source.join(&relative))?;
                let after = std::fs::read(workspace.join(&relative))?;
                if before == after {
                    continue;
                }
                if before.contains(&0) || after.contains(&0) {
                    changes.push(FileChange {
                        path: relative,
                        kind: "modified".into(),
                        diff: String::new(),
                        binary: true,
                    });
                    continue;
                }
                let before = String::from_utf8_lossy(&before);
                let after = String::from_utf8_lossy(&after);
                let diff = TextDiff::from_lines(before.as_ref(), after.as_ref())
                    .unified_diff()
                    .header("source", "studio")
                    .to_string();
                changes.push(FileChange {
                    path: relative,
                    kind: "modified".into(),
                    diff,
                    binary: false,
                });
            }
            (false, false) => {}
        }
    }
    Ok(changes)
}

fn walk_files(root: &Path, base: &Path, out: &mut Vec<String>) -> Result<()> {
    if !root.exists() {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(root)?.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if excluded(&path) {
            continue;
        }
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            walk_files(&path, base, out)?;
        } else if file_type.is_file() {
            let relative = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            out.push(relative);
        }
    }
    out.sort();
    Ok(())
}

/// Applies the copy back to the source. Requires `confirm = true`; backs up every
/// touched file under `.rcode-backup/<timestamp>/` first. Never automatic.
pub fn merge_workspace(source: &Path, workspace: &Path, confirm: bool) -> Result<Vec<FileChange>> {
    if !confirm {
        return Err(StudioError::ConfirmationRequired);
    }
    let changes = diff_workspace(source, workspace)?;
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%.3f").to_string();
    let backup = source
        .join(".rcode-backup")
        .join(stamp.replace([':', '.'], "-"));
    for change in &changes {
        let relative = Path::new(&change.path);
        if relative
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::RootDir))
        {
            return Err(StudioError::Escape(change.path.clone()));
        }
        let target = source.join(relative);
        if target.exists() {
            std::fs::create_dir_all(&backup)?;
            let backup_target = backup.join(relative);
            if let Some(parent) = backup_target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&target, &backup_target)?;
        }
        match change.kind.as_str() {
            "deleted" => {
                if target.exists() {
                    std::fs::remove_file(&target)?;
                }
            }
            _ => {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(workspace.join(relative), &target)?;
            }
        }
    }
    Ok(changes)
}

// ------------------------------------------------------------------- preview

/// Element selection posted by the preview inspector bridge.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub viewport: serde_json::Value,
    #[serde(default)]
    pub element: serde_json::Value,
    /// Minimal one-line context kept for the model.
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub time: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    pub id: String,
    pub note: String,
    #[serde(default)]
    pub priority: String,
    #[serde(default)]
    pub selection: Option<Selection>,
    pub time_created: i64,
}

#[derive(Clone)]
pub struct PreviewState {
    pub root: PathBuf,
    pub token: String,
    pub upstream: Option<String>,
    pub http: reqwest::Client,
}

#[derive(Deserialize)]
struct PreviewQuery {
    token: Option<String>,
}

/// Loopback-only preview router. Every request requires the per-session token.
/// HTML responses get the inspector bridge injected; the page itself is served
/// in a sandboxed iframe by the shell, never inside the main app document.
pub fn preview_router(state: PreviewState) -> Router {
    Router::new()
        .route("/", get(root_handler))
        .route("/{*path}", get(handler))
        .with_state(state)
}

async fn root_handler(
    State(state): State<PreviewState>,
    Query(query): Query<PreviewQuery>,
) -> Response {
    if query.token.as_deref() != Some(state.token.as_str()) {
        return (StatusCode::UNAUTHORIZED, "missing preview token").into_response();
    }
    preview_response(&state, "").await
}

async fn handler(
    State(state): State<PreviewState>,
    AxumPath(path): AxumPath<String>,
    Query(query): Query<PreviewQuery>,
    _headers: axum::http::HeaderMap,
) -> Response {
    if query.token.as_deref() != Some(state.token.as_str()) {
        return (StatusCode::UNAUTHORIZED, "missing preview token").into_response();
    }
    preview_response(&state, &path).await
}

/// Renders a preview path. The caller is responsible for checking the token.
pub async fn preview_response(state: &PreviewState, raw_path: &str) -> Response {
    let path = raw_path.trim_start_matches('/');
    if path.split('/').any(|part| part == "..") {
        return (StatusCode::BAD_REQUEST, "invalid path").into_response();
    }
    if let Some(upstream) = &state.upstream {
        let url = format!("{}/{}", upstream.trim_end_matches('/'), path);
        match state.http.get(url).send().await {
            Ok(response) => {
                let status = response.status();
                let content_type = response
                    .headers()
                    .get(header::CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("application/octet-stream")
                    .to_string();
                let body = response.bytes().await.unwrap_or_default();
                return render(status, &content_type, body, &state.token);
            }
            Err(error) => {
                return (
                    StatusCode::BAD_GATEWAY,
                    format!("preview upstream: {error}"),
                )
                    .into_response()
            }
        }
    }
    let file = if path.is_empty() || path == "index.html" {
        state.root.join("index.html")
    } else {
        state.root.join(path)
    };
    match tokio::fs::read(&file).await {
        Ok(bytes) => {
            let content_type = content_type(&file);
            render(StatusCode::OK, content_type, bytes.into(), &state.token)
        }
        Err(_) if !path.contains('.') => {
            // SPA fallback.
            match tokio::fs::read(state.root.join("index.html")).await {
                Ok(bytes) => render(
                    StatusCode::OK,
                    "text/html; charset=utf-8",
                    bytes.into(),
                    &state.token,
                ),
                Err(_) => (StatusCode::NOT_FOUND, "preview file not found").into_response(),
            }
        }
        Err(_) => (StatusCode::NOT_FOUND, "preview file not found").into_response(),
    }
}

fn render(status: StatusCode, content_type: &str, body: bytes::Bytes, token: &str) -> Response {
    if content_type.contains("text/html") {
        let html = String::from_utf8_lossy(&body);
        let injected = inject_inspector(&html, token);
        return (
            status,
            [(header::CONTENT_TYPE, content_type.to_string())],
            Html(injected),
        )
            .into_response();
    }
    (
        status,
        [(header::CONTENT_TYPE, content_type.to_string())],
        body,
    )
        .into_response()
}

fn inject_inspector(html: &str, token: &str) -> String {
    let script = format!(
        "<script>window.__RCODE_PREVIEW_TOKEN__={token:?};</script><script>{INSPECTOR_JS}</script>"
    );
    match html.rfind("</body>") {
        Some(index) => format!("{}{}{}", &html[..index], script, &html[index..]),
        None => format!("{html}{script}"),
    }
}

/// Chooses the directory a static preview should serve: `dist/` when a build
/// exists, else the workspace root.
pub fn detect_preview_root(workspace: &Path) -> PathBuf {
    let dist = workspace.join("dist");
    if dist.join("index.html").exists() {
        return dist;
    }
    workspace.to_path_buf()
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// The inspector bridge is data collection only: it can read the preview DOM and
/// post a minimal selection message. It cannot call Tauri or the keyring.
pub const INSPECTOR_JS: &str = r#"(() => {
  const token = window.__RCODE_PREVIEW_TOKEN__ || "";
  let hovered = null;
  const outline = (el) => {
    if (!el) return;
    el.style.outline = "1px solid #4da3ff";
    el.style.outlineOffset = "-1px";
  };
  const clear = (el) => { if (el) { el.style.outline = ""; el.style.outlineOffset = ""; } };
  document.addEventListener("mousemove", (event) => {
    const el = event.target;
    if (!(el instanceof Element) || el === document.documentElement) return;
    if (hovered !== el) { clear(hovered); hovered = el; outline(el); }
  }, { passive: true });
  document.addEventListener("mouseleave", () => { clear(hovered); hovered = null; }, { passive: true });
  document.addEventListener("click", (event) => {
    const el = event.target;
    if (!(el instanceof Element)) return;
    event.preventDefault();
    event.stopPropagation();
    const rect = el.getBoundingClientRect();
    const payload = {
      type: "rcode-selection",
      token,
      url: location.href,
      viewport: { width: innerWidth, height: innerHeight },
      element: {
        tag: el.tagName.toLowerCase(),
        id: el.id || null,
        classes: Array.from(el.classList).slice(0, 12),
        text: (el.textContent || "").trim().slice(0, 200),
        box: { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
      }
    };
    parent.postMessage(payload, "*");
  }, true);
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_copy_excludes_heavy_and_secret_directories() {
        let source = tempfile::tempdir().expect("source");
        std::fs::create_dir_all(source.path().join("src")).expect("src");
        std::fs::write(source.path().join("src/main.rs"), "fn main() {}").expect("file");
        std::fs::create_dir_all(source.path().join("node_modules/pkg")).expect("node");
        std::fs::write(source.path().join("node_modules/pkg/index.js"), "x").expect("node file");
        std::fs::create_dir_all(source.path().join(".git")).expect("git");
        std::fs::write(source.path().join(".git/config"), "secret").expect("git config");
        std::fs::write(source.path().join(".env"), "TOKEN=1").expect("env");
        let cache = tempfile::tempdir().expect("cache");
        let workspace = create_workspace(source.path(), cache.path(), "m1").expect("copy");
        assert!(workspace.join("src/main.rs").exists());
        assert!(!workspace.join("node_modules").exists());
        assert!(!workspace.join(".git").exists());
        assert!(!workspace.join(".env").exists());
    }

    #[test]
    fn diff_and_merge_require_confirmation() {
        let source = tempfile::tempdir().expect("source");
        std::fs::write(source.path().join("a.txt"), "one\n").expect("file");
        let cache = tempfile::tempdir().expect("cache");
        let workspace = create_workspace(source.path(), cache.path(), "m1").expect("copy");
        std::fs::write(workspace.join("a.txt"), "two\n").expect("edit");
        std::fs::write(workspace.join("new.txt"), "new\n").expect("new");
        let changes = diff_workspace(source.path(), &workspace).expect("diff");
        assert_eq!(changes.len(), 2);
        assert!(changes.iter().any(|change| change.kind == "added"));
        assert!(merge_workspace(source.path(), &workspace, false).is_err());
        merge_workspace(source.path(), &workspace, true).expect("merge");
        assert_eq!(
            std::fs::read_to_string(source.path().join("a.txt")).expect("read"),
            "two\n"
        );
        assert!(source.path().join("new.txt").exists());
        let backups = std::fs::read_dir(source.path().join(".rcode-backup")).expect("backup");
        assert!(backups.count() >= 1);
    }

    #[test]
    fn inspector_is_injected_before_body_end() {
        let html = inject_inspector("<html><body>hi</body></html>", "tok");
        assert!(html.contains("rcode-selection"));
        assert!(html.contains("__RCODE_PREVIEW_TOKEN__"));
        assert!(html.find("__RCODE_PREVIEW_TOKEN__").unwrap() < html.find("</body>").unwrap());
    }

    #[test]
    fn preview_root_prefers_dist() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("dist")).expect("dist");
        std::fs::write(dir.path().join("dist/index.html"), "<html></html>").expect("html");
        assert_eq!(detect_preview_root(dir.path()), dir.path().join("dist"));
        std::fs::remove_dir_all(dir.path().join("dist")).expect("rm");
        assert_eq!(detect_preview_root(dir.path()), dir.path());
    }
}
