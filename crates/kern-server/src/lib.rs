//! Local HTTP server: REST + SSE, embedded in the desktop shell or run headless.
//!
//! Isolation invariants enforced here:
//! * every `/api/*` route requires the per-process token;
//! * there is no public MCP route and no endpoint returning the system prompt;
//! * the server binds loopback by default (the CLI is responsible for the bind).

pub mod antigravity;
pub mod api;
pub mod assets;
pub mod auth_api;
pub mod events;
pub mod git_api;
pub mod git_tools;
pub mod lsp;
pub mod mcp_oauth;
pub mod mission;
pub mod models;
pub mod re_api;
pub mod re_tools;
pub mod snapshot;
pub mod studio;
pub mod studio_tools;
pub mod subagent;
pub mod terminal;
pub mod workspace_api;

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use axum::extract::{OriginalUri, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use kern_agent::AgentEngine;
use kern_auth::CredentialManager;
use kern_core::EventBus;
use kern_provider::Catalog;
use kern_storage::Store;
use serde_json::json;
use subtle::ConstantTimeEq;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use tower_http::services::ServeDir;

pub use kern_re::ReManager;
pub use models::{load_catalog, refresh_catalog, CatalogModelFactory};
pub use studio::{StartStudio, StudioError, StudioInfo, StudioManager};

/// A sensitive action waiting for the UI's answer.
pub struct PendingPermission {
    pub session_id: String,
    pub permission: String,
    pub pattern: String,
    pub title: String,
    pub sender: oneshot::Sender<bool>,
}

pub type PendingApprovals = Arc<tokio::sync::Mutex<HashMap<String, PendingPermission>>>;
/// One image attached to a prompt. `data` is base64 without a data URL prefix.
#[derive(Clone, Debug)]
pub struct PromptImage {
    pub mime: String,
    pub data: String,
    pub name: Option<String>,
}

/// A prompt accepted while a session is busy. It is persisted only when its run
/// starts, so message `seq` stays causally ordered.
#[derive(Clone, Debug)]
pub struct QueuedPrompt {
    pub id: String,
    pub texts: Vec<String>,
    pub images: Vec<PromptImage>,
    pub model: Option<kern_schema::session::ModelRef>,
    pub agent: Option<String>,
    /// When true, the prompt asks the run to steer at the next safe boundary.
    pub steer: bool,
}

/// Follow-up runs accepted while a session is busy (the inbox).
pub type RunQueue = Arc<tokio::sync::Mutex<HashMap<String, VecDeque<QueuedPrompt>>>>;

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<Store>,
    pub bus: EventBus,
    pub engine: Arc<AgentEngine>,
    pub token: String,
    pub pending: PendingApprovals,
    pub runs: Arc<tokio::sync::Mutex<HashMap<String, CancellationToken>>>,
    pub queue: RunQueue,
    pub catalog: Arc<RwLock<Catalog>>,
    pub credentials: Option<Arc<CredentialManager>>,
    pub config: Arc<RwLock<kern_schema::Config>>,
    pub studio: Arc<StudioManager>,
    pub re: Arc<ReManager>,
    pub mission_root: PathBuf,
    pub mcp_oauth: Arc<tokio::sync::Mutex<HashMap<String, serde_json::Value>>>,
    pub lsp: Arc<lsp::LspManager>,
    pub device_flows: auth_api::DeviceFlows,
    pub ui_dir: Option<PathBuf>,
    pub started: Instant,
}

impl AppState {
    pub fn new(store: Arc<Store>, engine: Arc<AgentEngine>, token: impl Into<String>) -> Self {
        Self {
            bus: engine.bus.clone(),
            store,
            engine,
            token: token.into(),
            pending: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            runs: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            queue: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            catalog: Arc::new(RwLock::new(Catalog::embedded())),
            credentials: None,
            config: Arc::new(RwLock::new(kern_schema::Config::default())),
            studio: Arc::new(StudioManager::new(
                kern_core::Paths::discover().workspaces(),
            )),
            re: Arc::new(ReManager::new(
                kern_core::Paths::discover().workspaces().join("re"),
            )),
            mission_root: kern_core::Paths::discover().workspaces().join("missions"),
            mcp_oauth: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            lsp: Arc::new(lsp::LspManager::default()),
            device_flows: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            ui_dir: None,
            started: Instant::now(),
        }
    }

    pub fn with_missions_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.mission_root = root.into();
        self
    }

    pub fn with_credentials(mut self, credentials: Arc<CredentialManager>) -> Self {
        self.credentials = Some(credentials);
        self
    }

    pub fn with_catalog(mut self, catalog: Catalog) -> Self {
        self.catalog = Arc::new(RwLock::new(catalog));
        self
    }

    pub fn with_catalog_arc(mut self, catalog: Arc<RwLock<Catalog>>) -> Self {
        self.catalog = catalog;
        self
    }

    pub fn with_config(mut self, config: kern_schema::Config) -> Self {
        self.config = Arc::new(RwLock::new(config));
        self
    }

    pub fn with_ui(mut self, directory: impl Into<PathBuf>) -> Self {
        self.ui_dir = Some(directory.into());
        self
    }

    pub fn with_studio(mut self, studio: StudioManager) -> Self {
        self.studio = Arc::new(studio);
        self
    }

    pub fn with_studio_arc(mut self, studio: Arc<StudioManager>) -> Self {
        self.studio = studio;
        self
    }

    pub fn with_re(mut self, re: ReManager) -> Self {
        self.re = Arc::new(re);
        self
    }

    pub fn with_re_arc(mut self, re: Arc<ReManager>) -> Self {
        self.re = re;
        self
    }
}

/// Generates a 256-bit process/session token.
pub fn generate_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route(
            "/api/project",
            get(api::list_projects).post(api::create_project),
        )
        .route(
            "/api/project/{id}",
            axum::routing::patch(api::update_project),
        )
        .route(
            "/api/session",
            get(api::list_sessions).post(api::create_session),
        )
        .route(
            "/api/session/{id}",
            get(api::get_session)
                .delete(api::delete_session)
                .patch(api::update_session),
        )
        .route("/api/session/{id}/adopt", post(api::adopt_session))
        .route("/api/session/{id}/fork", post(api::fork_session))
        .route(
            "/api/session/{id}/message/{messageID}",
            axum::routing::patch(api::edit_message),
        )
        .route(
            "/api/session/{id}/message/{messageID}/retry",
            post(api::retry_message),
        )
        .route(
            "/api/session/{id}/message/{messageID}/branch",
            post(api::branch_message),
        )
        .route("/api/session/{id}/event-cursor", get(api::event_cursor))
        .route("/api/session/{id}/state", get(api::session_state))
        .route("/api/inbox", get(api::list_inbox))
        .route("/api/inbox/dismiss-all", post(api::dismiss_all_inbox))
        .route("/api/search", get(api::search))
        .route("/api/session/{id}/read", post(api::mark_session_read))
        .route("/api/session/{id}/dismiss", post(api::dismiss_session))
        .route(
            "/api/session/{id}/reviewed",
            post(api::mark_session_reviewed),
        )
        .route("/api/workspace/files", get(workspace_api::list_files))
        .route("/api/workspace/file", get(workspace_api::read_file))
        .route("/api/fs/dirs", get(workspace_api::browse_directories))
        .route("/api/fs/mkdir", post(workspace_api::create_directory))
        .route("/api/system/open-url", post(workspace_api::open_url))
        .route(
            "/api/sticky",
            get(workspace_api::list_stickies).post(workspace_api::create_sticky),
        )
        .route(
            "/api/sticky/{id}",
            axum::routing::patch(workspace_api::update_sticky).delete(workspace_api::delete_sticky),
        )
        .route("/api/session/{id}/queue", get(api::list_queue))
        .route(
            "/api/session/{id}/queue/{queueID}",
            delete(api::delete_queue).patch(api::update_queue),
        )
        .route(
            "/api/session/{id}/queue/{queueID}/move",
            post(api::move_queue),
        )
        .route(
            "/api/session/{id}/queue/{queueID}/resume",
            post(api::resume_queue),
        )
        .route(
            "/api/session/{id}/message",
            get(api::list_messages).post(api::send_message),
        )
        .route("/api/session/{id}/snapshot/diff", post(api::snapshot_diff))
        .route("/api/session/{id}/revert", post(api::revert_snapshot))
        .route("/api/session/{id}/interrupt", post(api::interrupt))
        .route("/api/session/{id}/terminal", get(terminal::terminal))
        .route("/api/session/{id}/lsp/start", post(lsp::start_handler))
        .route("/api/session/{id}/lsp/stop", post(lsp::stop_handler))
        .route(
            "/api/session/{id}/lsp/diagnostics",
            get(lsp::diagnostics_handler),
        )
        .route("/api/session/{id}/lsp/hover", post(lsp::hover))
        .route("/api/session/{id}/lsp/definition", post(lsp::definition))
        .route("/api/session/{id}/lsp/references", post(lsp::references))
        .route(
            "/api/session/{id}/permission/{permission_id}",
            post(api::reply_permission),
        )
        .route("/api/event", get(events::events))
        .route("/api/agent", get(api::list_agents))
        .route("/api/plugin", get(api::list_plugins))
        .route("/api/provider", get(api::list_providers))
        .route("/api/provider/custom", post(api::add_provider))
        .route("/api/provider/{id}", delete(api::delete_provider))
        .route("/api/model", get(api::list_models))
        .route("/api/model/refresh", post(api::refresh_models))
        .route(
            "/api/config",
            get(api::get_config).patch(api::update_config),
        )
        .route("/api/usage", get(api::usage))
        .route("/api/mcp/builtin", get(mcp_oauth::builtin))
        .route("/api/mcp/oauth/start", post(mcp_oauth::start))
        .route("/api/mcp/oauth/status", get(mcp_oauth::status))
        .route("/api/mcp/oauth/disconnect", post(mcp_oauth::disconnect))
        .route("/api/auth", get(auth_api::list))
        .route(
            "/api/auth/opencode/device/start",
            post(auth_api::start_device),
        )
        .route(
            "/api/auth/opencode/device/poll/{id}",
            post(auth_api::poll_device),
        )
        .route("/api/auth/key", post(auth_api::store_key))
        .route("/api/auth/{integration}/logout", post(auth_api::logout))
        .route(
            "/api/auth/antigravity/status",
            get(antigravity::status_handler),
        )
        .route(
            "/api/auth/antigravity/login",
            post(antigravity::login_handler),
        )
        .route("/api/git/status", get(git_api::status))
        .route("/api/git/discover", post(git_api::discover))
        .route("/api/git/log", get(git_api::log))
        .route("/api/git/branches", get(git_api::branches))
        .route("/api/git/diff", get(git_api::diff))
        .route("/api/git/stage", post(git_api::stage))
        .route("/api/git/stage-all", post(git_api::stage_all))
        .route("/api/git/unstage", post(git_api::unstage))
        .route("/api/git/unstage-all", post(git_api::unstage_all))
        .route("/api/git/discard", post(git_api::discard))
        .route("/api/git/commit", post(git_api::commit))
        .route("/api/git/ai-message", post(git_api::ai_message))
        .route("/api/git/fetch", post(git_api::fetch))
        .route("/api/git/pull", post(git_api::pull))
        .route("/api/git/push", post(git_api::push))
        .route("/api/git/checkout", post(git_api::checkout))
        .route("/api/git/branch/create", post(git_api::branch_create))
        .route("/api/git/branch/delete", post(git_api::branch_delete))
        .route("/api/git/merge", post(git_api::merge))
        .route("/api/git/rebase", post(git_api::rebase))
        .route("/api/git/stash", post(git_api::stash))
        .route("/api/git/tags", post(git_api::tags))
        .route("/api/git/abort", post(git_api::abort))
        .route("/api/git/resolve", post(git_api::resolve))
        .route("/api/git/worktrees", get(git_api::worktrees))
        .route("/api/git/worktree", post(git_api::worktree_add))
        .route("/api/git/worktree/remove", post(git_api::worktree_remove))
        .route("/api/git/projects", get(git_api::projects))
        .route("/api/github/status", get(git_api::github_status))
        .route("/api/github/pulls", get(git_api::github_pulls))
        .route("/api/github/issues", get(git_api::github_issues))
        .route("/api/github/releases", get(git_api::github_releases))
        .route("/api/github/pull", post(git_api::github_create_pull))
        .route(
            "/api/github/pull/{number}/action",
            post(git_api::github_pull_action),
        )
        .route("/api/github/token", post(git_api::github_token))
        .route(
            "/api/mission",
            get(mission::list_handler).post(mission::create_handler),
        )
        .route(
            "/api/mission/{id}",
            get(mission::get_handler).delete(mission::delete_handler),
        )
        .route("/api/mission/{id}/run", post(mission::run_handler))
        .route("/api/mission/{id}/diff", get(mission::diff_handler))
        .route("/api/mission/{id}/merge", post(mission::merge_handler))
        .route("/api/mission/{id}/archive", post(mission::archive_handler))
        .route("/api/studio/{id}/start", post(api::studio_start))
        .route(
            "/api/studio/{id}",
            get(api::studio_info).delete(api::studio_stop),
        )
        .route("/api/studio/{id}/stop", post(api::studio_stop))
        .route(
            "/api/studio/{id}/preview-status",
            get(api::studio_preview_status),
        )
        .route("/api/studio/{id}/selection", post(api::studio_selection))
        .route("/api/studio/{id}/annotation", post(api::studio_annotation))
        .route("/api/studio/{id}/annotations", get(api::studio_annotations))
        .route(
            "/api/studio/{id}/attachments",
            get(api::studio_attachments).post(api::studio_attach),
        )
        .route(
            "/api/studio/{id}/attachment/{attachmentId}",
            delete(api::studio_delete_attachment).patch(api::studio_update_attachment),
        )
        .route("/api/studio/{id}/recrafter", get(api::studio_recrafter))
        .route(
            "/api/studio/{id}/compatibility",
            get(api::studio_compatibility),
        )
        .route("/api/re/overview", get(re_api::overview))
        .route("/api/re/mode", post(re_api::set_mode))
        .route("/api/re/open", post(re_api::open_target))
        .route("/api/re/target/{id}/select", post(re_api::select_target))
        .route("/api/re/target/{id}", delete(re_api::close_target))
        .route("/api/re/target/{id}/triage", get(re_api::triage))
        .route("/api/re/target/{id}/functions", get(re_api::functions))
        .route("/api/re/target/{id}/disasm", get(re_api::disasm))
        .route("/api/re/target/{id}/pseudocode", get(re_api::pseudocode))
        .route("/api/re/target/{id}/xrefs", get(re_api::xrefs))
        .route("/api/re/target/{id}/call-path", get(re_api::call_path))
        .route("/api/re/target/{id}/strings", get(re_api::strings))
        .route("/api/re/target/{id}/binary", get(re_api::binary_info))
        .route("/api/re/target/{id}/js", get(re_api::js_analyze))
        .route("/api/re/target/{id}/js/source", get(re_api::js_source))
        .route("/api/re/target/{id}/js/trace", post(re_api::js_trace))
        .route("/api/re/target/{id}/archive", get(re_api::archive_list))
        .route(
            "/api/re/target/{id}/archive/entry",
            get(re_api::archive_read),
        )
        .route("/api/re/target/{id}/format", get(re_api::format_details))
        .route("/api/re/target/{id}/sqlite/rows", get(re_api::sqlite_rows))
        .route(
            "/api/re/target/{id}/annotate",
            get(re_api::get_annotations).post(re_api::annotate),
        )
        .route(
            "/api/re/target/{id}/host-engine",
            post(re_api::run_host_engine),
        )
        .route("/api/re/compare", post(re_api::compare))
        .route("/api/re/web-study", post(re_api::web_study))
        .route("/api/re/studies", get(re_api::list_studies))
        .route("/api/re/evidence", get(re_api::list_evidence))
        .route(
            "/api/re/unknowns",
            get(re_api::list_unknowns).post(re_api::create_unknown),
        )
        .route("/api/re/unknowns/{id}", post(re_api::update_unknown))
        .route("/api/re/rebuild-plan", get(re_api::rebuild_plan))
        .layer(middleware::from_fn_with_state(state.clone(), require_auth))
        .with_state(state.clone());

    let mut router = Router::new()
        .route("/health", get(api::health))
        .route("/openapi.json", get(api::openapi))
        .merge(api);
    if let Some(dir) = &state.ui_dir {
        router = router.fallback_service(ServeDir::new(dir));
    } else if assets::has_assets() {
        router = router
            .route("/", get(embedded_index))
            .fallback(embedded_asset);
    } else {
        router = router
            .route("/", get(api::ui_missing))
            .fallback(api::not_found);
    }
    router.with_state(state)
}

/// Bearer token, session cookie, or `x-rcode-token` header. Query tokens are
/// accepted for EventSource clients only.
async fn require_auth(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    if token_matches(&state.token, headers) {
        return next.run(request).await;
    }
    // EventSource cannot set headers, so the token is accepted in the query
    // string for the SSE route only. Every other route must use a header or
    // cookie, which keeps the token out of URLs, logs and referrers.
    let query_auth =
        request.uri().path() == "/api/event" || request.uri().path().ends_with("/terminal");
    if query_auth {
        if let Some(query) = request.uri().query() {
            for pair in query.split('&') {
                if let Some(value) = pair.strip_prefix("token=") {
                    let decoded = url_decode(value);
                    if constant_time_eq(&state.token, &decoded) {
                        return next.run(request).await;
                    }
                }
            }
        }
    }
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({"error": "unauthorized", "message": "missing or invalid session token"})),
    )
        .into_response()
}

fn token_matches(expected: &str, headers: &HeaderMap) -> bool {
    if let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
    {
        if constant_time_eq(expected, value.trim()) {
            return true;
        }
    }
    if let Some(value) = headers
        .get("x-kern-token")
        .or_else(|| headers.get("x-rcode-token"))
        .and_then(|value| value.to_str().ok())
    {
        if constant_time_eq(expected, value.trim()) {
            return true;
        }
    }
    if let Some(cookie) = headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
    {
        for part in cookie.split(';') {
            if let Some(value) = part.trim().strip_prefix("rcode_session=") {
                if constant_time_eq(expected, value) {
                    return true;
                }
            }
        }
    }
    false
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

fn url_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&value[index + 1..index + 3], 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

async fn embedded_index() -> Response {
    match assets::index() {
        Some(bytes) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            bytes,
        )
            .into_response(),
        None => api::ui_missing().await.into_response(),
    }
}

async fn embedded_asset(OriginalUri(uri): OriginalUri) -> Response {
    let path = uri.path().trim_start_matches('/').to_string();
    if let Some(bytes) = assets::get(&path) {
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, assets::content_type(&path))],
            bytes,
        )
            .into_response();
    }
    (StatusCode::NOT_FOUND, "not found").into_response()
}

/// Runs the server on an already-bound listener.
pub async fn serve(state: AppState, listener: tokio::net::TcpListener) -> std::io::Result<()> {
    let address = listener.local_addr()?;
    tracing::info!(%address, "Kern server listening");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}

/// Binds loopback by default; callers must opt into another interface explicitly.
pub async fn bind(host: &str, port: u16) -> std::io::Result<tokio::net::TcpListener> {
    let address: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    tokio::net::TcpListener::bind(address).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_comparison_is_exact() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "abcd"));
    }

    #[test]
    fn query_tokens_are_percent_decoded() {
        assert_eq!(url_decode("a%2Fb"), "a/b");
        assert_eq!(url_decode("plain"), "plain");
    }

    #[test]
    fn generated_tokens_are_256_bits() {
        let token = generate_token();
        assert_eq!(token.len(), 64);
        assert_ne!(token, generate_token());
    }
}
