use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use rcode_agent::{ApprovalRequest, Approver, RunOptions};
use rcode_auth::ConsoleClient;
use rcode_schema::{
    EventPayload, Message, MessageId, Part, PartData, PartId, Role, Session, SessionId,
    RCODE_VERSION,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{AppState, PendingApprovals};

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

impl From<rcode_auth::credential::CredentialError> for ApiError {
    fn from(error: rcode_auth::credential::CredentialError) -> Self {
        tracing::error!(%error, "credential error");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "credential storage error",
        )
    }
}

impl From<rcode_auth::ConsoleError> for ApiError {
    fn from(error: rcode_auth::ConsoleError) -> Self {
        match error {
            rcode_auth::ConsoleError::SignedOut => {
                Self::new(StatusCode::UNAUTHORIZED, "signed out; reconnect")
            }
            rcode_auth::ConsoleError::SsoRequired { url, .. } => {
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
            crate::studio::StudioError::Studio(rcode_studio::StudioError::ConfirmationRequired) => {
                Self::conflict("merge requires explicit confirmation")
            }
            other => {
                tracing::error!(%other, "studio error");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "studio error")
            }
        }
    }
}

impl From<rcode_storage::Error> for ApiError {
    fn from(error: rcode_storage::Error) -> Self {
        match error {
            rcode_storage::Error::NotFound(_) => Self::not_found(error.to_string()),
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
        "version": RCODE_VERSION,
        "protocol": rcode_schema::PROTOCOL_VERSION,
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
        "<!doctype html><meta charset=utf-8><title>R-Code</title>\
         <style>body{background:#101112;color:#f1f1ef;font:14px ui-monospace,monospace;padding:48px}\
         h1{font-size:28px;letter-spacing:-.04em}p{color:#b7b8b6;max-width:60ch}</style>\
         <h1>R-Code</h1><p>The server is running. Build the UI with <code>cd ui && npm install && npm run build</code>, then restart with <code>--ui ui/dist</code>.</p>",
    )
}

pub async fn openapi() -> Json<Value> {
    Json(json!({
        "openapi": "3.1.0",
        "info": {"title": "R-Code local API", "version": RCODE_VERSION},
        "servers": [{"url": "/"}],
        "paths": {
            "/health": {"get": {"summary": "Health and version"}},
            "/api/project": {"get": {}, "post": {}},
            "/api/session": {"get": {}, "post": {}},
            "/api/session/{id}": {"get": {}, "delete": {}},
            "/api/session/{id}/adopt": {"post": {}},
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
        Some(directory) => PathBuf::from(directory),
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
            let id = rcode_schema::ProjectId::parse(id)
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
    session.agent = body.agent;
    if let Some(model) = body.model {
        session.model = Some(
            rcode_schema::Config::parse_model_ref(&model)
                .ok_or_else(|| ApiError::bad_request("model must be `provider/model`"))?,
        );
    }
    if let Some(parent) = body.parent_id {
        session.parent_id = Some(
            SessionId::parse(parent).ok_or_else(|| ApiError::bad_request("invalid parent id"))?,
        );
    }
    state.store.create_session(&session)?;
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
}

pub async fn list_sessions(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    let project = match query.project_id {
        Some(id) => Some(
            rcode_schema::ProjectId::parse(id)
                .ok_or_else(|| ApiError::bad_request("invalid project id"))?,
        ),
        None => None,
    };
    let sessions = state
        .store
        .list_sessions(project.as_ref(), query.limit.unwrap_or(100).min(500))?;
    Ok(Json(json!(sessions)))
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

pub async fn delete_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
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
        session.time_updated = rcode_schema::now_ms();
        state.store.update_session(&session)?;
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
    let mut grouped: Vec<Value> = Vec::with_capacity(messages.len());
    for message in messages {
        let message_parts: Vec<&Part> = parts
            .iter()
            .filter(|part| part.message_id == message.id)
            .collect();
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
}

#[derive(Deserialize)]
pub struct InputPart {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<String>,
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
    let texts: Vec<String> = body
        .parts
        .iter()
        .filter(|part| part.kind == "text")
        .filter_map(|part| part.text.clone())
        .filter(|text| !text.trim().is_empty())
        .collect();
    if texts.is_empty() {
        return Err(ApiError::bad_request("at least one text part is required"));
    }
    let model = match body.model.as_deref() {
        Some(model) => Some(
            rcode_schema::Config::parse_model_ref(model)
                .ok_or_else(|| ApiError::bad_request("model must be `provider/model`"))?,
        ),
        None => session.model.clone(),
    };
    let agent = body.agent.clone().or(session.agent.clone());
    let prompt = crate::QueuedPrompt {
        texts,
        model,
        agent,
    };
    if state.runs.lock().await.contains_key(id.as_str()) {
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
    if let Err(error) = persist_prompt(&state, &mut session, &prompt.texts, &prompt.agent) {
        tracing::error!(%error, "cannot persist prompt");
        state.runs.lock().await.remove(id.as_str());
        return false;
    }
    let mut options = RunOptions::new(id.clone());
    options.model = prompt.model;
    options.agent = prompt.agent;
    options.cancel = cancel;
    options.approver = Arc::new(ServerApprover {
        pending: state.pending.clone(),
        timeout: Duration::from_secs(300),
    });
    let mut instructions = read_instructions(&session.directory).unwrap_or_default();
    if let Some(workspace) = state.studio.workspace(id.as_str()).await {
        options.workspace = Some(workspace);
    }
    if let Some(context) = state.studio.model_context(id.as_str()).await {
        if !instructions.is_empty() {
            instructions.push_str("\n\n");
        }
        instructions.push_str(&context);
    }
    options.instructions = (!instructions.trim().is_empty()).then_some(instructions);

    let state_for_run = state.clone();
    let run_id = id.to_string();
    tokio::spawn(async move {
        if let Some(credentials) = &state_for_run.credentials {
            let client = ConsoleClient::default_server();
            if let Err(error) = credentials.ensure_fresh("opencode", &client, 60_000).await {
                tracing::warn!(%error, "could not refresh OpenCode Console credential");
            }
        }
        let result = state_for_run.engine.run(options).await;
        let failed = result.is_err();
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
        state_for_run.runs.lock().await.remove(&run_id);
        if failed {
            // Do not replay a failing prompt queue endlessly.
            state_for_run.queue.lock().await.remove(&run_id);
            return;
        }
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

fn persist_prompt(
    state: &AppState,
    session: &mut Session,
    texts: &[String],
    agent: &Option<String>,
) -> Result<(), rcode_storage::Error> {
    if session.title.is_none() {
        let title: String = texts
            .first()
            .and_then(|text| text.lines().next())
            .unwrap_or_default()
            .chars()
            .take(64)
            .collect();
        if !title.trim().is_empty() {
            session.title = Some(title.trim().to_string());
            session.time_updated = rcode_schema::now_ms();
            state.store.update_session(session)?;
            let _ = state.bus.publish(
                session.id.as_str(),
                EventPayload::SessionUpdated {
                    session: session.clone(),
                },
            );
        }
    }
    let now = rcode_schema::now_ms();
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
    for (ordinal, text) in texts.iter().enumerate() {
        let part = Part {
            id: PartId::new(),
            message_id: message.id.clone(),
            session_id: session.id.clone(),
            ordinal: ordinal as u32,
            data: PartData::Text { text: text.clone() },
            time_created: now,
            time_updated: now,
        };
        state.store.put_part(&part)?;
        let _ = state
            .bus
            .publish(session.id.as_str(), EventPayload::PartCreated { part });
    }
    Ok(())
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
    state.queue.lock().await.remove(id.as_str());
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
    let _ = sender.send(allow);
    Ok(Json(json!({"ok": true})))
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
                    rcode_core::agents::AgentMode::Primary => "primary",
                    rcode_core::agents::AgentMode::Subagent => "subagent",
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
    Ok(Json(json!(catalog.models.providers)))
}

pub async fn list_models(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let catalog = state
        .catalog
        .read()
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "catalog unavailable"))?;
    let models: Vec<Value> = catalog
        .flat_models()
        .into_iter()
        .map(|(provider_id, model_id, model)| {
            json!({
                "providerID": provider_id,
                "modelID": model_id,
                "name": model.name,
                "reasoning": model.reasoning,
                "toolCall": model.tool_call,
                "context": model.limit.context,
                "output": model.limit.output,
                "cost": model.cost,
                "variants": model.variants,
            })
        })
        .collect();
    Ok(Json(json!(models)))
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
    Ok(Json(json!(config)))
}

pub async fn usage(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let Some(credentials) = &state.credentials else {
        return Ok(Json(json!({"connected": false})));
    };
    let Some(record) = credentials.load("opencode")? else {
        return Ok(Json(json!({"connected": false})));
    };
    let server = record
        .secret
        .server
        .clone()
        .unwrap_or_else(|| "https://opencode.ai/console".into());
    let client = ConsoleClient::new(server.clone());
    let Some(record) = credentials
        .ensure_fresh("opencode", &client, 60_000)
        .await?
    else {
        return Ok(Json(json!({"connected": false})));
    };
    let access = record.secret.access_token.clone();
    let org = record.secret.org_id.clone();
    let go = match &org {
        Some(org) => client.go_usage(&access, org).await.ok().flatten(),
        None => None,
    };
    let budgets = client
        .budgets(&access, org.as_deref())
        .await
        .unwrap_or_default();
    Ok(Json(json!({
        "connected": true,
        "server": server,
        "org": {"id": org, "name": record.secret.org_name},
        "go": go,
        "budgets": budgets,
    })))
}

pub async fn studio_start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<crate::studio::StartStudio>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let info = state.studio.start(&session, body).await?;
    Ok(Json(json!(info)))
}

pub async fn studio_info(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(state.studio.info(id.as_str()).await?)))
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
    Json(selection): Json<rcode_studio::Selection>,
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
    pub selection: Option<rcode_studio::Selection>,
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
    Ok(Json(json!(state.studio.annotations(id.as_str()).await?)))
}

pub async fn studio_diff(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    Ok(Json(json!(state.studio.diff(id.as_str()).await?)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeInput {
    #[serde(default)]
    pub confirm: bool,
}

pub async fn studio_merge(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<MergeInput>,
) -> ApiResult<Json<Value>> {
    let id = session_id(&id)?;
    let changes = state.studio.merge(id.as_str(), body.confirm).await?;
    Ok(Json(json!({"merged": body.confirm, "changes": changes})))
}

/// Interactive approval: waits for the UI, defaults to deny on timeout.
pub struct ServerApprover {
    pub pending: PendingApprovals,
    pub timeout: Duration,
}

#[async_trait]
impl Approver for ServerApprover {
    async fn ask(&self, request: &ApprovalRequest) -> bool {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.lock().await.insert(request.id.clone(), tx);
        let result = tokio::time::timeout(self.timeout, rx).await;
        self.pending.lock().await.remove(&request.id);
        matches!(result, Ok(Ok(true)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
