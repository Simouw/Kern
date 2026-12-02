//! Workspace-confined file listing/peek endpoints and per-Space Stickies CRUD.
//!
//! Security invariant: file listing and file reading strictly resolve against a
//! registered Space/session workspace using [`kern_core::PermissionEngine`],
//! refusing traversal, symlinks outside the workspace, and sensitive files.

use std::fs;
use std::path::{Path, PathBuf};

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::Json;
use kern_core::permission::PathEscape;
use kern_core::PermissionEngine;
use kern_schema::{PermissionRules, ProjectId, SessionId, StickyNote};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{ApiError, ApiResult};
use crate::AppState;

const MAX_WALK_FILES: usize = 2500;
const MAX_WALK_DEPTH: usize = 9;
const MAX_PEEK_BYTES: u64 = 256 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFilesQuery {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub directory: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileQuery {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub directory: Option<String>,
    pub path: String,
    #[serde(default)]
    pub line: Option<usize>,
    #[serde(default)]
    pub max_lines: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceFileEntry {
    path: String,
    name: String,
    ext: String,
    size: u64,
}

fn resolve_workspace_root(
    state: &AppState,
    session_id: Option<&str>,
    directory: Option<&str>,
) -> ApiResult<PathBuf> {
    if let Some(sid) = session_id.filter(|s| !s.trim().is_empty()) {
        let parsed =
            SessionId::parse(sid).ok_or_else(|| ApiError::bad_request("invalid session id"))?;
        let session = state
            .store
            .get_session(&parsed)?
            .ok_or_else(|| ApiError::not_found("session not found"))?;
        let root = PathBuf::from(&session.directory)
            .canonicalize()
            .map_err(|_| ApiError::not_found("session directory not found"))?;
        return Ok(root);
    }

    let raw = directory
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("sessionId or directory is required"))?;
    let candidate = Path::new(raw)
        .canonicalize()
        .map_err(|_| ApiError::not_found("workspace directory not found"))?;
    if !candidate.is_dir() {
        return Err(ApiError::bad_request("workspace path is not a directory"));
    }

    let projects = state.store.list_projects()?;
    let registered = projects.iter().any(|project| {
        Path::new(&project.worktree)
            .canonicalize()
            .map(|p| p == candidate)
            .unwrap_or(false)
            || project.directories.iter().any(|dir| {
                Path::new(dir)
                    .canonicalize()
                    .map(|p| p == candidate)
                    .unwrap_or(false)
            })
    });
    if !registered {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "directory is not a registered Space",
        ));
    }
    Ok(candidate)
}

fn map_escape(err: PathEscape) -> ApiError {
    match err {
        PathEscape::NotFound(_) => ApiError::not_found("file not found"),
        PathEscape::Sensitive(_) => {
            ApiError::new(StatusCode::FORBIDDEN, "sensitive file is protected")
        }
        PathEscape::ParentTraversal(_) | PathEscape::Outside(_) => {
            ApiError::new(StatusCode::FORBIDDEN, "path escapes the workspace")
        }
    }
}

pub async fn list_files(
    State(state): State<AppState>,
    Query(query): Query<WorkspaceFilesQuery>,
) -> ApiResult<Json<Value>> {
    let root = resolve_workspace_root(
        &state,
        query.session_id.as_deref(),
        query.directory.as_deref(),
    )?;
    let q = query.q.unwrap_or_default().trim().to_ascii_lowercase();
    let limit = query.limit.unwrap_or(60).clamp(1, 200);

    let entries = tokio::task::spawn_blocking(move || walk_files(&root, &q, limit))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?;

    Ok(Json(json!({ "files": entries })))
}

fn walk_files(root: &Path, q: &str, limit: usize) -> Vec<WorkspaceFileEntry> {
    let engine = PermissionEngine::new(PermissionRules::default(), root);
    let mut visited = 0usize;
    let mut all = Vec::new();
    collect_files(root, root, &engine, 0, &mut visited, &mut all);

    let mut matched: Vec<(i32, WorkspaceFileEntry)> = all
        .into_iter()
        .filter_map(|entry| {
            if q.is_empty() {
                return Some((0, entry));
            }
            let path_l = entry.path.to_ascii_lowercase();
            let name_l = entry.name.to_ascii_lowercase();
            if name_l == q {
                Some((0, entry))
            } else if name_l.starts_with(q) {
                Some((1, entry))
            } else if name_l.contains(q) {
                Some((2, entry))
            } else if path_l.contains(q) {
                Some((3, entry))
            } else {
                None
            }
        })
        .collect();

    matched.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.path.cmp(&b.1.path)));
    matched
        .into_iter()
        .take(limit)
        .map(|(_, entry)| entry)
        .collect()
}

fn collect_files(
    root: &Path,
    dir: &Path,
    engine: &PermissionEngine,
    depth: usize,
    visited: &mut usize,
    out: &mut Vec<WorkspaceFileEntry>,
) {
    if depth > MAX_WALK_DEPTH || *visited >= MAX_WALK_FILES {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        if *visited >= MAX_WALK_FILES {
            break;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') && name_str != ".github" {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            if matches!(
                name_str.as_ref(),
                "node_modules" | "target" | "dist" | "build" | ".next" | ".nuxt" | "out"
            ) {
                continue;
            }
            collect_files(root, &path, engine, depth + 1, visited, out);
        } else if ft.is_file() {
            *visited += 1;
            if engine.resolve(&path).is_err() {
                continue;
            }
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_string();
            out.push(WorkspaceFileEntry {
                path: rel.to_string_lossy().replace('\\', "/"),
                name: name_str.into_owned(),
                ext,
                size,
            });
        }
    }
}

pub async fn read_file(
    State(state): State<AppState>,
    Query(query): Query<WorkspaceFileQuery>,
) -> ApiResult<Json<Value>> {
    let root = resolve_workspace_root(
        &state,
        query.session_id.as_deref(),
        query.directory.as_deref(),
    )?;
    if query.path.trim().is_empty() {
        return Err(ApiError::bad_request("path is required"));
    }
    let engine = PermissionEngine::new(PermissionRules::default(), &root);
    let resolved = engine.resolve(Path::new(&query.path)).map_err(map_escape)?;
    let meta = tokio::fs::metadata(&resolved).await?;
    if !meta.is_file() {
        return Err(ApiError::bad_request("target is not a regular file"));
    }
    let rel = resolved
        .strip_prefix(&root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| query.path.clone());
    let max_lines = query.max_lines.unwrap_or(240).clamp(10, 800);
    let focus_line = query.line.filter(|&l| l > 0);

    let file = tokio::fs::File::open(&resolved).await?;
    let mut bytes = Vec::with_capacity((meta.len().min(MAX_PEEK_BYTES)) as usize);
    use tokio::io::AsyncReadExt;
    file.take(MAX_PEEK_BYTES + 1)
        .read_to_end(&mut bytes)
        .await?;
    let byte_truncated = bytes.len() as u64 > MAX_PEEK_BYTES;
    if byte_truncated {
        bytes.truncate(MAX_PEEK_BYTES as usize);
    }

    if bytes.contains(&0) {
        return Ok(Json(json!({
            "path": rel,
            "startLine": 1,
            "endLine": 0,
            "totalLines": 0,
            "truncated": true,
            "binary": true,
            "size": meta.len(),
            "content": "",
        })));
    }

    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let total_lines = lines.len();
    let start_idx = if let Some(focus) = focus_line {
        focus.saturating_sub(1).saturating_sub(max_lines / 3)
    } else {
        0
    };
    let end_idx = (start_idx + max_lines).min(total_lines);
    let slice = lines[start_idx..end_idx].join("\n");
    let truncated = byte_truncated || end_idx < total_lines || start_idx > 0;

    Ok(Json(json!({
        "path": rel,
        "startLine": if total_lines == 0 { 0 } else { start_idx + 1 },
        "endLine": end_idx,
        "totalLines": total_lines,
        "truncated": truncated,
        "binary": false,
        "size": meta.len(),
        "content": slice,
    })))
}

// ----------------------------------------------------------------- stickies

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StickyQuery {
    #[serde(default)]
    pub project_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStickyInput {
    pub project_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub pinned: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStickyInput {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub pinned: Option<bool>,
}

fn sanitize_color(color: Option<&str>) -> String {
    match color.map(str::trim) {
        Some("ember" | "cobalt" | "jade" | "violet" | "amber" | "crimson" | "neutral") => {
            color.unwrap().trim().to_string()
        }
        _ => "amber".to_string(),
    }
}

pub async fn list_stickies(
    State(state): State<AppState>,
    Query(query): Query<StickyQuery>,
) -> ApiResult<Json<Value>> {
    let project = match query.project_id.as_deref().filter(|s| !s.is_empty()) {
        Some(id) => {
            Some(ProjectId::parse(id).ok_or_else(|| ApiError::bad_request("invalid project id"))?)
        }
        None => None,
    };
    let notes = state.store.list_stickies(project.as_ref())?;
    Ok(Json(json!(notes)))
}

pub async fn create_sticky(
    State(state): State<AppState>,
    Json(body): Json<CreateStickyInput>,
) -> ApiResult<Json<Value>> {
    let project_id = ProjectId::parse(&body.project_id)
        .ok_or_else(|| ApiError::bad_request("invalid project id"))?;
    if state.store.get_project(&project_id)?.is_none() {
        return Err(ApiError::not_found("project not found"));
    }
    let title = body.title.trim().chars().take(160).collect::<String>();
    let text = body.body.trim().chars().take(8000).collect::<String>();
    if title.is_empty() && text.is_empty() {
        return Err(ApiError::bad_request("sticky title or body is required"));
    }
    let now = kern_schema::now_ms();
    let note = StickyNote {
        id: format!("stk_{}", ulid::Ulid::new()),
        project_id,
        title,
        body: text,
        color: sanitize_color(body.color.as_deref()),
        pinned: body.pinned.unwrap_or(false),
        time_created: now,
        time_updated: now,
    };
    state.store.upsert_sticky(&note)?;
    Ok(Json(json!(note)))
}

pub async fn update_sticky(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<UpdateStickyInput>,
) -> ApiResult<Json<Value>> {
    let mut note = state
        .store
        .get_sticky(&id)?
        .ok_or_else(|| ApiError::not_found("sticky not found"))?;
    if let Some(title) = body.title {
        note.title = title.trim().chars().take(160).collect();
    }
    if let Some(text) = body.body {
        note.body = text.trim().chars().take(8000).collect();
    }
    if let Some(color) = body.color {
        note.color = sanitize_color(Some(&color));
    }
    if let Some(pinned) = body.pinned {
        note.pinned = pinned;
    }
    note.time_updated = kern_schema::now_ms();
    state.store.upsert_sticky(&note)?;
    Ok(Json(json!(note)))
}

pub async fn delete_sticky(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<Json<Value>> {
    let deleted = state.store.delete_sticky(&id)?;
    if !deleted {
        return Err(ApiError::not_found("sticky not found"));
    }
    Ok(Json(json!({ "deleted": true })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenUrlBody {
    pub url: String,
}

pub fn validate_external_url(raw: &str) -> Result<url::Url, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(ApiError::bad_request("invalid external URL"));
    }
    let parsed = url::Url::parse(trimmed).map_err(|_| ApiError::bad_request("invalid URL"))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(ApiError::bad_request(
            "only http and https URLs can be opened",
        ));
    }
    Ok(parsed)
}

/// Opens a validated `http`/`https` URL in the host OS browser without invoking a shell.
pub fn open_external_url(raw: &str) -> Result<String, (StatusCode, String)> {
    let parsed = validate_external_url(raw).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            format!("{}: invalid URL", err_reason(raw)),
        )
    })?;
    let target = parsed.as_str().to_string();

    let mut command = {
        #[cfg(target_os = "macos")]
        {
            let mut cmd = std::process::Command::new("open");
            cmd.arg(&target);
            cmd
        }
        #[cfg(target_os = "windows")]
        {
            let mut cmd = std::process::Command::new("explorer");
            cmd.arg(&target);
            cmd
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let mut cmd = std::process::Command::new("xdg-open");
            cmd.arg(&target);
            cmd
        }
    };

    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("failed to launch browser: {error}"),
            )
        })?;

    Ok(target)
}

fn err_reason(raw: &str) -> &'static str {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        "empty or control characters"
    } else {
        "unsupported scheme or host"
    }
}

pub fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

/// Expands a leading `~` or `~/` (or `~\`) to the user's home directory.
pub fn expand_user_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed == "~" {
        if let Some(home) = user_home_dir() {
            return home;
        }
    } else if let Some(rest) = trimmed
        .strip_prefix("~/")
        .or_else(|| trimmed.strip_prefix("~\\"))
    {
        if let Some(home) = user_home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirBrowseQuery {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub hidden: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDirectoryBody {
    pub parent: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DirEntryInfo {
    name: String,
    path: String,
    is_git: bool,
    hidden: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DirCrumb {
    name: String,
    path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DirRoot {
    name: String,
    path: String,
    kind: &'static str,
}

const MAX_DIR_BROWSE_ENTRIES: usize = 500;

fn build_crumbs(dir: &Path) -> Vec<DirCrumb> {
    let mut ancestors: Vec<&Path> = dir.ancestors().collect();
    ancestors.reverse();
    ancestors
        .into_iter()
        .map(|p| {
            let label = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| p.to_string_lossy().to_string());
            DirCrumb {
                name: label,
                path: p.to_string_lossy().to_string(),
            }
        })
        .collect()
}

fn quick_roots() -> Vec<DirRoot> {
    let mut roots = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push = |name: String, path: PathBuf, kind: &'static str| {
        if !path.is_dir() {
            return;
        }
        let key = path
            .canonicalize()
            .unwrap_or_else(|_| path.clone())
            .to_string_lossy()
            .to_string();
        if seen.insert(key.clone()) {
            roots.push(DirRoot {
                name,
                path: key,
                kind,
            });
        }
    };

    if let Some(home) = user_home_dir() {
        push("Home".into(), home.clone(), "home");
        for (rel, label, kind) in [
            ("Desktop", "Desktop", "folder"),
            ("Documents", "Documents", "folder"),
            ("Downloads", "Downloads", "folder"),
            ("code", "code", "code"),
            ("Projects", "Projects", "code"),
            ("projects", "projects", "code"),
            ("repos", "repos", "code"),
            ("workspace", "workspace", "code"),
        ] {
            push(label.into(), home.join(rel), kind);
        }
    }

    #[cfg(windows)]
    {
        for letter in b'A'..=b'Z' {
            let drive = PathBuf::from(format!("{}:\\", letter as char));
            if drive.is_dir() {
                push(format!("{}:\\", letter as char), drive, "drive");
            }
        }
    }

    #[cfg(not(windows))]
    {
        push("/".into(), PathBuf::from("/"), "drive");
    }

    roots
}

fn list_subdirs(dir: &Path, include_hidden: bool) -> ApiResult<(Vec<DirEntryInfo>, bool)> {
    let read_dir = fs::read_dir(dir).map_err(|error| {
        if error.kind() == std::io::ErrorKind::PermissionDenied {
            ApiError::new(
                StatusCode::FORBIDDEN,
                format!("permission denied reading {}", dir.display()),
            )
        } else {
            ApiError::bad_request(format!("cannot read {}: {error}", dir.display()))
        }
    })?;

    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        let path = item.path();
        let is_dir = file_type.is_dir() || (file_type.is_symlink() && path.is_dir());
        if !is_dir {
            continue;
        }
        let name = item.file_name().to_string_lossy().to_string();
        let hidden = name.starts_with('.');
        if hidden && !include_hidden {
            continue;
        }
        let is_git = path.join(".git").exists();
        entries.push(DirEntryInfo {
            name,
            path: path.to_string_lossy().to_string(),
            is_git,
            hidden,
        });
    }

    entries.sort_by(|a, b| {
        a.hidden
            .cmp(&b.hidden)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let truncated = entries.len() > MAX_DIR_BROWSE_ENTRIES;
    if truncated {
        entries.truncate(MAX_DIR_BROWSE_ENTRIES);
    }
    Ok((entries, truncated))
}

fn browse_directories_blocking(query: DirBrowseQuery) -> ApiResult<Value> {
    let raw = query.path.as_deref().map(str::trim).unwrap_or("");
    let candidate = if raw.is_empty() {
        user_home_dir()
            .or_else(|| std::env::current_dir().ok())
            .ok_or_else(|| ApiError::not_found("no default directory available"))?
    } else {
        expand_user_path(raw)
    };
    if !candidate.exists() {
        return Err(ApiError::not_found(format!(
            "directory does not exist: {}",
            candidate.display()
        )));
    }
    if !candidate.is_dir() {
        return Err(ApiError::bad_request(format!(
            "not a directory: {}",
            candidate.display()
        )));
    }
    let current = candidate
        .canonicalize()
        .unwrap_or_else(|_| candidate.clone());
    let include_hidden = query.hidden.unwrap_or(false);
    let (entries, truncated) = list_subdirs(&current, include_hidden)?;
    let parent = current
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .filter(|s| !s.is_empty());

    Ok(json!({
        "current": current.to_string_lossy(),
        "parent": parent,
        "separator": std::path::MAIN_SEPARATOR.to_string(),
        "crumbs": build_crumbs(&current),
        "roots": quick_roots(),
        "entries": entries,
        "truncated": truncated,
    }))
}

/// Lists subdirectories for the in-app project folder browser (`GET /api/fs/dirs`).
/// Returns directory metadata only — never regular file entries or file contents.
pub async fn browse_directories(Query(query): Query<DirBrowseQuery>) -> ApiResult<Json<Value>> {
    let value = tokio::task::spawn_blocking(move || browse_directories_blocking(query))
        .await
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))??;
    Ok(Json(value))
}

fn create_directory_blocking(body: CreateDirectoryBody) -> ApiResult<Value> {
    let parent_raw = body.parent.trim();
    if parent_raw.is_empty() {
        return Err(ApiError::bad_request("parent directory is required"));
    }
    let parent = expand_user_path(parent_raw);
    if !parent.is_dir() {
        return Err(ApiError::not_found(format!(
            "parent directory does not exist: {}",
            parent.display()
        )));
    }
    let name = body.name.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(char::is_control)
    {
        return Err(ApiError::bad_request("invalid folder name"));
    }
    let target = parent.join(name);
    if target.exists() {
        return Err(ApiError::bad_request(
            "a folder with that name already exists",
        ));
    }
    fs::create_dir(&target)
        .map_err(|error| ApiError::bad_request(format!("failed to create folder: {error}")))?;
    let canon = target.canonicalize().unwrap_or(target);
    Ok(json!({
        "name": name,
        "path": canon.to_string_lossy(),
    }))
}

/// Creates a single new subfolder inside an existing directory (`POST /api/fs/mkdir`).
pub async fn create_directory(Json(body): Json<CreateDirectoryBody>) -> ApiResult<Json<Value>> {
    let value = tokio::task::spawn_blocking(move || create_directory_blocking(body))
        .await
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))??;
    Ok(Json(value))
}

pub async fn open_url(Json(body): Json<OpenUrlBody>) -> ApiResult<Json<Value>> {
    let opened =
        open_external_url(&body.url).map_err(|(status, message)| ApiError::new(status, message))?;
    Ok(Json(json!({ "opened": true, "url": opened })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_url_validation_allows_http_only() {
        assert!(validate_external_url("https://opencode.ai/auth").is_ok());
        assert!(validate_external_url("http://127.0.0.1:4096/callback").is_ok());
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("   ").is_err());
    }

    #[test]
    fn walk_files_filters_sensitive_and_respects_query() {
        let dir = tempfile::tempdir().expect("tmp");
        let root = dir.path().canonicalize().expect("canon");
        fs::create_dir_all(root.join("src")).expect("src");
        fs::create_dir_all(root.join("node_modules/pkg")).expect("nm");
        fs::write(root.join("src/App.tsx"), "export function App() {}").expect("app");
        fs::write(root.join(".env"), "SECRET=1").expect("env");
        fs::write(root.join("node_modules/pkg/index.js"), "x").expect("nmf");

        let all = walk_files(&root, "", 50);
        let paths: Vec<&str> = all.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"src/App.tsx"));
        assert!(!paths.contains(&".env"));
        assert!(!paths.iter().any(|p| p.contains("node_modules")));

        let q = walk_files(&root, "app", 50);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].path, "src/App.tsx");
    }

    #[test]
    fn sticky_note_and_inbox_dismiss_round_trip() {
        let store = kern_storage::Store::open_memory().expect("store");
        let dir = tempfile::tempdir().expect("tmp");
        let mut project = store.project_for_directory(dir.path()).expect("project");
        project.instructions = Some("Keep PRs small".into());
        project.icon = Some("sparkles".into());
        project.default_agent = Some("build".into());
        store.upsert_project(&project).expect("update");
        let reloaded = store.get_project(&project.id).expect("get").expect("some");
        assert_eq!(reloaded.instructions.as_deref(), Some("Keep PRs small"));
        assert_eq!(reloaded.icon.as_deref(), Some("sparkles"));

        let now = kern_schema::now_ms();
        let note = StickyNote {
            id: format!("stk_{}", ulid::Ulid::new()),
            project_id: project.id.clone(),
            title: "Polish buttons".into(),
            body: "Add cursor spotlight".into(),
            color: "amber".into(),
            pinned: true,
            time_created: now,
            time_updated: now,
        };
        store.upsert_sticky(&note).expect("sticky");
        assert_eq!(
            store.list_stickies(Some(&project.id)).expect("list").len(),
            1
        );
        assert!(store.delete_sticky(&note.id).expect("del"));
        assert!(store
            .list_stickies(Some(&project.id))
            .expect("empty")
            .is_empty());

        let session = kern_schema::Session::new(project.id.clone(), dir.path().to_string_lossy());
        store.create_session(&session).expect("session");
        store
            .set_session_state(
                &session.id,
                "done",
                "done",
                now,
                None,
                Some("ok"),
                true,
                None,
                now,
            )
            .expect("state");
        let count = store.dismiss_all_inbox(now + 10).expect("dismiss");
        assert_eq!(count, 1);
        let st = store
            .get_session_state(&session.id)
            .expect("get st")
            .expect("some");
        assert!(!st.unread);
        assert!(st.dismissed_at.is_some());
    }

    #[test]
    fn dir_browser_lists_only_subdirs_and_creates_safe_folders() {
        let dir = tempfile::tempdir().expect("tmp");
        let root = dir.path().canonicalize().expect("canon");
        fs::create_dir_all(root.join("alpha/.git")).expect("alpha");
        fs::create_dir_all(root.join(".secret_dir")).expect("hidden");
        fs::write(root.join("note.txt"), "hi").expect("file");

        let (visible, trunc) = list_subdirs(&root, false).expect("list");
        assert!(!trunc);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "alpha");
        assert!(visible[0].is_git);

        let (with_hidden, _) = list_subdirs(&root, true).expect("list hidden");
        assert_eq!(with_hidden.len(), 2);
        assert_eq!(with_hidden[0].name, "alpha");
        assert_eq!(with_hidden[1].name, ".secret_dir");
    }
}
