//! Studio missions: isolated workspaces with an agent session, a review diff and
//! an explicit, confirmed merge back into the real project.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use rcode_schema::{ProjectId, Session};
use rcode_storage::StudioMission;
use serde::Serialize;
use serde_json::{json, Value};

use crate::api::{ApiError, ApiResult};
use crate::snapshot::excluded;
use crate::{AppState, QueuedPrompt};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionDiffEntry {
    pub path: String,
    pub status: String,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionDiff {
    pub added: usize,
    pub modified: usize,
    pub deleted: usize,
    pub files: Vec<MissionDiffEntry>,
}

fn walk(root: &Path, directory: &Path, output: &mut BTreeMap<String, PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if excluded(&name) {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            walk(root, &path, output);
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if let Ok(relative) = path.strip_prefix(root) {
            output.insert(relative.to_string_lossy().replace('\\', "/"), path);
        }
    }
}

fn file_map(root: &Path) -> BTreeMap<String, PathBuf> {
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}

fn safe_relative(value: &str) -> Result<PathBuf, ApiError> {
    let path = Path::new(value);
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(ApiError::bad_request("unsafe mission path"));
    }
    Ok(path.to_path_buf())
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), std::io::Error> {
    fs::create_dir_all(destination)?;
    let files = file_map(source);
    for (relative, path) in files {
        let target = destination.join(safe_relative(&relative).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, error.message)
        })?);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&path, &target)?;
    }
    Ok(())
}

fn project_source(state: &AppState, project_id: &ProjectId) -> ApiResult<PathBuf> {
    let project = state
        .store
        .get_project(project_id)?
        .ok_or_else(|| ApiError::not_found("project not found"))?;
    Ok(PathBuf::from(project.worktree))
}

fn workspace_for(state: &AppState, id: &str) -> PathBuf {
    state.mission_root.join(id)
}

pub fn mission_diff(state: &AppState, mission: &StudioMission) -> ApiResult<MissionDiff> {
    let project = ProjectId::parse(mission.project_id.clone())
        .ok_or_else(|| ApiError::bad_request("invalid project id"))?;
    let source = project_source(state, &project)?;
    let workspace = PathBuf::from(&mission.workspace);
    let source_files = file_map(&source);
    let workspace_files = file_map(&workspace);
    let mut files = Vec::new();
    let mut added = 0;
    let mut modified = 0;
    let mut deleted = 0;
    for (path, workspace_path) in &workspace_files {
        match source_files.get(path) {
            Some(source_path) => {
                let same = fs::read(source_path)
                    .ok()
                    .zip(fs::read(workspace_path).ok())
                    .is_some_and(|(left, right)| left == right);
                if !same {
                    modified += 1;
                    files.push(MissionDiffEntry {
                        path: path.clone(),
                        status: "modified".into(),
                        bytes: fs::metadata(workspace_path).map(|m| m.len()).unwrap_or(0),
                    });
                }
            }
            None => {
                added += 1;
                files.push(MissionDiffEntry {
                    path: path.clone(),
                    status: "added".into(),
                    bytes: fs::metadata(workspace_path).map(|m| m.len()).unwrap_or(0),
                });
            }
        }
    }
    for path in source_files.keys() {
        if !workspace_files.contains_key(path) {
            deleted += 1;
            files.push(MissionDiffEntry {
                path: path.clone(),
                status: "deleted".into(),
                bytes: 0,
            });
        }
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(MissionDiff {
        added,
        modified,
        deleted,
        files,
    })
}

fn backup_root(source: &Path, id: &str) -> PathBuf {
    source.join(".rcode-backup").join(format!("mission-{id}"))
}

pub fn merge(state: &AppState, mission: &StudioMission) -> ApiResult<Value> {
    let project = ProjectId::parse(mission.project_id.clone())
        .ok_or_else(|| ApiError::bad_request("invalid project id"))?;
    let source = project_source(state, &project)?;
    let workspace = PathBuf::from(&mission.workspace);
    let source_files = file_map(&source);
    let workspace_files = file_map(&workspace);
    let backup = backup_root(&source, &mission.id);
    let mut backed_up = 0usize;
    let mut written = 0usize;
    let mut removed = 0usize;

    for (path, workspace_path) in &workspace_files {
        let relative = safe_relative(path)?;
        let target = source.join(&relative);
        let changed = source_files
            .get(path)
            .map(|source_path| {
                fs::read(source_path)
                    .ok()
                    .zip(fs::read(workspace_path).ok())
                    .is_none_or(|(left, right)| left != right)
            })
            .unwrap_or(true);
        if !changed {
            continue;
        }
        if let Some(existing) = source_files.get(path) {
            let backup_path = backup.join(&relative);
            if let Some(parent) = backup_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(existing, &backup_path)?;
            backed_up += 1;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(workspace_path, &target)?;
        written += 1;
    }

    for (path, source_path) in &source_files {
        if workspace_files.contains_key(path) {
            continue;
        }
        let relative = safe_relative(path)?;
        let backup_path = backup.join(&relative);
        if let Some(parent) = backup_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source_path, &backup_path)?;
        fs::remove_file(source_path)?;
        backed_up += 1;
        removed += 1;
    }

    Ok(json!({
        "ok": true,
        "written": written,
        "removed": removed,
        "backups": backed_up,
        "backup": backup.to_string_lossy(),
    }))
}

pub async fn create(
    state: AppState,
    project_id: ProjectId,
    title: String,
    prompt: Option<String>,
    source_session: Option<String>,
) -> ApiResult<StudioMission> {
    let source = project_source(&state, &project_id)?;
    if !source.is_dir() {
        return Err(ApiError::not_found("project directory not found"));
    }
    let id = format!("mis_{}", ulid::Ulid::new());
    let workspace = workspace_for(&state, &id);
    let source_for_copy = source.clone();
    let workspace_for_copy = workspace.clone();
    tokio::task::spawn_blocking(move || copy_tree(&source_for_copy, &workspace_for_copy))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let mut mission = StudioMission {
        id: id.clone(),
        project_id: project_id.to_string(),
        session_id: None,
        title: title.trim().to_string(),
        status: "ready".into(),
        workspace: workspace.to_string_lossy().to_string(),
        diff: None,
    };
    if mission.title.is_empty() {
        mission.title = "Studio mission".into();
    }
    state.store.create_mission(&mission)?;
    if let Some(prompt) = prompt.filter(|value| !value.trim().is_empty()) {
        run(state.clone(), &mission, prompt, source_session).await?;
        mission = state
            .store
            .get_mission(&id)?
            .ok_or_else(|| ApiError::not_found("mission not found"))?;
    }
    Ok(mission)
}

pub async fn run(
    state: AppState,
    mission: &StudioMission,
    prompt: String,
    source_session: Option<String>,
) -> ApiResult<Value> {
    let session = match mission.session_id.as_deref() {
        Some(session_id) => rcode_schema::SessionId::parse(session_id)
            .and_then(|id| state.store.get_session(&id).ok().flatten())
            .ok_or_else(|| ApiError::not_found("mission session not found"))?,
        None => {
            let project = ProjectId::parse(mission.project_id.clone())
                .ok_or_else(|| ApiError::bad_request("invalid project id"))?;
            let source = source_session
                .and_then(rcode_schema::SessionId::parse)
                .and_then(|id| state.store.get_session(&id).ok().flatten());
            let mut session = Session::new(project, mission.workspace.clone());
            session.title = Some(mission.title.clone());
            if let Some(source) = source {
                session.model = source.model;
                session.agent = source.agent;
            }
            state.store.create_session(&session)?;
            state.store.set_session_state(
                &session.id,
                "idle",
                "none",
                rcode_schema::now_ms(),
                None,
                None,
                false,
                None,
                rcode_schema::now_ms(),
            )?;
            let mut mission = mission.clone();
            mission.session_id = Some(session.id.to_string());
            state.store.update_mission(&mission)?;
            session
        }
    };
    if state.runs.lock().await.contains_key(session.id.as_str()) {
        return Err(ApiError::conflict("mission is already running"));
    }
    let prompt = QueuedPrompt {
        id: format!("que_{}", ulid::Ulid::new()),
        texts: vec![prompt],
        images: Vec::new(),
        model: session.model.clone(),
        agent: session.agent.clone(),
        steer: false,
    };
    state.store.update_mission_status(&mission.id, "running")?;
    if !crate::api::start_run_with(state.clone(), session.id, prompt, true).await {
        state.store.update_mission_status(&mission.id, "review")?;
        return Err(ApiError::conflict("could not start the mission run"));
    }
    Ok(json!({"ok": true, "status": "running"}))
}

pub async fn list(state: AppState, project: Option<ProjectId>) -> ApiResult<Vec<Value>> {
    let missions = state.store.list_missions(project.as_ref())?;
    let mut result = Vec::with_capacity(missions.len());
    for mission in missions {
        let mission = refresh_status(&state, &mission).unwrap_or(mission);
        let running = mission.session_id.as_deref().is_some_and(|id| {
            state
                .runs
                .try_lock()
                .map(|runs| runs.contains_key(id))
                .unwrap_or(true)
        });
        result.push(json!({"mission": mission, "running": running}));
    }
    Ok(result)
}

pub fn refresh_status(state: &AppState, mission: &StudioMission) -> ApiResult<StudioMission> {
    if mission.status != "running" {
        return Ok(mission.clone());
    }
    let Some(session_id) = mission.session_id.as_deref() else {
        return Ok(mission.clone());
    };
    if state
        .runs
        .try_lock()
        .map(|runs| runs.contains_key(session_id))
        .unwrap_or(true)
    {
        return Ok(mission.clone());
    }
    let diff = mission_diff(state, mission)?;
    let mut next = mission.clone();
    next.status = if diff.added + diff.modified + diff.deleted > 0 {
        "review".into()
    } else {
        "ready".into()
    };
    state.store.update_mission(&next)?;
    Ok(next)
}

pub fn archive(state: &AppState, mission: &mut StudioMission) -> ApiResult<()> {
    mission.status = "archived".into();
    state.store.update_mission(mission)?;
    Ok(())
}

pub fn delete(state: &AppState, mission: &StudioMission) -> ApiResult<()> {
    let workspace = PathBuf::from(&mission.workspace);
    if workspace.starts_with(&state.mission_root) {
        let _ = fs::remove_dir_all(workspace);
    }
    state.store.delete_mission(&mission.id)?;
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMission {
    pub project_id: String,
    pub title: String,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct RunMission {
    pub prompt: String,
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct MergeMission {
    #[serde(default)]
    pub confirm: bool,
}

#[derive(Debug, serde::Deserialize)]
pub struct MissionListQuery {
    #[serde(default, rename = "projectId")]
    pub project_id: Option<String>,
}

fn mission_id(value: &str) -> ApiResult<String> {
    let value = value.trim();
    if !value.starts_with("mis_") {
        return Err(ApiError::bad_request("invalid mission id"));
    }
    Ok(value.to_string())
}

pub async fn list_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Query(query): axum::extract::Query<MissionListQuery>,
) -> ApiResult<axum::Json<Value>> {
    let project = match query.project_id {
        Some(value) => Some(
            ProjectId::parse(value).ok_or_else(|| ApiError::bad_request("invalid project id"))?,
        ),
        None => None,
    };
    let items = list(state, project).await?;
    Ok(axum::Json(Value::Array(items)))
}

pub async fn create_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::Json(body): axum::Json<CreateMission>,
) -> ApiResult<axum::Json<Value>> {
    let project = ProjectId::parse(body.project_id)
        .ok_or_else(|| ApiError::bad_request("invalid project id"))?;
    let mission = create(state, project, body.title, body.prompt, body.session_id).await?;
    Ok(axum::Json(json!({"mission": mission})))
}

pub async fn get_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> ApiResult<axum::Json<Value>> {
    let id = mission_id(&id)?;
    let mission = state
        .store
        .get_mission(&id)?
        .ok_or_else(|| ApiError::not_found("mission not found"))?;
    let mission = refresh_status(&state, &mission)?;
    let running = mission.session_id.as_deref().is_some_and(|session| {
        state
            .runs
            .try_lock()
            .map(|runs| runs.contains_key(session))
            .unwrap_or(true)
    });
    Ok(axum::Json(json!({"mission": mission, "running": running})))
}

pub async fn run_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::Json(body): axum::Json<RunMission>,
) -> ApiResult<axum::Json<Value>> {
    let id = mission_id(&id)?;
    let mission = state
        .store
        .get_mission(&id)?
        .ok_or_else(|| ApiError::not_found("mission not found"))?;
    if body.prompt.trim().is_empty() {
        return Err(ApiError::bad_request("mission prompt cannot be empty"));
    }
    run(state, &mission, body.prompt, body.session_id).await?;
    Ok(axum::Json(json!({"ok": true, "status": "running"})))
}

pub async fn diff_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> ApiResult<axum::Json<Value>> {
    let id = mission_id(&id)?;
    let mission = state
        .store
        .get_mission(&id)?
        .ok_or_else(|| ApiError::not_found("mission not found"))?;
    let diff = mission_diff(&state, &mission)?;
    Ok(axum::Json(json!(diff)))
}

pub async fn merge_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::Json(body): axum::Json<MergeMission>,
) -> ApiResult<axum::Json<Value>> {
    if !body.confirm {
        return Err(ApiError::bad_request("merge requires confirm=true"));
    }
    let id = mission_id(&id)?;
    let mut mission = state
        .store
        .get_mission(&id)?
        .ok_or_else(|| ApiError::not_found("mission not found"))?;
    let result = merge(&state, &mission)?;
    mission.status = "merged".into();
    state.store.update_mission(&mission)?;
    Ok(axum::Json(result))
}

pub async fn archive_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> ApiResult<axum::Json<Value>> {
    let id = mission_id(&id)?;
    let mut mission = state
        .store
        .get_mission(&id)?
        .ok_or_else(|| ApiError::not_found("mission not found"))?;
    archive(&state, &mut mission)?;
    Ok(axum::Json(json!({"ok": true})))
}

pub async fn delete_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> ApiResult<axum::Json<Value>> {
    let id = mission_id(&id)?;
    let mission = state
        .store
        .get_mission(&id)?
        .ok_or_else(|| ApiError::not_found("mission not found"))?;
    if mission.session_id.as_deref().is_some_and(|session| {
        state
            .runs
            .try_lock()
            .map(|runs| runs.contains_key(session))
            .unwrap_or(false)
    }) {
        return Err(ApiError::conflict("cannot delete a running mission"));
    }
    delete(&state, &mission)?;
    Ok(axum::Json(json!({"deleted": true})))
}
