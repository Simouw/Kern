use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use futures::StreamExt;
use kern_agent::{ApprovalRequest, Approver, RunOptions};
use kern_auth::ConsoleClient;
use kern_schema::llm::{LlmEvent, LlmMessage, LlmRequest};
use kern_schema::{
    EventPayload, Message, MessageId, Part, PartData, PartId, Role, Session, SessionId,
    SessionState, KERN_VERSION,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::snapshot;
use crate::{AppState, PendingApprovals, PendingPermission};

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({"error": self.message}))).into_response()
    }
}

impl From<kern_auth::credential::CredentialError> for ApiError {
    fn from(error: kern_auth::credential::CredentialError) -> Self {
        tracing::error!(%error, "credential error");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "credential storage error",
        )
    }
}

impl From<kern_auth::ConsoleError> for ApiError {
    fn from(error: kern_auth::ConsoleError) -> Self {
        match error {
            kern_auth::ConsoleError::SignedOut => {
                Self::new(StatusCode::UNAUTHORIZED, "signed out; reconnect")
            }
            kern_auth::ConsoleError::SsoRequired { url, .. } => {
                Self::new(StatusCode::FORBIDDEN, format!("SSO required: {url}"))
            }
            other => Self::new(StatusCode::BAD_GATEWAY, other.to_string()),
        }
    }
}

impl From<crate::studio::StudioError> for ApiError {
    fn from(error: crate::studio::StudioError) -> Self {
        match error {
            crate::studio::StudioError::NotFound => Self::not_found(error.to_string()),
            crate::studio::StudioError::Invalid(message) => Self::bad_request(message),
            other => {
                tracing::error!(%other, "studio error");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "studio error")
            }
        }
    }
}

impl From<std::io::Error> for ApiError {
    fn from(error: std::io::Error) -> Self {
        Self::new(StatusCode::BAD_REQUEST, error.to_string())
    }
}

impl From<kern_storage::Error> for ApiError {
    fn from(error: kern_storage::Error) -> Self {
        match error {
            kern_storage::Error::NotFound(_) => Self::not_found(error.to_string()),
            other => {
                tracing::error!(%other, "storage error");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "storage error")
            }
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

pub async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "version": KERN_VERSION,
        "protocol": kern_schema::PROTOCOL_VERSION,
        "uptimeMs": state.started.elapsed().as_millis() as u64,
    }))
}

pub async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(json!({"error": "not found", "message": "no such route"})),
    )
}

pub async fn ui_missing() -> Html<&'static str> {
    Html(
        "<!doctype html><meta charset=utf-8><title>Kern</title>\
         <style>body{background:#101112;color:#f1f1ef;font:14px ui-monospace,monospace;padding:48px}\
         h1{font-size:28px;letter-spacing:-.04em}p{color:#b7b8b6;max-width:60ch}</style>\
         <h1>Kern</h1><p>The server is running. Build the UI with <code>cd ui && npm install && npm run build</code>, then restart with <code>--ui ui/dist</code>.</p>",
    )
}

pub async fn openapi() -> Json<Value> {
    Json(json!({
        "openapi": "3.1.0",
        "info": {"title": "Kern local API", "version": KERN_VERSION},
        "servers": [{"url": "/"}],
        "paths": {
            "/health": {"get": {"summary": "Health and version"}},
            "/api/project": {"get": {}, "post": {}},
            "/api/session": {"get": {}, "post": {}},
            "/api/session/{id}": {"get": {}, "delete": {}, "patch": {}},
            "/api/session/{id}/adopt": {"post": {}},
            "/api/session/{id}/event-cursor": {"get": {}},
            "/api/session/{id}/state": {"get": {}},
            "/api/session/{id}/message": {"get": {}, "post": {}},
            "/api/session/{id}/interrupt": {"post": {}},
            "/api/session/{id}/permission/{permissionID}": {"post": {}},
            "/api/event": {"get": {"summary": "SSE stream with replay via ?sessionID=&after="}},
            "/api/agent": {"get": {}},
            "/api/provider": {"get": {}},
            "/api/model": {"get": {}},
            "/api/config": {"get": {}},
            "/api/usage": {"get": {}}
        }
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProject {
    pub directory: Option<String>,
}

pub async fn list_projects(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(state.store.list_projects()?)))
}

pub async fn create_project(
    State(state): State<AppState>,
    Json(body): Json<CreateProject>,
) -> ApiResult<Json<Value>> {
    let directory = match body.directory {
        Some(directory) => crate::workspace_api::expand_user_path(&directory),
        None => {
            std::env::current_dir().map_err(|error| ApiError::bad_request(error.to_string()))?
        }
    };
    if !directory.exists() {
        return Err(ApiError::bad_request(format!(
            "directory does not exist: {}",
            directory.display()
        )));
    }
    let project = state.store.project_for_directory(&directory)?;
    Ok(Json(json!(project)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProject {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon_color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub default_agent: Option<String>,
}

fn clean_opt_update(
    value: Option<String>,
    current: Option<String>,
    max_len: usize,
) -> Option<String> {
    match value {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.chars().take(max_len).collect())
            }
        }
        None => current,
    }
}

pub async fn update_project(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateProject>,
) -> ApiResult<Json<Value>> {
    let project_id = kern_schema::ProjectId::parse(&id)
        .ok_or_else(|| ApiError::bad_request("invalid project id"))?;
    let mut project = state
        .store
        .get_project(&project_id)?
        .ok_or_else(|| ApiError::not_found("project not found"))?;
    project.name = clean_opt_update(body.name, project.name, 120);
    project.icon_color = clean_opt_update(body.icon_color, project.icon_color, 32);
    project.icon = clean_opt_update(body.icon, project.icon, 32);
    project.instructions = clean_opt_update(body.instructions, project.instructions, 16_000);
    project.default_agent = clean_opt_update(body.default_agent, project.default_agent, 64);
    if let Some(model) = body.default_model {
        let trimmed = model.trim();
        project.default_model = if trimmed.is_empty() {
            None
        } else {
            Some(
                kern_schema::Config::parse_model_ref(trimmed)
                    .ok_or_else(|| ApiError::bad_request("model must be `provider/model`"))?,
            )
        };
    }
    project.time_updated = kern_schema::now_ms();
    state.store.upsert_project(&project)?;
    Ok(Json(json!(project)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSession {
    pub project_id: Option<String>,
    pub directory: Option<String>,
    pub title: Option<String>,
    pub model: Option<String>,
    pub agent: Option<String>,
    pub parent_id: Option<String>,
}

pub async fn create_session(
    State(state): State<AppState>,
    Json(body): Json<CreateSession>,
) -> ApiResult<Json<Value>> {
    let project = match (body.project_id.as_deref(), body.directory.as_deref()) {
        (Some(id), _) => {
            let id = kern_schema::ProjectId::parse(id)
                .ok_or_else(|| ApiError::bad_request("invalid project id"))?;
            state
                .store
                .get_project(&id)?
                .ok_or_else(|| ApiError::not_found("project not found"))?
        }
        (None, Some(directory)) => state
            .store
            .project_for_directory(&PathBuf::from(directory))?,
        (None, None) => {
            let directory = std::env::current_dir()
                .map_err(|error| ApiError::bad_request(error.to_string()))?;
            state.store.project_for_directory(&directory)?
        }
    };
    let mut session = Session::new(project.id.clone(), project.worktree.clone());
    session.title = body.title;
    session.agent = body.agent.or_else(|| project.default_agent.clone());
    if let Some(model) = body.model {
        session.model = Some(
            kern_schema::Config::parse_model_ref(&model)
                .ok_or_else(|| ApiError::bad_request("model must be `provider/model`"))?,
        );
    } else if let Some(default_model) = &project.default_model {
        session.model = Some(default_model.clone());
    }
    if let Some(parent) = body.parent_id {
        session.parent_id = Some(
            SessionId::parse(parent).ok_or_else(|| ApiError::bad_request("invalid parent id"))?,
        );
    }
    state.store.create_session(&session)?;
    let now = kern_schema::now_ms();
    state.store.set_session_state(
        &session.id,
        if session.read_only {
            "read_only"
        } else {
            "idle"
        },
        "none",
        now,
        None,
        None,
        false,
        None,
        now,
    )?;
    state.bus.publish(
        session.id.as_str(),
        EventPayload::SessionCreated {
            session: session.clone(),
        },
    )?;
    Ok(Json(json!(session)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListQuery {
    pub project_id: Option<String>,
    pub limit: Option<u32>,
    /// `true` lists archived sessions instead of active ones.
    pub archived: Option<bool>,
}

pub async fn list_sessions(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let project = match query.project_id {
        Some(id) => Some(
            kern_schema::ProjectId::parse(id)
                .ok_or_else(|| ApiError::bad_request("invalid project id"))?,
        ),
        None => None,
    };
    let sessions = state.store.list_sessions_filtered(
        project.as_ref(),
        query.limit.unwrap_or(100).min(500),
        query.archived.unwrap_or(false),
    )?;
    Ok(Json(json!(sessions)))
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub limit: Option<u32>,
}

/// Full-text search across session titles and message text. Results are
/// deduplicated by session, with the best matching snippet retained.
pub async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<Value>> {
    let raw = query.q.trim();
    if raw.chars().count() < 2 {
        return Ok(Json(Value::Array(Vec::new())));
    }
    let limit = query.limit.unwrap_or(20).clamp(1, 50);
    let expression = raw
        .split_whitespace()
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{}\"", token.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ");
    let mut seen = HashSet::new();
    let mut results = Vec::new();

    if !expression.is_empty() {
        for (session_id, snippet) in state.store.search_parts(&expression, limit * 3)? {
            if !seen.insert(session_id.clone()) {
                continue;
            }
            let Some(session) = kern_schema::SessionId::parse(session_id.clone())
                .and_then(|id| state.store.get_session(&id).ok().flatten())
            else {
                continue;
            };
            results.push(json!({"session": session, "snippet": snippet}));
            if results.len() >= limit as usize {
                break;
            }
        }
    }

    if results.len() < limit as usize {
        for session in state.store.search_titles(raw, limit)? {
            if !seen.insert(session.id.to_string()) {
                continue;
            }
            results.push(json!({"session": session, "snippet": "Title match"}));
            if results.len() >= limit as usize {
                break;
            }
        }
    }

    Ok(Json(Value::Array(results)))
}

fn session_id(value: &str) -> ApiResult<SessionId> {
    SessionId::parse(value).ok_or_else(|| ApiError::bad_request("invalid session id"))
}

pub async fn get_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    Ok(Json(json!(session)))
}

/// Current durable event sequence for a session. The UI opens the SSE stream
/// with `after=<seq>` so historical permission/archive events are not replayed
/// into a fresh view.
pub async fn event_cursor(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let seq = state.store.last_event_seq(id.as_str())?;
    Ok(Json(json!({ "seq": seq })))
}

/// Snapshot of live run state. Used when opening a session so a pending
/// permission or an in-flight turn is visible immediately, without replaying
/// unrelated historical events.
pub async fn session_state(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let busy = state.runs.lock().await.contains_key(id.as_str());
    let permission = {
        let pending = state.pending.lock().await;
        pending
            .iter()
            .find(|(_, request)| request.session_id == id.as_str())
            .map(|(permission_id, request)| {
                json!({
                    "id": permission_id,
                    "sessionID": request.session_id,
                    "permission": request.permission,
                    "pattern": request.pattern,
                    "title": request.title,
                })
            })
    };
    let queued = state
        .queue
        .lock()
        .await
        .get(id.as_str())
        .map(|queue| queue.len())
        .unwrap_or(0);
    let state = state
        .store
        .get_session_state(&id)?
        .unwrap_or_else(|| SessionState::idle(id.clone(), kern_schema::now_ms()));
    Ok(Json(json!({
        "busy": busy,
        "permission": permission,
        "queued": queued,
        "state": state,
    })))
}

fn publish_state_hint(state: &AppState, id: &str) {
    let _ = state.bus.publish(
        id,
        EventPayload::SessionStatus {
            session_id: SessionId(id.to_string()),
            status: "idle".into(),
        },
    );
}

/// Cross-session attention queue. States are durable; live run/permission/queue
/// information is overlaid so the inbox is correct even before the next write.
pub async fn list_inbox(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let sessions = state.store.list_sessions_filtered(
        None,
        query.limit.unwrap_or(200).min(500),
        query.archived.unwrap_or(false),
    )?;
    let pending = {
        let guard = state.pending.lock().await;
        guard
            .iter()
            .map(|(id, request)| {
                (
                    request.session_id.clone(),
                    json!({
                        "id": id,
                        "sessionID": request.session_id,
                        "permission": request.permission,
                        "pattern": request.pattern,
                        "title": request.title,
                    }),
                )
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let runs = state.runs.lock().await.clone();
    let queues = state.queue.lock().await.clone();
    let now = kern_schema::now_ms();
    // Batch the durable lookups: an inbox render must stay O(1) in queries,
    // not O(sessions × state/project/queue).
    let states = state.store.list_session_states()?;
    let projects = state
        .store
        .list_projects()?
        .into_iter()
        .map(|project| (project.id.to_string(), project))
        .collect::<std::collections::HashMap<_, _>>();
    let persisted_queue = state.store.queue_counts()?;
    let mut entries = Vec::with_capacity(sessions.len());
    for session in sessions {
        let mut state_row = states
            .get(session.id.as_str())
            .cloned()
            .unwrap_or_else(|| SessionState::idle(session.id.clone(), session.time_updated));
        if session.read_only {
            state_row.state = "read_only".into();
            state_row.attention = "none".into();
        } else if pending.contains_key(session.id.as_str()) {
            state_row.state = "needs_approval".into();
            state_row.attention = "needs_you".into();
            if state_row.since == 0 {
                state_row.since = session.time_updated;
            }
        } else if runs.contains_key(session.id.as_str())
            && !matches!(state_row.state.as_str(), "needs_approval" | "needs_answer")
        {
            state_row.state = "working".into();
            state_row.attention = "working".into();
        }
        let queued = queues
            .get(session.id.as_str())
            .map(|queue| queue.len() as u32)
            .unwrap_or_else(|| {
                persisted_queue
                    .get(session.id.as_str())
                    .copied()
                    .unwrap_or(0)
            });
        let project = projects.get(session.project_id.as_str());
        entries.push(json!({
            "session": session,
            "project": project.map(|project| json!({
                "id": project.id,
                "name": project.name,
                "worktree": project.worktree,
                "icon": project.icon,
                "iconColor": project.icon_color,
            })),
            "state": state_row,
            "pending": pending.get(session.id.as_str()),
            "queued": queued,
            "now": now,
        }));
    }
    entries.sort_by(|left, right| {
        let rank = |value: &Value| match value["state"]["state"].as_str().unwrap_or("idle") {
            "needs_approval" => 0,
            "needs_answer" => 1,
            "failed" => 2,
            "working" => 3,
            "done" => 4,
            "reviewed" => 5,
            "read_only" => 6,
            "archived" => 8,
            _ => 7,
        };
        let by_state = rank(left).cmp(&rank(right));
        if by_state != std::cmp::Ordering::Equal {
            return by_state;
        }
        let left_since = left["state"]["since"].as_i64().unwrap_or(0);
        let right_since = right["state"]["since"].as_i64().unwrap_or(0);
        match left["state"]["state"].as_str().unwrap_or("idle") {
            "needs_approval" | "needs_answer" => left_since.cmp(&right_since),
            _ => right_since.cmp(&left_since),
        }
    });
    Ok(Json(Value::Array(entries)))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReviewBody {
    #[serde(default)]
    pub turn_id: Option<String>,
}

pub async fn mark_session_read(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let now = kern_schema::now_ms();
    let mut row = state
        .store
        .get_session_state(&id)?
        .unwrap_or_else(|| SessionState::idle(id.clone(), now));
    row.unread = false;
    row.updated = now;
    state.store.upsert_session_state(&row)?;
    Ok(Json(json!(row)))
}

pub async fn mark_session_reviewed(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ReviewBody>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let now = kern_schema::now_ms();
    let mut row = state
        .store
        .get_session_state(&id)?
        .unwrap_or_else(|| SessionState::idle(id.clone(), now));
    row.state = "reviewed".into();
    row.attention = "none".into();
    row.unread = false;
    row.reviewed_at = Some(now);
    row.updated = now;
    if body.turn_id.is_some() {
        row.last_outcome = Some("reviewed".into());
    }
    state.store.upsert_session_state(&row)?;
    Ok(Json(json!(row)))
}

pub async fn dismiss_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let row = state.store.dismiss_session(&id, kern_schema::now_ms())?;
    publish_state_hint(&state, id.as_str());
    Ok(Json(json!(row)))
}

pub async fn dismiss_all_inbox(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let dismissed = state.store.dismiss_all_inbox(kern_schema::now_ms())?;
    Ok(Json(json!({ "dismissed": dismissed })))
}

fn prompt_json(prompt: &crate::QueuedPrompt) -> Value {
    json!({
        "id": prompt.id,
        "texts": prompt.texts,
        "images": prompt.images.iter().map(|image| json!({
            "mime": image.mime,
            "data": image.data,
            "name": image.name,
        })).collect::<Vec<_>>(),
        "model": prompt.model,
        "agent": prompt.agent,
        "steer": prompt.steer,
        "status": "queued",
    })
}

fn prompt_from_value(id: String, value: &Value) -> crate::QueuedPrompt {
    let texts = value
        .get("texts")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let images = value
        .get("images")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    Some(crate::PromptImage {
                        mime: item.get("mime")?.as_str()?.to_string(),
                        data: item.get("data")?.as_str()?.to_string(),
                        name: item
                            .get("name")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let model = value
        .get("model")
        .cloned()
        .and_then(|model| serde_json::from_value(model).ok());
    let agent = value
        .get("agent")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let steer = value.get("steer").and_then(Value::as_bool).unwrap_or(false);
    crate::QueuedPrompt {
        id,
        texts,
        images,
        model,
        agent,
        steer,
    }
}

pub async fn list_queue(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let entries = state.store.list_queue_entries(&id)?;
    let items = entries
        .into_iter()
        .map(|(id, value, time_created)| {
            let mut value = value;
            if let Some(object) = value.as_object_mut() {
                object.insert("id".into(), json!(id));
                object.insert("timeCreated".into(), json!(time_created));
            }
            value
        })
        .collect::<Vec<_>>();
    Ok(Json(Value::Array(items)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateQueue {
    pub text: Option<String>,
    pub texts: Option<Vec<String>>,
}

pub async fn update_queue(
    State(state): State<AppState>,
    Path((id, queue_id)): Path<(String, String)>,
    Json(body): Json<UpdateQueue>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let Some((entry_session, mut value, time_created)) = state.store.get_queue_entry(&queue_id)?
    else {
        return Err(ApiError::not_found("queue entry not found"));
    };
    if entry_session != id.as_str() {
        return Err(ApiError::not_found("queue entry not found"));
    }
    let texts = body
        .texts
        .unwrap_or_else(|| body.text.map(|text| vec![text]).unwrap_or_default())
        .into_iter()
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>();
    if texts.is_empty() {
        return Err(ApiError::bad_request("queued text cannot be empty"));
    }
    if let Some(object) = value.as_object_mut() {
        object.insert("texts".into(), json!(texts));
    }
    state
        .store
        .put_queue_entry(&queue_id, &id, &value, time_created)?;
    if let Some(queue) = state.queue.lock().await.get_mut(id.as_str()) {
        if let Some(prompt) = queue.iter_mut().find(|prompt| prompt.id == queue_id) {
            prompt.texts = texts;
        }
    }
    Ok(Json(json!({"updated": true, "entry": value})))
}

#[derive(Deserialize)]
pub struct MoveQueue {
    pub index: usize,
}

pub async fn move_queue(
    State(state): State<AppState>,
    Path((id, queue_id)): Path<(String, String)>,
    Json(body): Json<MoveQueue>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let mut entries = state.store.list_queue_entries(&id)?;
    let Some(current) = entries
        .iter()
        .position(|(entry_id, _, _)| entry_id == &queue_id)
    else {
        return Err(ApiError::not_found("queue entry not found"));
    };
    let target = body.index.min(entries.len().saturating_sub(1));
    if target != current {
        let entry = entries.remove(current);
        entries.insert(target, entry);
        let base = kern_schema::now_ms();
        for (index, (entry_id, value, _)) in entries.iter().enumerate() {
            state
                .store
                .put_queue_entry(entry_id, &id, value, base + index as i64)?;
        }
        let ids = entries
            .iter()
            .map(|(entry_id, _, _)| entry_id.clone())
            .collect::<Vec<_>>();
        if let Some(queue) = state.queue.lock().await.get_mut(id.as_str()) {
            let mut prompts = queue.drain(..).collect::<Vec<_>>();
            prompts.sort_by_key(|prompt| {
                ids.iter()
                    .position(|entry_id| entry_id == &prompt.id)
                    .unwrap_or(usize::MAX)
            });
            queue.extend(prompts);
        }
    }
    Ok(Json(json!({"moved": true, "index": target})))
}

pub async fn delete_queue(
    State(state): State<AppState>,
    Path((id, queue_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    state.store.delete_queue_entry(&queue_id)?;
    if let Some(queue) = state.queue.lock().await.get_mut(id.as_str()) {
        queue.retain(|prompt| prompt.id != queue_id);
    }
    Ok(Json(json!({"deleted": true})))
}

pub async fn resume_queue(
    State(state): State<AppState>,
    Path((id, queue_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let Some((_, value, _)) = state.store.get_queue_entry(&queue_id)? else {
        return Err(ApiError::not_found("queue entry not found"));
    };
    let prompt = prompt_from_value(queue_id.clone(), &value);
    if !prompt.texts.iter().any(|text| !text.trim().is_empty()) {
        return Err(ApiError::bad_request("queue entry is empty"));
    }
    state.store.delete_queue_entry(&queue_id)?;
    if let Some(queue) = state.queue.lock().await.get_mut(id.as_str()) {
        queue.retain(|item| item.id != queue_id);
    }
    if !start_run(state.clone(), id.clone(), prompt).await {
        return Err(ApiError::conflict("session is busy"));
    }
    Ok(Json(json!({"accepted": true})))
}

#[derive(Deserialize)]
pub struct ForkInput {
    #[serde(default)]
    pub title: Option<String>,
}

/// Creates a new session containing a copy of the source messages and parts.
/// The new session keeps the project, directory, agent and model so it can be
/// continued immediately.
async fn fork_session_at(
    state: &AppState,
    id: &SessionId,
    cutoff: Option<u64>,
    title: Option<String>,
) -> ApiResult<Session> {
    let source = state
        .store
        .get_session(id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let messages = state.store.list_messages(id)?;
    let parts = state.store.list_session_parts(id)?;
    let now = kern_schema::now_ms();
    let mut session = Session::new(source.project_id.clone(), source.directory.clone());
    session.parent_id = Some(source.id.clone());
    session.agent = source.agent.clone();
    session.model = source.model.clone();
    session.title = Some(
        title
            .or_else(|| source.title.clone())
            .map(|value| format!("{value} · branch"))
            .unwrap_or_else(|| "Branched chat".into()),
    );
    session.time_created = now;
    session.time_updated = now;
    state.store.create_session(&session)?;
    state.store.set_session_state(
        &session.id,
        "idle",
        "none",
        now,
        None,
        None,
        false,
        None,
        now,
    )?;
    for message in messages {
        if cutoff.is_some_and(|seq| message.seq > seq) {
            continue;
        }
        let mut cloned = message.clone();
        cloned.id = MessageId::new();
        cloned.session_id = session.id.clone();
        cloned.seq = state.store.next_seq(&session.id)?;
        state.store.add_message(&cloned)?;
        for part in parts.iter().filter(|part| part.message_id == message.id) {
            let mut cloned_part = part.clone();
            cloned_part.id = PartId::new();
            cloned_part.message_id = cloned.id.clone();
            cloned_part.session_id = session.id.clone();
            state.store.put_part(&cloned_part)?;
        }
    }
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::SessionUpdated {
            session: session.clone(),
        },
    );
    Ok(session)
}

pub async fn fork_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ForkInput>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let session = fork_session_at(&state, &id, None, body.title).await?;
    Ok(Json(json!(session)))
}

pub async fn branch_message(
    State(state): State<AppState>,
    Path((id, message_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let message_id = kern_schema::MessageId::parse(&message_id)
        .ok_or_else(|| ApiError::bad_request("invalid message id"))?;
    let message = state
        .store
        .list_messages(&id)?
        .into_iter()
        .find(|message| message.id == message_id)
        .ok_or_else(|| ApiError::not_found("message not found"))?;
    let session = fork_session_at(&state, &id, Some(message.seq), None).await?;
    Ok(Json(json!(session)))
}

#[derive(Deserialize)]
pub struct EditMessage {
    pub text: String,
}

async fn rerun_message(
    state: AppState,
    id: SessionId,
    message_id: kern_schema::MessageId,
    text: Option<String>,
) -> ApiResult<Json<Value>> {
    if state.runs.lock().await.contains_key(id.as_str()) {
        return Err(ApiError::conflict(
            "interrupt the current run before editing or retrying",
        ));
    }
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    if session.read_only {
        return Err(ApiError::conflict(
            "session is read-only; adopt it before editing messages",
        ));
    }
    let messages = state.store.list_messages(&id)?;
    let message = messages
        .iter()
        .find(|message| message.id == message_id)
        .ok_or_else(|| ApiError::not_found("message not found"))?;
    if message.role != Role::User {
        return Err(ApiError::bad_request("only user messages can be edited"));
    }
    let effective = match text {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(ApiError::bad_request("message cannot be empty"));
            }
            if let Some(part) = state.store.replace_message_text(&message.id, trimmed)? {
                let _ = state
                    .bus
                    .publish(id.as_str(), EventPayload::PartUpdated { part });
            }
            trimmed.to_string()
        }
        None => {
            let parts = state.store.list_parts(&message.id)?;
            let text = parts
                .iter()
                .filter_map(|part| part.data.as_text())
                .collect::<Vec<_>>()
                .join("\n");
            if text.trim().is_empty() {
                return Err(ApiError::bad_request("message has no text to retry"));
            }
            text
        }
    };
    state.store.delete_messages_after(&id, message.seq)?;
    let prompt = crate::QueuedPrompt {
        id: format!("que_{}", ulid::Ulid::new()),
        texts: vec![effective],
        images: Vec::new(),
        model: session.model.clone(),
        agent: session.agent.clone(),
        steer: false,
    };
    if !start_run_with(state.clone(), id.clone(), prompt, false).await {
        return Err(ApiError::conflict("could not start the run"));
    }
    Ok(Json(
        json!({"accepted": true, "messageId": message_id.as_str()}),
    ))
}

pub async fn edit_message(
    State(state): State<AppState>,
    Path((id, message_id)): Path<(String, String)>,
    Json(body): Json<EditMessage>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let message_id = kern_schema::MessageId::parse(&message_id)
        .ok_or_else(|| ApiError::bad_request("invalid message id"))?;
    rerun_message(state, id, message_id, Some(body.text)).await
}

pub async fn retry_message(
    State(state): State<AppState>,
    Path((id, message_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let message_id = kern_schema::MessageId::parse(&message_id)
        .ok_or_else(|| ApiError::bad_request("invalid message id"))?;
    rerun_message(state, id, message_id, None).await
}

pub async fn delete_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    state.lsp.stop_session(id.as_str()).await;
    if let Some(cancel) = state.runs.lock().await.remove(id.as_str()) {
        cancel.cancel();
    }
    state.queue.lock().await.remove(id.as_str());
    state.store.delete_session(&id)?;
    state.bus.publish(
        id.as_str(),
        EventPayload::SessionDeleted {
            session_id: id.clone(),
        },
    )?;
    Ok(Json(json!({"deleted": true})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSession {
    /// Empty / whitespace-only titles clear the title.
    pub title: Option<String>,
    /// `true` archives, `false` restores.
    pub archived: Option<bool>,
}

/// Renames and archives a session. This is the only mutation path for
/// presentation metadata; it never touches messages or run state.
pub async fn update_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateSession>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let mut session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let now = kern_schema::now_ms();
    let mut changed = false;
    if let Some(title) = body.title {
        let trimmed = title.trim();
        let value = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.chars().take(120).collect::<String>())
        };
        state
            .store
            .update_session_title(&id, value.as_deref(), now)?;
        session.title = value;
        changed = true;
    }
    if let Some(archived) = body.archived {
        let value = archived.then_some(now);
        state.store.update_session_archive(&id, value, now)?;
        session.time_archived = value;
        let mut row = state
            .store
            .get_session_state(&id)?
            .unwrap_or_else(|| SessionState::idle(id.clone(), now));
        if archived {
            row.state = "archived".into();
            row.attention = "none".into();
        } else if row.state == "archived" {
            row.state = "idle".into();
            row.attention = "none".into();
        }
        row.updated = now;
        state.store.upsert_session_state(&row)?;
        changed = true;
    }
    if changed {
        session.time_updated = now;
        state.bus.publish(
            id.as_str(),
            EventPayload::SessionUpdated {
                session: session.clone(),
            },
        )?;
    }
    Ok(Json(json!(session)))
}

/// Makes an imported OpenCode session writable. Explicit adoption only.
pub async fn adopt_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let mut session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    if session.read_only {
        session.read_only = false;
        let now = kern_schema::now_ms();
        session.time_updated = now;
        state.store.update_session(&session)?;
        state.store.set_session_state(
            &session.id,
            "idle",
            "none",
            now,
            None,
            None,
            false,
            None,
            now,
        )?;
        state.bus.publish(
            id.as_str(),
            EventPayload::SessionUpdated {
                session: session.clone(),
            },
        )?;
    }
    Ok(Json(json!(session)))
}

pub async fn list_messages(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let messages = state.store.list_messages(&id)?;
    let parts = state.store.list_session_parts(&id)?;
    // Group once instead of scanning every part for every message (O(n×m)).
    let mut by_message: std::collections::HashMap<&str, Vec<&Part>> =
        std::collections::HashMap::new();
    for part in &parts {
        by_message
            .entry(part.message_id.as_str())
            .or_default()
            .push(part);
    }
    let mut grouped: Vec<Value> = Vec::with_capacity(messages.len());
    for message in messages {
        let message_parts = by_message.remove(message.id.as_str()).unwrap_or_default();
        grouped.push(json!({"message": message, "parts": message_parts}));
    }
    Ok(Json(Value::Array(grouped)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMessage {
    #[serde(default)]
    pub parts: Vec<InputPart>,
    pub model: Option<String>,
    pub agent: Option<String>,
    /// Studio attachments selected in the composer. They are consumed by this run.
    #[serde(default)]
    pub attachment_ids: Vec<String>,
}

#[derive(Deserialize)]
pub struct InputPart {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<String>,
    pub mime: Option<String>,
    /// Base64 image payload without a data URL prefix.
    pub data: Option<String>,
    pub name: Option<String>,
}

pub async fn send_message(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<SendMessage>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    if session.read_only {
        return Err(ApiError::conflict(
            "session is read-only; adopt it before sending messages",
        ));
    }
    let mut texts: Vec<String> = body
        .parts
        .iter()
        .filter(|part| part.kind == "text")
        .filter_map(|part| part.text.clone())
        .filter(|text| !text.trim().is_empty())
        .collect();
    let images = body
        .parts
        .iter()
        .filter(|part| part.kind == "image")
        .filter_map(|part| {
            Some(crate::PromptImage {
                mime: part.mime.clone()?,
                data: part.data.clone()?,
                name: part.name.clone(),
            })
        })
        .collect::<Vec<_>>();
    if texts.is_empty() && images.is_empty() {
        return Err(ApiError::bad_request(
            "at least one text or image part is required",
        ));
    }
    if texts.is_empty() {
        texts.push("Describe the attached image.".into());
    }
    if !body.attachment_ids.is_empty() {
        if let Some(block) = state
            .studio
            .consume_attachments(id.as_str(), &body.attachment_ids)
            .await
        {
            texts[0].push_str("\n\n");
            texts[0].push_str(&block);
        }
    }
    let model = match body.model.as_deref() {
        Some(model) => Some(
            kern_schema::Config::parse_model_ref(model)
                .ok_or_else(|| ApiError::bad_request("model must be `provider/model`"))?,
        ),
        None => session.model.clone(),
    };
    let agent = body.agent.clone().or(session.agent.clone());
    let prompt = crate::QueuedPrompt {
        id: format!("que_{}", ulid::Ulid::new()),
        texts,
        images,
        model,
        agent,
        steer: false,
    };
    if state.runs.lock().await.contains_key(id.as_str()) {
        state.store.put_queue_entry(
            &prompt.id,
            &id,
            &prompt_json(&prompt),
            kern_schema::now_ms(),
        )?;
        state
            .queue
            .lock()
            .await
            .entry(id.to_string())
            .or_default()
            .push_back(prompt);
        return Ok(Json(json!({"accepted": false, "queued": true})));
    }
    if !start_run(state.clone(), id.clone(), prompt.clone()).await {
        state.store.put_queue_entry(
            &prompt.id,
            &id,
            &prompt_json(&prompt),
            kern_schema::now_ms(),
        )?;
        state
            .queue
            .lock()
            .await
            .entry(id.to_string())
            .or_default()
            .push_back(prompt);
        return Ok(Json(json!({"accepted": false, "queued": true})));
    }
    Ok(Json(json!({"accepted": true, "queued": false})))
}

/// Names a session with the free utility model, then falls back to the first
/// prompt line (already written by `persist_prompt`) if the model is unavailable.
fn schedule_title(state: AppState, session: Session, prompt: String) {
    tokio::spawn(async move {
        let model = {
            let Ok(catalog) = state.catalog.read() else {
                return;
            };
            match crate::models::free_model(&catalog) {
                Some(model) => model,
                None => return,
            }
        };
        let Ok(adapter) = state.engine.factory.build(&model) else {
            return;
        };
        let request = LlmRequest {
            provider_id: model.provider_id.clone(),
            model_id: model.model_id.clone(),
            variant: model.variant.clone(),
            system: Some(
                "Name this coding session. Output only a title: 3 to 6 English words,                  no quotes, no punctuation at the end, no explanation."
                    .into(),
            ),
            messages: vec![LlmMessage::user(prompt.chars().take(4000).collect::<String>())],
            tools: Vec::new(),
            temperature: Some(0.3),
            max_tokens: Some(40),
            reasoning: false,
            session_id: Some(session.id.to_string()),
            project_id: Some(session.project_id.to_string()),
        };
        let Ok(mut stream) = adapter
            .stream(request, tokio_util::sync::CancellationToken::new())
            .await
        else {
            return;
        };
        let mut text = String::new();
        while let Some(event) = stream.next().await {
            match event {
                Ok(LlmEvent::TextDelta { text: delta }) => text.push_str(&delta),
                Ok(LlmEvent::Finish { .. }) => break,
                Ok(_) => {}
                Err(_) => return,
            }
        }
        let title = sanitize_title(&text);
        if title.is_empty() {
            return;
        }
        let mut session = session;
        let now = kern_schema::now_ms();
        if state
            .store
            .update_session_title(&session.id, Some(&title), now)
            .is_ok()
        {
            session.title = Some(title.clone());
            session.time_updated = now;
            let _ = state.bus.publish(
                session.id.as_str(),
                EventPayload::SessionUpdated {
                    session: session.clone(),
                },
            );
            tracing::info!(session = %session.id, %title, "session title generated");
        }
    });
}

fn sanitize_title(raw: &str) -> String {
    raw.replace(['`', '"'], "")
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(|ch: char| ch == '\'' || ch == '.' || ch == ':' || ch == '-' || ch == '*')
        .chars()
        .take(60)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Spawns the next run without making `start_run`'s future recursively typed.
fn schedule_start(state: AppState, id: SessionId, prompt: crate::QueuedPrompt) {
    tokio::spawn(async move {
        if !start_run(state, id, prompt).await {
            tracing::debug!("queued run could not start");
        }
    });
}

/// Starts a run when the session is idle; returns false when it is busy.
async fn start_run(state: AppState, id: SessionId, prompt: crate::QueuedPrompt) -> bool {
    start_run_with(state, id, prompt, true).await
}

/// Starts a run. `persist` is false when the user message already exists and is
/// being re-run (edit or retry), so history is not duplicated.
pub(crate) async fn start_run_with(
    state: AppState,
    id: SessionId,
    prompt: crate::QueuedPrompt,
    persist: bool,
) -> bool {
    let cancel = tokio_util::sync::CancellationToken::new();
    {
        let mut runs = state.runs.lock().await;
        if runs.contains_key(id.as_str()) {
            return false;
        }
        runs.insert(id.to_string(), cancel.clone());
    }
    let mut session = match state.store.get_session(&id) {
        Ok(Some(session)) => session,
        Ok(None) => {
            state.runs.lock().await.remove(id.as_str());
            return false;
        }
        Err(error) => {
            tracing::error!(%error, "cannot load session for run");
            state.runs.lock().await.remove(id.as_str());
            return false;
        }
    };
    // Persist the explicit selection on the run that actually uses it. Doing
    // this here avoids overwriting counters while another run is streaming.
    let mut selection_changed = false;
    if let Some(model) = prompt.model.clone() {
        if session.model.as_ref() != Some(&model) {
            session.model = Some(model);
            selection_changed = true;
        }
    }
    if let Some(agent) = prompt.agent.clone() {
        if session.agent.as_deref() != Some(agent.as_str()) {
            session.agent = Some(agent);
            selection_changed = true;
        }
    }
    if selection_changed {
        let now = kern_schema::now_ms();
        session.time_updated = now;
        let model = session
            .model
            .as_ref()
            .and_then(|model| serde_json::to_string(model).ok());
        if state
            .store
            .update_session_selection(&id, model.as_deref(), session.agent.as_deref(), now)
            .is_ok()
        {
            let _ = state.bus.publish(
                id.as_str(),
                EventPayload::SessionUpdated {
                    session: session.clone(),
                },
            );
        }
    }
    let _ = state.store.delete_queue_entry(&prompt.id);
    let started = kern_schema::now_ms();
    let _ = state.store.set_session_state(
        &id,
        "working",
        "working",
        started,
        Some("starting"),
        None,
        false,
        None,
        started,
    );
    let needs_title = persist && session.title.is_none();
    let mut user_message = None;
    if persist {
        match persist_prompt(
            &state,
            &mut session,
            &prompt.texts,
            &prompt.images,
            &prompt.agent,
        ) {
            Ok(message) => user_message = Some(message),
            Err(error) => {
                tracing::error!(%error, "cannot persist prompt");
                state.runs.lock().await.remove(id.as_str());
                let now = kern_schema::now_ms();
                let _ = state.store.set_session_state(
                    &id,
                    "failed",
                    "needs_you",
                    now,
                    Some("could not persist prompt"),
                    Some("failed"),
                    true,
                    None,
                    now,
                );
                return false;
            }
        }
    }
    let studio_workspace = state.studio.workspace(id.as_str()).await;
    let snapshot_root = studio_workspace
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from(&session.directory));
    let store_for_snapshot = state.store.clone();
    let root_for_snapshot = snapshot_root.clone();
    let snapshot = tokio::task::spawn_blocking(move || {
        snapshot::capture(&store_for_snapshot, &root_for_snapshot)
    })
    .await
    .ok()
    .and_then(|result| match result {
        Ok(value) => value,
        Err(error) => {
            tracing::warn!(%error, "workspace snapshot unavailable");
            None
        }
    });
    if let Some(snapshot) = snapshot {
        let target = user_message.or_else(|| {
            state
                .store
                .list_messages(&id)
                .ok()?
                .into_iter()
                .rev()
                .find(|message| message.role == Role::User)
        });
        if let Some(message) = target {
            let ordinal = state
                .store
                .list_parts(&message.id)
                .map(|parts| {
                    parts
                        .iter()
                        .map(|part| part.ordinal)
                        .max()
                        .map(|value| value + 1)
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            let part = Part {
                id: PartId::new(),
                message_id: message.id.clone(),
                session_id: id.clone(),
                ordinal,
                data: PartData::Snapshot {
                    hash: snapshot.hash,
                    files: snapshot.files,
                },
                time_created: kern_schema::now_ms(),
                time_updated: kern_schema::now_ms(),
            };
            if state.store.put_part(&part).is_ok() {
                let _ = state
                    .bus
                    .publish(id.as_str(), EventPayload::PartCreated { part });
            }
        }
    }
    if needs_title {
        let title_prompt = prompt
            .texts
            .join("\n")
            .split("<studio_attachments>")
            .next()
            .unwrap_or_default()
            .to_string();
        schedule_title(state.clone(), session.clone(), title_prompt);
    }
    let acp_prompt = prompt.clone();
    let mut options = RunOptions::new(id.clone());
    options.model = prompt.model;
    options.agent = prompt.agent;
    options.cancel = cancel.clone();
    let approver: Arc<dyn Approver> = Arc::new(ServerApprover {
        pending: state.pending.clone(),
        store: state.store.clone(),
        timeout: Duration::from_secs(300),
    });
    options.approver = approver.clone();
    options.subagent = Some(Arc::new(crate::subagent::ServerSubagentRunner::new(
        state.clone(),
        approver.clone(),
    )));
    options.depth = 0;
    let mut instruction_parts = Vec::new();
    if let Ok(Some(project)) = state.store.get_project(&session.project_id) {
        if let Some(space_instructions) = project
            .instructions
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            instruction_parts.push(format!("## Space instructions\n{space_instructions}"));
        }
    }
    if let Some(repo_instructions) = read_instructions(&session.directory) {
        if !repo_instructions.trim().is_empty() {
            instruction_parts.push(repo_instructions);
        }
    }
    if let Some(workspace) = studio_workspace {
        options.workspace = Some(workspace);
    }
    if let Some(context) = state.studio.model_context(id.as_str()).await {
        instruction_parts.push(context);
    }
    let instructions = instruction_parts.join("\n\n");
    options.instructions = (!instructions.trim().is_empty()).then_some(instructions);
    options.never_ask = state
        .config
        .read()
        .map(|config| config.never_ask_permissions)
        .unwrap_or(false);

    let effective_model = options.model.clone().or_else(|| session.model.clone());
    let acp_model_id = effective_model
        .as_ref()
        .filter(|m| m.provider_id == crate::antigravity::PROVIDER_ID)
        .map(|m| m.model_id.clone());
    let acp_workspace = options
        .workspace
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from(&session.directory));

    let state_for_run = state.clone();
    let run_id = id.to_string();
    tokio::spawn(async move {
        let (failed, interrupted) = if let Some(model_id) = acp_model_id {
            match crate::antigravity::run_acp_turn(
                state_for_run.clone(),
                session,
                acp_prompt,
                approver,
                cancel,
                acp_workspace,
                model_id,
            )
            .await
            {
                Ok(interrupted) => (false, interrupted),
                Err(message) => {
                    tracing::warn!(session = %run_id, %message, "antigravity ACP run failed");
                    let _ = state_for_run.bus.publish(
                        &run_id,
                        EventPayload::SessionError {
                            session_id: SessionId(run_id.clone()),
                            name: "AntigravityError".into(),
                            message,
                        },
                    );
                    (true, false)
                }
            }
        } else {
            if let Some(credentials) = &state_for_run.credentials {
                let client = ConsoleClient::default_server();
                if let Err(error) = credentials.ensure_fresh("opencode", &client, 60_000).await {
                    tracing::warn!(%error, "could not refresh OpenCode Console credential");
                }
            }
            let result = state_for_run.engine.run(options).await;
            let failed = result.is_err();
            let interrupted = matches!(&result, Ok(outcome) if outcome.interrupted);
            if let Err(error) = &result {
                tracing::warn!(session = %run_id, %error, "agent run failed");
                let _ = state_for_run.bus.publish(
                    &run_id,
                    EventPayload::SessionError {
                        session_id: SessionId(run_id.clone()),
                        name: "AgentError".into(),
                        message: error.to_string(),
                    },
                );
            }
            (failed, interrupted)
        };
        state_for_run.runs.lock().await.remove(&run_id);
        let now = kern_schema::now_ms();
        if failed {
            let _ = state_for_run.store.set_session_state(
                &SessionId(run_id.clone()),
                "failed",
                "needs_you",
                now,
                Some("run failed"),
                Some("failed"),
                true,
                None,
                now,
            );
            publish_state_hint(&state_for_run, &run_id);
            // Keep the queue: a provider failure must not destroy queued work.
            return;
        }
        if interrupted {
            let _ = state_for_run.store.set_session_state(
                &SessionId(run_id.clone()),
                "done",
                "done",
                now,
                Some("stopped"),
                Some("stopped"),
                true,
                None,
                now,
            );
            publish_state_hint(&state_for_run, &run_id);
            // Stop pauses the queue; it does not clear or auto-start it.
            return;
        }
        let _ = state_for_run.store.set_session_state(
            &SessionId(run_id.clone()),
            "done",
            "done",
            now,
            Some("completed"),
            Some("completed"),
            true,
            None,
            now,
        );
        publish_state_hint(&state_for_run, &run_id);
        let next = {
            let mut queues = state_for_run.queue.lock().await;
            let next = queues.get_mut(&run_id).and_then(|queue| queue.pop_front());
            if queues.get(&run_id).map(VecDeque::is_empty).unwrap_or(false) {
                queues.remove(&run_id);
            }
            next
        };
        if let Some(prompt) = next {
            schedule_start(state_for_run.clone(), SessionId(run_id), prompt);
        }
    });
    true
}

pub(crate) fn persist_prompt(
    state: &AppState,
    session: &mut Session,
    texts: &[String],
    images: &[crate::PromptImage],
    agent: &Option<String>,
) -> Result<Message, kern_storage::Error> {
    if session.title.is_none() {
        let title: String = texts
            .first()
            .and_then(|text| text.lines().next())
            .unwrap_or_default()
            .chars()
            .take(64)
            .collect();
        if !title.trim().is_empty() {
            let value = title.trim().to_string();
            let now = kern_schema::now_ms();
            state
                .store
                .update_session_title(&session.id, Some(&value), now)?;
            session.title = Some(value);
            session.time_updated = now;
            let _ = state.bus.publish(
                session.id.as_str(),
                EventPayload::SessionUpdated {
                    session: session.clone(),
                },
            );
        }
    }
    let now = kern_schema::now_ms();
    let message = Message {
        id: MessageId::new(),
        session_id: session.id.clone(),
        role: Role::User,
        seq: state.store.next_seq(&session.id)?,
        time_created: now,
        time_updated: now,
        model: None,
        agent: agent.clone(),
    };
    state.store.add_message(&message)?;
    let _ = state.bus.publish(
        session.id.as_str(),
        EventPayload::MessageCreated {
            message: message.clone(),
        },
    );
    let mut ordinal = 0u32;
    for text in texts {
        let part = Part {
            id: PartId::new(),
            message_id: message.id.clone(),
            session_id: session.id.clone(),
            ordinal,
            data: PartData::Text { text: text.clone() },
            time_created: now,
            time_updated: now,
        };
        ordinal += 1;
        state.store.put_part(&part)?;
        let _ = state
            .bus
            .publish(session.id.as_str(), EventPayload::PartCreated { part });
    }
    for image in images {
        let part = Part {
            id: PartId::new(),
            message_id: message.id.clone(),
            session_id: session.id.clone(),
            ordinal,
            data: PartData::File {
                path: image.name.clone().unwrap_or_else(|| "image".into()),
                mime: Some(image.mime.clone()),
                url: Some(format!("data:{};base64,{}", image.mime, image.data)),
            },
            time_created: now,
            time_updated: now,
        };
        ordinal += 1;
        state.store.put_part(&part)?;
        let _ = state
            .bus
            .publish(session.id.as_str(), EventPayload::PartCreated { part });
    }
    Ok(message)
}

fn read_instructions(directory: &str) -> Option<String> {
    for name in ["AGENTS.md", "RCODE.md"] {
        let path = std::path::Path::new(directory).join(name);
        if let Ok(text) = std::fs::read_to_string(&path) {
            if text.len() <= 64 * 1024 {
                return Some(text);
            }
        }
    }
    None
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInput {
    pub message_id: String,
}

fn snapshot_of(
    state: &AppState,
    session: &SessionId,
    message_id: &str,
) -> ApiResult<(String, Vec<String>)> {
    let message_id = kern_schema::MessageId::parse(message_id)
        .ok_or_else(|| ApiError::bad_request("invalid message id"))?;
    let parts = state.store.list_parts(&message_id)?;
    let part = parts
        .iter()
        .find(|part| part.session_id == *session && matches!(part.data, PartData::Snapshot { .. }))
        .ok_or_else(|| ApiError::not_found("no checkpoint for this message"))?;
    match &part.data {
        PartData::Snapshot { hash, files } => Ok((hash.clone(), files.clone())),
        _ => Err(ApiError::not_found("no checkpoint for this message")),
    }
}

pub async fn snapshot_diff(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<SnapshotInput>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let (hash, _) = snapshot_of(&state, &id, &body.message_id)?;
    let root = state
        .studio
        .workspace(id.as_str())
        .await
        .unwrap_or_else(|| std::path::PathBuf::from(&session.directory));
    let store = state.store.clone();
    let diff = tokio::task::spawn_blocking(move || snapshot::diff(&store, &root, &hash))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    Ok(Json(json!(diff)))
}

pub async fn revert_snapshot(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<SnapshotInput>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    if state.runs.lock().await.contains_key(id.as_str()) {
        return Err(ApiError::conflict(
            "interrupt the current run before reverting files",
        ));
    }
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let (hash, _) = snapshot_of(&state, &id, &body.message_id)?;
    let root = state
        .studio
        .workspace(id.as_str())
        .await
        .unwrap_or_else(|| std::path::PathBuf::from(&session.directory));
    let store = state.store.clone();
    let stats = tokio::task::spawn_blocking(move || snapshot::restore(&store, &root, &hash))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    Ok(Json(
        json!({"ok": true, "restored": stats.restored, "removed": stats.removed}),
    ))
}

pub async fn interrupt(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let cancelled = state
        .runs
        .lock()
        .await
        .get(id.as_str())
        .map(|token| {
            token.cancel();
            true
        })
        .unwrap_or(false);
    let now = kern_schema::now_ms();
    let _ = state.store.set_session_state(
        &id,
        if cancelled { "done" } else { "idle" },
        if cancelled { "done" } else { "none" },
        now,
        Some("stopped"),
        Some("stopped"),
        cancelled,
        None,
        now,
    );
    Ok(Json(json!({"interrupted": cancelled})))
}

#[derive(Deserialize)]
pub struct PermissionReply {
    pub reply: String,
}

pub async fn reply_permission(
    State(state): State<AppState>,
    Path((id, permission_id)): Path<(String, String)>,
    Json(body): Json<PermissionReply>,
) -> ApiResult<Json<Value>> {
    let _ = session_id(&id)?;
    let allow = match body.reply.as_str() {
        "allow" | "allow_always" => true,
        "deny" => false,
        _ => return Err(ApiError::bad_request("reply must be allow or deny")),
    };
    let sender = state.pending.lock().await.remove(&permission_id);
    let Some(sender) = sender else {
        return Err(ApiError::not_found("no pending permission request"));
    };
    let _ = sender.sender.send(allow);
    Ok(Json(json!({"ok": true})))
}

pub async fn list_plugins(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let config = state
        .config
        .read()
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "config unavailable"))?;
    let plugins = config
        .plugins
        .iter()
        .map(|plugin| {
            json!({
                "id": plugin.id,
                "enabled": plugin.enabled,
                "runtime": plugin.runtime,
                "capabilities": plugin.capabilities,
                "manifest": plugin.manifest.as_deref().and_then(|path| std::path::Path::new(path).file_name()).and_then(|name| name.to_str()),
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(Value::Array(plugins)))
}

pub async fn list_agents(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let agents: Vec<Value> = state
        .engine
        .agents
        .list()
        .map(|agent| {
            json!({
                "name": agent.name,
                "description": agent.description,
                "mode": match agent.mode {
                    kern_core::agents::AgentMode::Primary => "primary",
                    kern_core::agents::AgentMode::Subagent => "subagent",
                },
                "steps": agent.steps,
            })
        })
        .collect();
    Ok(Json(json!(agents)))
}

pub async fn list_providers(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let catalog = state
        .catalog
        .read()
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "catalog unavailable"))?;
    // `configured` means a credential exists (keyring/vault) or one of the
    // provider's advertised environment variables is set in this process.
    // Reading credential metadata does not touch the secret backend.
    let configured: HashSet<String> = state
        .credentials
        .as_ref()
        .and_then(|credentials| credentials.list().ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|meta| meta.active)
        .map(|meta| meta.integration_id)
        .collect();
    let providers: serde_json::Map<String, Value> = catalog
        .models
        .providers
        .iter()
        .map(|(id, provider)| {
            let integration = provider
                .integration_id
                .clone()
                .unwrap_or_else(|| provider.id.clone());
            let env_ready = provider.env.iter().any(|key| {
                std::env::var(key)
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false)
            });
            let agy_ready = id == crate::antigravity::PROVIDER_ID
                && crate::antigravity::find_agy_binary().is_some();
            (
                id.clone(),
                json!({
                    "id": provider.id,
                    "name": provider.name,
                    "env": provider.env,
                    "api": provider.api,
                    "integrationId": provider.integration_id,
                    "modelCount": provider.models.len(),
                    "configured": env_ready || agy_ready || configured.contains(&integration),
                    "envReady": env_ready,
                }),
            )
        })
        .collect();
    Ok(Json(Value::Object(providers)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelQuery {
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub tool_call: Option<bool>,
}

pub async fn list_models(
    State(state): State<AppState>,
    Query(query): Query<ModelQuery>,
) -> ApiResult<Json<Value>> {
    let catalog = state
        .catalog
        .read()
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "catalog unavailable"))?;
    let needle = query
        .q
        .as_deref()
        .map(str::to_ascii_lowercase)
        .filter(|value| !value.is_empty());
    let limit = query.limit.unwrap_or(usize::MAX).clamp(1, 10_000);
    let mut models: Vec<(String, String, kern_schema::ModelInfo)> = catalog
        .flat_models()
        .into_iter()
        .filter(|(provider_id, model_id, model)| {
            if let Some(provider) = &query.provider {
                if provider_id != provider {
                    return false;
                }
            }
            if query.tool_call == Some(true) && !model.tool_call {
                return false;
            }
            if let Some(needle) = &needle {
                let haystack = format!(
                    "{provider_id} {model_id} {} {}",
                    model.name,
                    model.family.clone().unwrap_or_default()
                )
                .to_ascii_lowercase();
                if !haystack.contains(needle) {
                    return false;
                }
            }
            true
        })
        .collect();
    models.sort_by(|a, b| {
        b.2.tool_call
            .cmp(&a.2.tool_call)
            .then_with(|| (&a.0, &a.1).cmp(&(&b.0, &b.1)))
    });
    let models: Vec<Value> = models
        .into_iter()
        .take(limit)
        .map(|(provider_id, model_id, model)| {
            json!({
                "providerID": provider_id,
                "modelID": model_id,
                "name": model.name,
                "family": model.family,
                "reasoning": model.reasoning,
                "toolCall": model.tool_call,
                "attachment": model.attachment,
                "context": model.limit.context,
                "output": model.limit.output,
                "cost": model.cost,
                "variants": model.variants,
                "status": model.status,
            })
        })
        .collect();
    Ok(Json(json!(models)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomProviderInput {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub base_url: String,
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub models: Vec<String>,
}

pub async fn add_provider(
    State(state): State<AppState>,
    Json(body): Json<CustomProviderInput>,
) -> ApiResult<Json<Value>> {
    let id = body.id.trim().to_ascii_lowercase();
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(ApiError::bad_request(
            "provider id must use letters, digits, '-' or '_'",
        ));
    }
    let base_url = body.base_url.trim().trim_end_matches('/').to_string();
    if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
        return Err(ApiError::bad_request("base URL must start with http(s)://"));
    }
    if body.models.is_empty() {
        return Err(ApiError::bad_request("at least one model id is required"));
    }
    let protocol =
        kern_schema::Protocol::parse(body.protocol.as_deref().unwrap_or("chat-completions"))
            .ok_or_else(|| ApiError::bad_request("unknown protocol"))?;
    let mut provider = kern_schema::config::ProviderConfig {
        name: Some(body.name.unwrap_or_else(|| id.clone())),
        base_url: Some(base_url.clone()),
        api_key_env: Some(
            body.api_key_env
                .unwrap_or_else(|| format!("{}_API_KEY", id.to_ascii_uppercase())),
        ),
        ..Default::default()
    };
    for model_id in &body.models {
        let model_id = model_id.trim();
        if model_id.is_empty() {
            continue;
        }
        provider.models.insert(
            model_id.to_string(),
            kern_schema::ModelInfo {
                id: model_id.to_string(),
                name: model_id.to_string(),
                api: Some(kern_schema::model::ModelApi {
                    id: model_id.to_string(),
                    url: base_url.clone(),
                    protocol,
                    compatibility: None,
                }),
                ..Default::default()
            },
        );
    }

    if let Some(key) = body.api_key.filter(|value| !value.trim().is_empty()) {
        if let Some(credentials) = &state.credentials {
            let record = kern_auth::CredentialRecord {
                id: format!("{id}-{}", ulid::Ulid::new()),
                integration_id: id.clone(),
                label: format!(
                    "{} API key",
                    provider.name.clone().unwrap_or_else(|| id.clone())
                ),
                method_id: Some("key".into()),
                active: true,
                secret: kern_auth::Secret {
                    access_token: key,
                    refresh_token: None,
                    expires_at: None,
                    org_id: None,
                    org_name: None,
                    server: None,
                },
            };
            credentials
                .save(&record)
                .map_err(|error| ApiError::bad_request(error.to_string()))?;
        }
    }

    let config = {
        let mut config = state
            .config
            .write()
            .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "config unavailable"))?;
        config.providers.insert(id.clone(), provider);
        config.clone()
    };
    persist_config(&config)?;
    if let Ok(mut catalog) = state.catalog.write() {
        catalog.merge_config(&config);
    }
    Ok(Json(json!({"ok": true, "provider": id})))
}

pub async fn delete_provider(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let config = {
        let mut config = state
            .config
            .write()
            .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "config unavailable"))?;
        config.providers.remove(&id);
        config.clone()
    };
    persist_config(&config)?;
    if let Ok(mut catalog) = state.catalog.write() {
        catalog.models.providers.remove(&id);
        catalog.merge_config(&config);
    }
    Ok(Json(json!({"removed": true})))
}

pub async fn refresh_models(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let config = state
        .config
        .read()
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "config unavailable"))?
        .clone();
    crate::models::refresh_catalog(state.catalog.clone(), state.store.clone(), config).await;
    let count = state
        .catalog
        .read()
        .map(|catalog| catalog.models.providers.len())
        .unwrap_or(0);
    Ok(Json(json!({"providers": count})))
}

fn persist_config(config: &kern_schema::Config) -> ApiResult<()> {
    let paths = kern_core::Paths::discover();
    let path = paths.global_config();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| ApiError::bad_request(error.to_string()))?;
    }
    let text = serde_json::to_string_pretty(config)
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    std::fs::write(&path, text).map_err(|error| ApiError::bad_request(error.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConfig {
    #[serde(default)]
    pub never_ask_permissions: Option<bool>,
}

pub async fn update_config(
    State(state): State<AppState>,
    Json(body): Json<UpdateConfig>,
) -> ApiResult<Json<Value>> {
    let config = {
        let mut config = state
            .config
            .write()
            .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "config unavailable"))?;
        if let Some(value) = body.never_ask_permissions {
            config.never_ask_permissions = value;
        }
        config.clone()
    };
    persist_config(&config)?;
    Ok(Json(json!({
        "ok": true,
        "neverAskPermissions": config.never_ask_permissions,
    })))
}

pub async fn get_config(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let mut config = state
        .config
        .read()
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "config unavailable"))?
        .clone();
    // Never leak provider headers (which may hold tokens) to the UI.
    for provider in config.providers.values_mut() {
        provider.headers.clear();
    }
    for server in config.mcp.servers.values_mut() {
        if let kern_schema::McpServerConfig::Remote { headers, .. } = server {
            headers.clear();
        }
    }
    for plugin in &mut config.plugins {
        plugin.config = Value::Null;
    }
    Ok(Json(json!(config)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageQuery {
    #[serde(default)]
    pub days: Option<u32>,
}

#[derive(Clone)]
struct CatalogProviderMeta {
    name: String,
    integration_id: String,
    env: Vec<String>,
    model_names: HashMap<String, String>,
    model_count: usize,
}

fn resolve_provider_token(
    state: &AppState,
    integration_id: &str,
    env_vars: &[String],
) -> Option<String> {
    if let Some(creds) = &state.credentials {
        if let Ok(Some(record)) = creds.load(integration_id) {
            let tok = record.secret.access_token.trim();
            if !tok.is_empty() {
                return Some(tok.to_string());
            }
        }
    }
    for key in env_vars {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

async fn fetch_openrouter_quota(http: &reqwest::Client, token: String) -> Option<Value> {
    let key_resp = http
        .get("https://openrouter.ai/api/v1/key")
        .bearer_auth(&token)
        .send()
        .await
        .ok()?;
    if !key_resp.status().is_success() {
        return None;
    }
    let key_json: Value = key_resp.json().await.ok()?;
    let data = key_json.get("data").unwrap_or(&key_json);
    let usage = data.get("usage").and_then(Value::as_f64);
    let limit = data.get("limit").and_then(Value::as_f64);
    let limit_remaining = data.get("limit_remaining").and_then(Value::as_f64);
    let limit_reset = data
        .get("limit_reset")
        .and_then(Value::as_str)
        .map(str::to_string);
    let is_free_tier = data.get("is_free_tier").and_then(Value::as_bool);

    let mut total_credits = None;
    let mut total_usage = None;
    if limit.is_none() {
        if let Ok(cred_resp) = http
            .get("https://openrouter.ai/api/v1/credits")
            .bearer_auth(&token)
            .send()
            .await
        {
            if cred_resp.status().is_success() {
                if let Ok(cred_json) = cred_resp.json::<Value>().await {
                    let cdata = cred_json.get("data").unwrap_or(&cred_json);
                    total_credits = cdata.get("total_credits").and_then(Value::as_f64);
                    total_usage = cdata.get("total_usage").and_then(Value::as_f64);
                }
            }
        }
    }

    Some(json!({
        "kind": "openrouter",
        "usage": usage,
        "limit": limit,
        "limitRemaining": limit_remaining,
        "limitReset": limit_reset,
        "isFreeTier": is_free_tier,
        "totalCredits": total_credits,
        "totalUsage": total_usage,
    }))
}

async fn fetch_deepseek_quota(http: &reqwest::Client, token: String) -> Option<Value> {
    let resp = http
        .get("https://api.deepseek.com/user/balance")
        .bearer_auth(&token)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: Value = resp.json().await.ok()?;
    let balances: Vec<Value> = body
        .get("balance_infos")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|entry| {
                    json!({
                        "currency": entry.get("currency").and_then(Value::as_str).unwrap_or("USD"),
                        "totalBalance": entry.get("total_balance").and_then(Value::as_str).unwrap_or("0"),
                        "grantedBalance": entry.get("granted_balance").and_then(Value::as_str).unwrap_or("0"),
                        "toppedUpBalance": entry.get("topped_up_balance").and_then(Value::as_str).unwrap_or("0"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(json!({
        "kind": "deepseek",
        "isAvailable": body.get("is_available").and_then(Value::as_bool).unwrap_or(false),
        "balances": balances,
    }))
}

async fn fetch_opencode_quota(
    state: &AppState,
) -> (
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<kern_auth::GoUsage>,
    Vec<Value>,
) {
    let Some(credentials) = &state.credentials else {
        return (false, None, None, None, None, Vec::new());
    };
    let Ok(Some(record)) = credentials.load("opencode") else {
        return (false, None, None, None, None, Vec::new());
    };
    let server = record
        .secret
        .server
        .clone()
        .unwrap_or_else(|| "https://opencode.ai/console".into());
    if std::env::var_os("KERN_CATALOG_OFFLINE").is_some() {
        return (
            true,
            Some(server),
            record.secret.org_id,
            record.secret.org_name,
            None,
            Vec::new(),
        );
    }
    let client = ConsoleClient::new(server.clone());
    let Ok(Some(fresh)) = credentials.ensure_fresh("opencode", &client, 60_000).await else {
        return (false, None, None, None, None, Vec::new());
    };
    let access = fresh.secret.access_token.clone();
    let org = fresh.secret.org_id.clone();
    let org_name = fresh.secret.org_name.clone();
    let (go, budgets) = tokio::join!(
        async {
            match &org {
                Some(org) => client.go_usage(&access, org).await.ok().flatten(),
                None => None,
            }
        },
        async {
            client
                .budgets(&access, org.as_deref())
                .await
                .unwrap_or_default()
        }
    );
    (true, Some(server), org, org_name, go, budgets)
}

pub async fn usage(
    State(state): State<AppState>,
    Query(query): Query<UsageQuery>,
) -> ApiResult<Json<Value>> {
    let since_ms = query
        .days
        .filter(|&d| d > 0)
        .map(|d| kern_schema::now_ms() - i64::from(d) * 86_400_000);
    let aggregate = state.store.provider_usage(since_ms)?;

    let catalog_meta: BTreeMap<String, CatalogProviderMeta> = {
        let guard = state
            .catalog
            .read()
            .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "catalog unavailable"))?;
        guard
            .models
            .providers
            .iter()
            .map(|(id, p)| {
                let integration_id = p.integration_id.clone().unwrap_or_else(|| p.id.clone());
                let model_names = p
                    .models
                    .iter()
                    .map(|(mid, m)| (mid.clone(), m.name.clone()))
                    .collect();
                (
                    id.clone(),
                    CatalogProviderMeta {
                        name: p.name.clone(),
                        integration_id,
                        env: p.env.clone(),
                        model_names,
                        model_count: p.models.len(),
                    },
                )
            })
            .collect()
    };

    let cred_metas = state
        .credentials
        .as_ref()
        .and_then(|c| c.list().ok())
        .unwrap_or_default();
    let mut cred_by_integration: HashMap<String, kern_storage::CredentialMeta> = HashMap::new();
    for meta in cred_metas {
        if meta.active {
            cred_by_integration
                .entry(meta.integration_id.clone())
                .or_insert(meta);
        }
    }

    let agy_installed = crate::antigravity::find_agy_binary().is_some();
    let offline = std::env::var_os("KERN_CATALOG_OFFLINE").is_some();
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap_or_default();

    let openrouter_tok = if offline {
        None
    } else {
        catalog_meta
            .get("openrouter")
            .and_then(|m| resolve_provider_token(&state, &m.integration_id, &m.env))
            .or_else(|| {
                resolve_provider_token(&state, "openrouter", &["OPENROUTER_API_KEY".into()])
            })
    };
    let deepseek_tok = if offline {
        None
    } else {
        catalog_meta
            .get("deepseek")
            .and_then(|m| resolve_provider_token(&state, &m.integration_id, &m.env))
            .or_else(|| resolve_provider_token(&state, "deepseek", &["DEEPSEEK_API_KEY".into()]))
    };

    let (
        (opencode_ok, opencode_server, opencode_org, opencode_org_name, go, budgets),
        openrouter_quota,
        deepseek_quota,
    ) = tokio::join!(
        fetch_opencode_quota(&state),
        async {
            match openrouter_tok {
                Some(tok) => fetch_openrouter_quota(&http, tok).await,
                None => None,
            }
        },
        async {
            match deepseek_tok {
                Some(tok) => fetch_deepseek_quota(&http, tok).await,
                None => None,
            }
        }
    );

    let mut usage_by_provider: HashMap<String, kern_storage::ProviderUsageSummary> = aggregate
        .providers
        .iter()
        .map(|p| (p.provider_id.clone(), p.clone()))
        .collect();

    let mut candidate_ids: BTreeMap<String, ()> = BTreeMap::new();
    for id in usage_by_provider.keys() {
        candidate_ids.insert(id.clone(), ());
    }
    for (id, meta) in &catalog_meta {
        let env_var = meta.env.iter().find(|k| {
            std::env::var(k)
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false)
        });
        let has_cred = cred_by_integration.contains_key(&meta.integration_id);
        let is_agy = id == crate::antigravity::PROVIDER_ID && agy_installed;
        if has_cred || env_var.is_some() || is_agy {
            candidate_ids.insert(id.clone(), ());
        }
    }
    for integ in cred_by_integration.keys() {
        let already_mapped = catalog_meta
            .values()
            .any(|meta| meta.integration_id == *integ);
        if !already_mapped {
            candidate_ids.insert(integ.clone(), ());
        }
    }

    let mut connected_providers: usize = 0;
    let mut providers_out: Vec<(u64, u64, bool, String, Value)> = Vec::new();
    let has_opencode_go = candidate_ids.contains_key("opencode-go");

    for id in candidate_ids.keys() {
        let meta = catalog_meta.get(id);
        let integration = meta
            .map(|m| m.integration_id.as_str())
            .unwrap_or(id.as_str());
        let cred = cred_by_integration.get(integration);
        let env_hit = meta.and_then(|m| {
            m.env.iter().find(|k| {
                std::env::var(k)
                    .map(|v| !v.trim().is_empty())
                    .unwrap_or(false)
            })
        });
        let is_agy = id == crate::antigravity::PROVIDER_ID && agy_installed;
        let configured = cred.is_some() || env_hit.is_some() || is_agy;
        if configured {
            connected_providers += 1;
        }

        let (connection_method, connection_detail) = if is_agy {
            (
                "cli",
                Some(format!(
                    "agy · {} models",
                    meta.map(|m| m.model_count).unwrap_or(0)
                )),
            )
        } else if let Some(c) = cred {
            let method = match c.method_id.as_deref() {
                Some("device") => "device",
                _ => "key",
            };
            let detail = c
                .metadata
                .get("orgName")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| c.label.clone());
            (method, Some(detail))
        } else if let Some(env_name) = env_hit {
            ("env", Some(env_name.clone()))
        } else {
            ("none", None)
        };

        let local = usage_by_provider.remove(id);
        let requests = local.as_ref().map(|u| u.requests).unwrap_or(0);
        let sessions = local.as_ref().map(|u| u.sessions).unwrap_or(0);
        let cost = local.as_ref().map(|u| u.cost).unwrap_or(0.0);
        let last_used = local.as_ref().map(|u| u.last_used).filter(|&t| t > 0);
        let tokens = local.as_ref().map(|u| u.tokens).unwrap_or_default();
        let total_tokens = tokens.total();

        let models: Vec<Value> = local
            .map(|u| {
                u.models
                    .into_iter()
                    .map(|m| {
                        let m_name = meta
                            .and_then(|c| c.model_names.get(&m.model_id).cloned())
                            .unwrap_or_else(|| m.model_id.clone());
                        json!({
                            "id": m.model_id,
                            "name": m_name,
                            "requests": m.requests,
                            "cost": m.cost,
                            "tokens": m.tokens,
                            "totalTokens": m.tokens.total(),
                            "lastUsed": m.last_used,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let quota = if id == "openrouter" {
            openrouter_quota.clone()
        } else if id == "deepseek" {
            deepseek_quota.clone()
        } else if opencode_ok
            && ((has_opencode_go && id == "opencode-go") || (!has_opencode_go && id == "opencode"))
            && (go.is_some() || !budgets.is_empty())
        {
            Some(json!({
                "kind": "opencode",
                "org": {"id": opencode_org, "name": opencode_org_name},
                "go": go,
                "budgets": budgets,
            }))
        } else {
            None
        };

        let display_name = meta.map(|m| m.name.clone()).unwrap_or_else(|| id.clone());
        let has_quota = quota.is_some();

        providers_out.push((
            total_tokens,
            requests,
            has_quota || configured,
            display_name.to_lowercase(),
            json!({
                "id": id,
                "name": display_name,
                "integrationId": integration,
                "configured": configured,
                "connectionMethod": connection_method,
                "connectionDetail": connection_detail,
                "modelCount": meta.map(|m| m.model_count).unwrap_or(0),
                "requests": requests,
                "sessions": sessions,
                "cost": cost,
                "tokens": tokens,
                "totalTokens": total_tokens,
                "lastUsed": last_used,
                "models": models,
                "quota": quota,
            }),
        ));
    }

    providers_out.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.3.cmp(&b.3))
    });
    let providers_json: Vec<Value> = providers_out.into_iter().map(|entry| entry.4).collect();
    let used_providers = aggregate.providers.len();

    Ok(Json(json!({
        "connected": opencode_ok,
        "opencodeConnected": opencode_ok,
        "server": opencode_server,
        "org": {"id": opencode_org, "name": opencode_org_name},
        "go": go,
        "budgets": budgets,
        "days": query.days,
        "summary": {
            "connectedProviders": connected_providers,
            "usedProviders": used_providers,
            "totalRequests": aggregate.total_requests,
            "totalSessions": aggregate.total_sessions,
            "totalCost": aggregate.total_cost,
            "totalTokens": aggregate.total_tokens,
            "totalTokenCount": aggregate.total_tokens.total(),
        },
        "providers": providers_json,
    })))
}

pub async fn studio_start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<crate::studio::StartStudio>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let mut options = body;
    // The Kern repository previews its own built UI. Proxy its API back to
    // this server so the nested app can boot instead of showing a JSON error.
    let directory = std::path::Path::new(&session.directory);
    if directory.join("crates/kern-server").exists() && directory.join("ui/dist").exists() {
        if let Some(host) = headers
            .get(axum::http::header::HOST)
            .and_then(|value| value.to_str().ok())
        {
            options.api_origin = Some(format!("http://{host}"));
            options.api_token = Some(state.token.clone());
        }
    }
    let info = state.studio.start(&session, options).await?;
    Ok(Json(json!(info)))
}

pub async fn studio_info(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(state.studio.info(id.as_str()).await?)))
}

pub async fn studio_preview_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(state.studio.preview_status(id.as_str()).await?)))
}

pub async fn studio_stop(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    state.studio.stop(id.as_str()).await;
    Ok(Json(json!({"stopped": true})))
}

pub async fn studio_selection(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(selection): Json<kern_studio::Selection>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(
        state.studio.set_selection(id.as_str(), selection).await?
    )))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationInput {
    pub note: String,
    #[serde(default)]
    pub priority: Option<String>,
    #[serde(default)]
    pub selection: Option<kern_studio::Selection>,
}

pub async fn studio_annotation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AnnotationInput>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let annotation = state
        .studio
        .annotate(id.as_str(), body.note, body.priority, body.selection)
        .await?;
    Ok(Json(json!(annotation)))
}

pub async fn studio_annotations(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(state.studio.attachments(id.as_str()).await?)))
}

pub async fn studio_attachments(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    match state.studio.attachments(id.as_str()).await {
        Ok(attachments) => Ok(Json(json!(attachments))),
        // No Studio has been started for this session: there is nothing to
        // attach yet, which is a valid empty state rather than an error.
        Err(crate::studio::StudioError::NotFound) => Ok(Json(json!([]))),
        Err(error) => Err(error.into()),
    }
}

pub async fn studio_attach(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<crate::studio::AttachmentInput>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(
        state.studio.add_attachment(id.as_str(), body).await?
    )))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentPatch {
    pub body: String,
}

pub async fn studio_update_attachment(
    State(state): State<AppState>,
    Path((id, attachment_id)): Path<(String, String)>,
    Json(body): Json<AttachmentPatch>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let attachment = state
        .studio
        .update_attachment(id.as_str(), &attachment_id, body.body)
        .await?;
    Ok(Json(json!(attachment)))
}

pub async fn studio_delete_attachment(
    State(state): State<AppState>,
    Path((id, attachment_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let deleted = state
        .studio
        .delete_attachment(id.as_str(), &attachment_id)
        .await?;
    Ok(Json(json!({ "deleted": deleted })))
}

pub async fn studio_recrafter(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(state.studio.recrafter(id.as_str()).await?)))
}

pub async fn studio_compatibility(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let compat = kern_studio::detect_compatibility(std::path::Path::new(&session.directory));
    Ok(Json(json!(compat)))
}

/// Interactive approval: waits for the UI, defaults to deny on timeout.
pub struct ServerApprover {
    pub pending: PendingApprovals,
    pub store: Arc<kern_storage::Store>,
    pub timeout: Duration,
}

#[async_trait]
impl Approver for ServerApprover {
    async fn ask(&self, request: &ApprovalRequest) -> bool {
        let now = kern_schema::now_ms();
        let _ = self.store.set_session_state(
            &request.session_id,
            "needs_approval",
            "needs_you",
            now,
            Some("waiting for approval"),
            None,
            false,
            None,
            now,
        );
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.lock().await.insert(
            request.id.clone(),
            PendingPermission {
                session_id: request.session_id.to_string(),
                permission: request.permission.clone(),
                pattern: request.pattern.clone(),
                title: request.title.clone(),
                sender: tx,
            },
        );
        let result = tokio::time::timeout(self.timeout, rx).await;
        self.pending.lock().await.remove(&request.id);
        let now = kern_schema::now_ms();
        let _ = self.store.set_session_state(
            &request.session_id,
            "working",
            "working",
            now,
            Some("resuming after approval"),
            None,
            false,
            None,
            now,
        );
        matches!(result, Ok(Ok(true)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_short_and_unquoted() {
        assert_eq!(
            sanitize_title("\"Fix the login flow.\""),
            "Fix the login flow"
        );
        assert_eq!(sanitize_title("`Add dark mode`"), "Add dark mode");
        assert_eq!(sanitize_title(""), "");
    }

    #[test]
    fn reads_project_instructions_with_a_size_cap() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("AGENTS.md"), "use tabs").expect("write");
        assert_eq!(
            read_instructions(&dir.path().to_string_lossy()).as_deref(),
            Some("use tabs")
        );
    }
}
