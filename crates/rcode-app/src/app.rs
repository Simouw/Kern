//! Root view: application shell, state and keyboard model.
//!
//! The UI is a supervised control room: an attention-first inbox, a stable
//! session stage (conversation / changes / preview), a signal rail, and a
//! command palette. Data comes from the local R-Code HTTP API; the engine is
//! unchanged.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, AppContext, Context, FocusHandle, Hsla, IntoElement, Render, ScrollHandle,
    Window,
};
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::backend::dto::{self, WireEvent};
use crate::backend::Backend;
use crate::kit::editor::{Editor, EditorEvent};
use crate::persistence::UiState;
use crate::theme::{Theme, Type, FONT_SANS};
use crate::views::{self, MenuState};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Inbox,
    Sessions,
    Session,
    Git,
    Settings,
    Preview,
}

impl View {
    pub fn slug(self) -> &'static str {
        match self {
            View::Inbox => "inbox",
            View::Sessions => "sessions",
            View::Session => "session",
            View::Git => "git",
            View::Settings => "settings",
            View::Preview => "preview",
        }
    }
    pub fn from_slug(slug: &str) -> Self {
        match slug {
            "sessions" => View::Sessions,
            "session" => View::Session,
            "git" => View::Git,
            "settings" => View::Settings,
            "preview" => View::Preview,
            _ => View::Inbox,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Conversation,
    Changes,
    Preview,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    Compact,
    Standard,
    Full,
}

impl Detail {
    pub fn slug(self) -> &'static str {
        match self {
            Detail::Compact => "compact",
            Detail::Standard => "standard",
            Detail::Full => "full",
        }
    }
    pub fn from_slug(slug: &str) -> Self {
        match slug {
            "compact" => Detail::Compact,
            "full" => Detail::Full,
            _ => Detail::Standard,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Detail::Compact => "Compact",
            Detail::Standard => "Standard",
            Detail::Full => "Full",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InboxFilter {
    Needs,
    All,
    Done,
}

impl InboxFilter {
    pub fn label(self) -> &'static str {
        match self {
            InboxFilter::Needs => "Needs you",
            InboxFilter::All => "All",
            InboxFilter::Done => "Done",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsSection {
    General,
    Connection,
    Models,
    Permissions,
    Shortcuts,
    About,
}

impl SettingsSection {
    pub fn label(self) -> &'static str {
        match self {
            SettingsSection::General => "General",
            SettingsSection::Connection => "Connection",
            SettingsSection::Models => "Models",
            SettingsSection::Permissions => "Permissions",
            SettingsSection::Shortcuts => "Shortcuts",
            SettingsSection::About => "About",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            SettingsSection::General => "sliders",
            SettingsSection::Connection => "lock",
            SettingsSection::Models => "sparkle",
            SettingsSection::Permissions => "shield",
            SettingsSection::Shortcuts => "command",
            SettingsSection::About => "info",
        }
    }
    pub const ALL: [SettingsSection; 6] = [
        SettingsSection::General,
        SettingsSection::Connection,
        SettingsSection::Models,
        SettingsSection::Permissions,
        SettingsSection::Shortcuts,
        SettingsSection::About,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DialogKind {
    NewSession,
    Rename,
    Deny,
    Delete,
}

pub struct DialogState {
    pub kind: DialogKind,
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub danger: bool,
    pub input: gpui::Entity<Editor>,
    pub target: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub tone: Hsla,
    pub until: Instant,
}

#[derive(Clone, Debug)]
pub struct DeviceFlow {
    pub id: String,
    pub code: String,
    pub uri: String,
    pub connected: bool,
    pub error: Option<String>,
}

pub struct PaletteState {
    pub query: gpui::Entity<Editor>,
    pub selected: usize,
}

pub struct GitState {
    pub path: String,
    pub status: Option<dto::GitStatus>,
    pub diff: Option<dto::GitDiff>,
    pub selected: Option<String>,
    pub commits: Vec<dto::GitCommit>,
    pub branches: Vec<dto::GitBranch>,
    pub loading: bool,
    pub commit_message: gpui::Entity<Editor>,
    pub generating: bool,
}

#[derive(Clone)]
pub struct PaletteItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: &'static str,
    pub shortcut: Option<String>,
}

pub struct Root {
    pub backend: Backend,
    pub ui: UiState,
    pub focus: FocusHandle,

    // Workspace data
    pub projects: Vec<dto::Project>,
    pub sessions: Vec<dto::Session>,
    pub inbox: Vec<dto::InboxEntry>,
    pub states: HashMap<String, dto::SessionState>,
    pub models: Vec<dto::ModelInfo>,
    pub providers: Vec<dto::ProviderInfo>,
    pub agents: Vec<dto::AgentInfo>,
    pub config: serde_json::Value,
    pub usage: Option<dto::Usage>,
    pub auth: Option<serde_json::Value>,
    pub device: Option<DeviceFlow>,

    // Current session
    pub view: View,
    pub surface: Surface,
    pub detail: Detail,
    pub inbox_filter: InboxFilter,
    pub current: Option<dto::Session>,
    pub timeline: Vec<dto::TimelineItem>,
    pub queue: Vec<dto::QueueEntry>,
    pub runtime: dto::SessionRuntime,
    pub permission: Option<dto::PendingApproval>,
    pub busy: bool,
    pub loading_session: bool,
    pub error: Option<String>,
    pub model: Option<String>,
    pub agent: Option<String>,
    pub session_search: gpui::Entity<Editor>,
    pub search_query: String,
    pub composer: gpui::Entity<Editor>,
    pub palette: Option<PaletteState>,
    pub palette_text: String,
    pub menu: Option<MenuState>,
    pub dialog: Option<DialogState>,
    pub toast: Option<Toast>,
    pub git: GitState,
    pub settings_section: SettingsSection,
    pub studio: Option<dto::StudioInfo>,
    pub preview_url: Option<String>,
    pub preview_error: Option<String>,
    pub groups_open: HashSet<String>,
    pub context_open: bool,
    pub signal_open: bool,
    pub timeline_scroll: ScrollHandle,
    pub pending_refresh: bool,
    pub reload_timeline: bool,
    pub last_inbox: Instant,
    pub pending_focus: Option<FocusHandle>,
    pending_repaint: bool,
    restore_target: Option<String>,

    palette_subscription: Option<gpui::Subscription>,
    dialog_subscription: Option<gpui::Subscription>,
}

impl Root {
    pub fn new(backend: Backend, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ui = crate::persistence::load();
        let session_search = cx.new(|cx| {
            Editor::new(cx)
                .placeholder("Search sessions")
                .font_size(px(13.))
                .padding(px(6.))
                .min_height(px(30.))
        });
        let composer = cx.new(|cx| {
            Editor::new(cx)
                .multiline(true)
                .submit_on_enter(false)
                .placeholder(
                    "Ask for a change, a review, or a test. Enter sends, Shift+Enter adds a line.",
                )
                .font_size(px(14.))
                .auto_grow(px(84.), px(220.))
                .padding(px(12.))
        });
        let commit_message = cx.new(|cx| {
            Editor::new(cx)
                .multiline(true)
                .submit_on_enter(false)
                .placeholder("Commit message — describe the change")
                .font_size(px(13.))
                .auto_grow(px(64.), px(160.))
                .padding(px(10.))
        });

        let mut root = Self {
            backend,
            view: View::from_slug(&ui.view),
            surface: Surface::Conversation,
            detail: Detail::from_slug(&ui.detail),
            inbox_filter: InboxFilter::Needs,
            current: None,
            timeline: Vec::new(),
            queue: Vec::new(),
            runtime: dto::SessionRuntime::default(),
            permission: None,
            busy: false,
            loading_session: false,
            error: None,
            model: ui.model.clone(),
            agent: ui.agent.clone(),
            session_search,
            search_query: String::new(),
            composer,
            palette: None,
            palette_text: String::new(),
            menu: None,
            dialog: None,
            toast: None,
            git: GitState {
                path: String::new(),
                status: None,
                diff: None,
                selected: None,
                commits: Vec::new(),
                branches: Vec::new(),
                loading: false,
                commit_message,
                generating: false,
            },
            settings_section: SettingsSection::General,
            studio: None,
            preview_url: None,
            preview_error: None,
            groups_open: HashSet::new(),
            context_open: ui.context_open,
            signal_open: ui.signal_open,
            timeline_scroll: ScrollHandle::new(),
            pending_refresh: false,
            reload_timeline: false,
            last_inbox: Instant::now() - Duration::from_secs(10),
            pending_focus: None,
            pending_repaint: false,
            restore_target: None,
            palette_subscription: None,
            dialog_subscription: None,
            projects: Vec::new(),
            sessions: Vec::new(),
            inbox: Vec::new(),
            states: HashMap::new(),
            models: Vec::new(),
            providers: Vec::new(),
            agents: Vec::new(),
            config: serde_json::Value::Null,
            usage: None,
            auth: None,
            device: None,
            focus: cx.focus_handle(),
            ui,
        };

        let composer = root.composer.clone();
        cx.subscribe(&composer, |this, _, event, cx| match event {
            EditorEvent::Submit => this.send_message(cx),
            EditorEvent::Escape => this.dismiss(cx),
            EditorEvent::Changed(_) => cx.notify(),
        })
        .detach();

        let search = root.session_search.clone();
        cx.subscribe(&search, |this, _, event, cx| match event {
            EditorEvent::Submit => {
                if let Some(session) = this.filtered_sessions().first().cloned() {
                    this.open_session(session.id.clone(), cx);
                }
            }
            EditorEvent::Escape => this.dismiss(cx),
            EditorEvent::Changed(text) => {
                this.search_query = text.to_string();
                cx.notify();
            }
        })
        .detach();

        root.pending_focus = Some(root.focus.clone());
        if root.view == View::Session {
            // A session view without a restored session is meaningless; the
            // inbox is the product's home.
            root.view = View::Inbox;
        }
        root.restore_target = std::env::var("RCODE_OPEN_SESSION")
            .ok()
            .or_else(|| root.ui.last_session.clone())
            .filter(|id| !id.is_empty());
        root.start_event_pump(cx);
        root.boot(cx);
        root.start_ticker(cx);
        let _ = window;
        root
    }

    // ---------------------------------------------------------------- requests

    pub fn get<T, F>(&self, cx: &mut Context<Self>, path: String, apply: F)
    where
        T: DeserializeOwned + Send + 'static,
        F: FnOnce(&mut Self, T, &mut Context<Self>) + Send + 'static,
    {
        let backend = self.backend.clone();
        let worker = backend.clone();
        let rx = backend.spawn(async move { worker.get::<T>(&path).await });
        cx.spawn(async move |this, cx| match rx.await {
            Ok(Ok(value)) => {
                let _ = this.update(cx, |this, cx| apply(this, value, cx));
            }
            Ok(Err(error)) => {
                let _ = this.update(cx, |this, cx| this.report(error.to_string(), cx));
            }
            Err(_) => {}
        })
        .detach();
    }

    /// Like `get`, but transport errors are not surfaced as a toast. Used for
    /// background loads (for example, probing Git in a worktree).
    fn get_silent<T, F>(&self, cx: &mut Context<Self>, path: String, apply: F)
    where
        T: DeserializeOwned + Send + 'static,
        F: FnOnce(&mut Self, T, &mut Context<Self>) + Send + 'static,
    {
        let backend = self.backend.clone();
        let worker = backend.clone();
        let rx = backend.spawn(async move { worker.get::<T>(&path).await });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(value)) = rx.await {
                let _ = this.update(cx, |this, cx| apply(this, value, cx));
            }
        })
        .detach();
    }

    pub fn post<T, F>(
        &self,
        cx: &mut Context<Self>,
        path: String,
        body: serde_json::Value,
        apply: F,
    ) where
        T: DeserializeOwned + Send + 'static,
        F: FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + Send + 'static,
    {
        let backend = self.backend.clone();
        let worker = backend.clone();
        let rx = backend.spawn(async move {
            worker
                .post::<T>(&path, body)
                .await
                .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.await {
                let _ = this.update(cx, |this, cx| apply(this, result, cx));
            }
        })
        .detach();
    }

    fn post_quiet(&self, cx: &mut Context<Self>, path: String, body: serde_json::Value) {
        self.post::<serde_json::Value, _>(cx, path, body, |this, result, cx| {
            if let Err(error) = result {
                this.report(error, cx);
            }
        });
    }

    pub fn report(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let text = text.into();
        self.error = Some(text.clone());
        self.toast = Some(Toast {
            text,
            tone: Theme::DANGER,
            until: Instant::now() + Duration::from_secs(6),
        });
        cx.notify();
    }

    pub fn notify(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(Toast {
            text: text.into(),
            tone: Theme::SUCCESS,
            until: Instant::now() + Duration::from_secs(3),
        });
        cx.notify();
    }

    // ------------------------------------------------------------------- boot

    pub fn boot(&mut self, cx: &mut Context<Self>) {
        self.get(
            cx,
            "/api/inbox?limit=200".into(),
            |this, inbox: Vec<dto::InboxEntry>, cx| {
                this.inbox = inbox;
                this.last_inbox = Instant::now();
                cx.notify();
            },
        );
        self.get(
            cx,
            "/api/session?limit=300".into(),
            |this, sessions: Vec<dto::Session>, cx| {
                this.sessions = sessions;
                if let Some(target) = this.restore_target.take() {
                    this.open_session(target, cx);
                }
                cx.notify();
            },
        );
        self.get(
            cx,
            "/api/project".into(),
            |this, projects: Vec<dto::Project>, cx| {
                let known = this
                    .ui
                    .project_filter
                    .as_ref()
                    .map(|id| projects.iter().any(|project| &project.id == id))
                    .unwrap_or(false);
                if !known {
                    this.ui.project_filter = None;
                }
                this.projects = projects;
                cx.notify();
            },
        );
        self.get(
            cx,
            "/api/model".into(),
            |this, models: Vec<dto::ModelInfo>, cx| {
                if this.model.is_none() {
                    let preferred = models
                        .iter()
                        .find(|model| {
                            model.status.as_deref() == Some("ready")
                                && matches!(
                                    model.provider_id.as_str(),
                                    "opencode-go" | "opencode" | "opencode-zen"
                                )
                        })
                        .or_else(|| {
                            models
                                .iter()
                                .find(|model| model.status.as_deref() == Some("ready"))
                        })
                        .or_else(|| {
                            models.iter().find(|model| {
                                matches!(
                                    model.provider_id.as_str(),
                                    "opencode-go" | "opencode" | "opencode-zen"
                                )
                            })
                        })
                        .or_else(|| models.first());
                    this.model =
                        preferred.map(|model| format!("{}/{}", model.provider_id, model.model_id));
                }
                this.models = models;
                cx.notify();
            },
        );
        self.get(
            cx,
            "/api/provider".into(),
            |this, providers: serde_json::Value, cx| {
                if let Ok(map) =
                    serde_json::from_value::<HashMap<String, dto::ProviderInfo>>(providers)
                {
                    this.providers = map.into_values().collect();
                    this.providers.sort_by(|a, b| a.name.cmp(&b.name));
                }
                cx.notify();
            },
        );
        self.get(
            cx,
            "/api/agent".into(),
            |this, agents: Vec<dto::AgentInfo>, cx| {
                if this.agent.is_none() {
                    this.agent = agents
                        .iter()
                        .find(|agent| agent.mode == "primary")
                        .map(|agent| agent.name.clone());
                }
                this.agents = agents;
                cx.notify();
            },
        );
        self.get(
            cx,
            "/api/config".into(),
            |this, config: serde_json::Value, cx| {
                this.config = config;
                cx.notify();
            },
        );
        self.get(cx, "/api/usage".into(), |this, usage: dto::Usage, cx| {
            this.usage = Some(usage);
            cx.notify();
        });
        self.load_auth(cx);
    }

    fn start_ticker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let alive = this.update(cx, |this, cx| {
                if this
                    .toast
                    .as_ref()
                    .map(|toast| toast.until <= Instant::now())
                    .unwrap_or(false)
                {
                    this.toast = None;
                    cx.notify();
                }
                if this.pending_refresh {
                    this.pending_refresh = false;
                    this.refresh_inbox(cx);
                    if this.current.is_some() {
                        this.refresh_state(cx);
                    }
                }
                if this.reload_timeline {
                    this.reload_timeline = false;
                    if let Some(session) = this.current.clone() {
                        this.load_timeline(session.id, cx);
                    }
                }
            });
            if alive.is_err() {
                break;
            }
        })
        .detach();
    }

    fn start_event_pump(&mut self, cx: &mut Context<Self>) {
        let mut events = self.backend.subscribe_events();
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.recv().await {
                if this
                    .update(cx, |this, cx| this.handle_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn refresh_inbox(&mut self, cx: &mut Context<Self>) {
        if self.last_inbox.elapsed() < Duration::from_millis(200) {
            self.pending_refresh = true;
            return;
        }
        self.last_inbox = Instant::now();
        self.get(
            cx,
            "/api/inbox?limit=200".into(),
            |this, inbox: Vec<dto::InboxEntry>, cx| {
                this.inbox = inbox;
                cx.notify();
            },
        );
        self.get(
            cx,
            "/api/session?limit=300".into(),
            |this, sessions: Vec<dto::Session>, cx| {
                this.sessions = sessions;
                if let Some(target) = this.restore_target.take() {
                    this.open_session(target, cx);
                }
                cx.notify();
            },
        );
    }

    fn handle_event(&mut self, event: WireEvent, cx: &mut Context<Self>) {
        let current_id = self.current.as_ref().map(|session| session.id.clone());
        match event.kind.as_str() {
            "message.created" | "message.updated" => {
                if let Some(message) = event
                    .properties
                    .get("message")
                    .and_then(|value| serde_json::from_value::<dto::Message>(value.clone()).ok())
                {
                    if current_id.as_deref() == Some(message.session_id.as_str()) {
                        self.upsert_message(message);
                        self.scroll_to_bottom(cx);
                    }
                }
            }
            "part.created" | "part.updated" => {
                if let Some(part) = event
                    .properties
                    .get("part")
                    .and_then(|value| serde_json::from_value::<dto::Part>(value.clone()).ok())
                {
                    if current_id.as_deref() == part.session_id.as_deref() {
                        self.upsert_part(part);
                        self.scroll_to_bottom(cx);
                    }
                }
            }
            "permission.asked" => {
                if let Ok(permission) =
                    serde_json::from_value::<dto::PendingApproval>(event.properties.clone())
                {
                    if current_id.as_deref() == Some(permission.session_id.as_str()) {
                        self.permission = Some(permission);
                        self.busy = true;
                    }
                }
                self.pending_refresh = true;
                cx.notify();
            }
            "permission.replied" => {
                let replied = event
                    .properties
                    .get("id")
                    .and_then(|value| value.as_str())
                    .map(str::to_owned);
                if self.permission.as_ref().map(|p| Some(&p.id)) == Some(replied.as_ref()) {
                    self.permission = None;
                }
                self.pending_refresh = true;
                cx.notify();
            }
            "session.updated" | "session.created" | "session.deleted" | "session.idle"
            | "session.status" | "session.error" => {
                if let Some(session) = event
                    .properties
                    .get("session")
                    .and_then(|value| serde_json::from_value::<dto::Session>(value.clone()).ok())
                {
                    if current_id.as_deref() == Some(session.id.as_str()) {
                        self.model = session
                            .model
                            .as_ref()
                            .map(|model| format!("{}/{}", model.provider_id, model.model_id));
                        self.current = Some(session.clone());
                    }
                    if let Some(existing) = self.sessions.iter_mut().find(|s| s.id == session.id) {
                        *existing = session;
                    }
                }
                self.pending_refresh = true;
                self.refresh_state(cx);
                cx.notify();
            }
            _ => {}
        }
    }

    fn upsert_message(&mut self, message: dto::Message) {
        if let Some(item) = self
            .timeline
            .iter_mut()
            .find(|item| item.message.id == message.id)
        {
            item.message = message;
            return;
        }
        self.timeline.push(dto::TimelineItem {
            message,
            parts: Vec::new(),
        });
        self.timeline.sort_by_key(|item| item.message.seq);
    }

    fn upsert_part(&mut self, part: dto::Part) {
        let message_id = part.message_id.clone().unwrap_or_default();
        if !self
            .timeline
            .iter()
            .any(|item| item.message.id == message_id)
        {
            self.reload_timeline = true;
            return;
        }
        if let Some(item) = self
            .timeline
            .iter_mut()
            .find(|item| item.message.id == message_id)
        {
            if let Some(existing) = item
                .parts
                .iter_mut()
                .find(|existing| existing.id.is_some() && existing.id == part.id)
            {
                *existing = part;
            } else {
                item.parts.push(part);
            }
        }
    }

    fn scroll_to_bottom(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(60))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.timeline_scroll.scroll_to_bottom();
                this.pending_repaint = true;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn refresh_state(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        self.get(
            cx,
            format!("/api/session/{}/state", session.id),
            |this, runtime: dto::SessionRuntime, cx| {
                this.busy = runtime.busy;
                if let Some(permission) = runtime.permission.clone() {
                    this.permission = Some(permission);
                } else if let Some(permission) = this.permission.as_ref() {
                    if runtime.queued == 0 && !runtime.busy {
                        let _ = permission;
                    }
                }
                if let Some(state) = runtime.state.clone() {
                    this.states.insert(state.session_id.clone(), state);
                }
                this.runtime = runtime;
                cx.notify();
            },
        );
    }

    // ------------------------------------------------------------------ actions

    pub fn navigate(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.menu = None;
        if view == View::Git && self.git.path.is_empty() {
            if let Some(session) = self.current.as_ref() {
                self.git.path = session.directory.clone();
            } else if let Some(project) = self.projects.first() {
                self.git.path = project.worktree.clone();
            }
            self.load_git(cx);
        }
        if view == View::Preview {
            self.load_studio(cx);
        }
        crate::persistence::save(&self.persisted());
        cx.notify();
    }

    pub fn persisted(&self) -> UiState {
        let mut ui = self.ui.clone();
        ui.view = self.view.slug().into();
        ui.detail = self.detail.slug().into();
        ui.context_open = self.context_open;
        ui.signal_open = self.signal_open;
        ui.model = self.model.clone();
        ui.agent = self.agent.clone();
        ui
    }

    pub fn open_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.view = View::Session;
        self.surface = Surface::Conversation;
        self.permission = None;
        self.timeline.clear();
        self.queue.clear();
        self.groups_open.clear();
        self.loading_session = true;
        self.error = None;
        self.menu = None;
        if let Some(session) = self
            .sessions
            .iter()
            .find(|session| session.id == session_id)
        {
            self.current = Some(session.clone());
            self.git.path = session.directory.clone();
            if let Some(model) = session.model.as_ref() {
                self.model = Some(format!("{}/{}", model.provider_id, model.model_id));
            }
            if let Some(agent) = session.agent.clone() {
                self.agent = Some(agent);
            }
        }
        self.load_session(session_id.clone(), cx);
        self.load_timeline(session_id.clone(), cx);
        self.load_queue(session_id.clone(), cx);
        self.post_quiet(cx, format!("/api/session/{session_id}/read"), json!({}));
        self.get(
            cx,
            format!("/api/session/{session_id}/state"),
            |this, runtime: dto::SessionRuntime, cx| {
                this.loading_session = false;
                this.busy = runtime.busy;
                this.permission = runtime.permission.clone();
                if let Some(state) = runtime.state.clone() {
                    this.states.insert(state.session_id.clone(), state);
                }
                this.runtime = runtime;
                this.pending_focus = Some(this.composer.read(cx).focus_handle());
                cx.notify();
            },
        );
        self.ui.last_session = Some(session_id.clone());
        crate::persistence::save(&self.persisted());
        cx.notify();
    }

    fn load_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.get(
            cx,
            format!("/api/session/{session_id}"),
            |this, session: dto::Session, cx| {
                if this.current.as_ref().map(|s| s.id.as_str()) == Some(session.id.as_str()) {
                    this.current = Some(session.clone());
                }
                cx.notify();
            },
        );
    }

    pub fn load_timeline(&mut self, session_id: String, cx: &mut Context<Self>) {
        let expected = session_id.clone();
        self.get(
            cx,
            format!("/api/session/{session_id}/message"),
            move |this, timeline: Vec<dto::TimelineItem>, cx| {
                if this.current.as_ref().map(|session| session.id.as_str())
                    == Some(expected.as_str())
                {
                    this.timeline = timeline;
                    this.loading_session = false;
                    this.scroll_to_bottom(cx);
                    cx.notify();
                } else if this.current.is_none() {
                    this.current = this.sessions.iter().find(|s| s.id == expected).cloned();
                    this.timeline = timeline;
                    this.loading_session = false;
                    cx.notify();
                }
            },
        );
    }

    pub fn load_queue(&mut self, session_id: String, cx: &mut Context<Self>) {
        let expected = session_id.clone();
        self.get(
            cx,
            format!("/api/session/{session_id}/queue"),
            move |this, queue: Vec<dto::QueueEntry>, cx| {
                if this.current.as_ref().map(|s| s.id.as_str()) == Some(expected.as_str()) {
                    this.queue = queue;
                    cx.notify();
                }
            },
        );
    }

    pub fn send_message(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        let text = self.composer.read(cx).text().trim().to_string();
        if text.is_empty() {
            return;
        }
        let model = self.model.clone();
        let agent = self.agent.clone();
        self.composer.update(cx, |editor, cx| editor.clear(cx));
        let path = format!("/api/session/{}/message", session.id);
        let body = json!({
            "parts": [{ "type": "text", "text": text }],
            "model": model,
            "agent": agent,
        });
        self.post::<serde_json::Value, _>(cx, path, body, |this, result, cx| match result {
            Ok(value) => {
                let queued = value
                    .get("queued")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                this.busy = true;
                this.notify(
                    if queued {
                        "Queued for the next safe boundary"
                    } else {
                        "Sent"
                    },
                    cx,
                );
                if let Some(session) = this.current.clone() {
                    this.load_queue(session.id, cx);
                }
            }
            Err(error) => this.report(error, cx),
        });
        cx.notify();
    }

    pub fn stop_run(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        self.post::<serde_json::Value, _>(
            cx,
            format!("/api/session/{}/interrupt", session.id),
            json!({}),
            |this, result, cx| match result {
                Ok(_) => {
                    this.busy = false;
                    this.notify("Interrupted", cx);
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    pub fn reply_permission(&mut self, permission_id: String, allow: bool, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        self.post::<serde_json::Value, _>(
            cx,
            format!("/api/session/{}/permission/{permission_id}", session.id),
            json!({ "reply": if allow { "allow" } else { "deny" } }),
            move |this, result, cx| match result {
                Ok(_) => {
                    this.permission = None;
                    this.notify(if allow { "Allowed" } else { "Denied" }, cx);
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    pub fn deny_with_note(&mut self, permission_id: String, note: String, cx: &mut Context<Self>) {
        self.reply_permission(permission_id, false, cx);
        if let Some(session) = self.current.clone() {
            let body = json!({ "parts": [{ "type": "text", "text": format!("Denied. Instead: {note}") }] });
            self.post_quiet(cx, format!("/api/session/{}/message", session.id), body);
        }
    }

    pub fn delete_queue(&mut self, queue_id: String, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        let backend = self.backend.clone();
        let worker = backend.clone();
        let path = format!("/api/session/{}/queue/{}", session.id, queue_id);
        let rx = backend.spawn(async move { worker.delete::<serde_json::Value>(&path).await });
        cx.spawn(async move |this, cx| {
            let _ = rx.await;
            let _ = this.update(cx, |this, cx| this.load_queue(session.id.clone(), cx));
        })
        .detach();
    }

    pub fn resume_queue(&mut self, queue_id: String, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        self.post_quiet(
            cx,
            format!("/api/session/{}/queue/{queue_id}/resume", session.id),
            json!({}),
        );
        self.load_queue(session.id, cx);
    }

    pub fn set_model(&mut self, model: String, cx: &mut Context<Self>) {
        self.model = Some(model);
        self.menu = None;
        crate::persistence::save(&self.persisted());
        cx.notify();
    }

    pub fn set_agent(&mut self, agent: String, cx: &mut Context<Self>) {
        self.agent = Some(agent);
        self.menu = None;
        crate::persistence::save(&self.persisted());
        cx.notify();
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.palette = None;
            self.palette_subscription = None;
        } else if self.menu.is_some() {
            self.menu = None;
        } else if self.dialog.is_some() {
            self.dialog = None;
            self.dialog_subscription = None;
        }
        cx.notify();
    }

    // -------------------------------------------------------------------- git

    pub fn load_git(&mut self, cx: &mut Context<Self>) {
        if self.git.path.is_empty() {
            return;
        }
        self.git.loading = true;
        let path = self.git.path.clone();
        let encoded = urlencode(&path);
        self.get_silent(
            cx,
            format!("/api/git/status?path={encoded}"),
            |this, status: dto::GitStatus, cx| {
                this.git.loading = false;
                if let Some(root) = status.root.clone() {
                    this.git.path = root;
                }
                if this.git.selected.is_none() {
                    this.git.selected = status.files.first().map(|file| file.path.clone());
                }
                this.git.status = Some(status);
                cx.notify();
                this.load_git_diff(cx);
            },
        );
        self.get_silent(
            cx,
            format!("/api/git/log?path={encoded}&limit=40"),
            |this, commits: Vec<dto::GitCommit>, cx| {
                this.git.commits = commits;
                cx.notify();
            },
        );
        self.get_silent(
            cx,
            format!("/api/git/branches?path={encoded}"),
            |this, branches: Vec<dto::GitBranch>, cx| {
                this.git.branches = branches;
                cx.notify();
            },
        );
        cx.notify();
    }

    pub fn load_git_diff(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.git.selected.clone() else {
            return;
        };
        let path = urlencode(&self.git.path);
        let file = urlencode(&file);
        self.get_silent(
            cx,
            format!("/api/git/diff?path={path}&file={file}"),
            |this, diff: dto::GitDiff, cx| {
                this.git.diff = Some(diff);
                cx.notify();
            },
        );
    }

    pub fn git_stage(&mut self, path: String, staged: bool, cx: &mut Context<Self>) {
        let root = self.git.path.clone();
        let endpoint = if staged {
            "/api/git/unstage"
        } else {
            "/api/git/stage"
        };
        self.post::<serde_json::Value, _>(
            cx,
            endpoint.into(),
            json!({ "path": root, "files": [path] }),
            |this, result, cx| {
                if let Err(error) = result {
                    this.report(error, cx);
                } else {
                    this.load_git(cx);
                }
            },
        );
    }

    pub fn git_commit(&mut self, cx: &mut Context<Self>) {
        let message = self.git.commit_message.read(cx).text().trim().to_string();
        if message.is_empty() {
            self.report("Commit message is empty", cx);
            return;
        }
        let root = self.git.path.clone();
        self.post::<serde_json::Value, _>(
            cx,
            "/api/git/commit".into(),
            json!({ "path": root, "message": message }),
            |this, result, cx| match result {
                Ok(_) => {
                    this.git
                        .commit_message
                        .update(cx, |editor, cx| editor.clear(cx));
                    this.notify("Committed", cx);
                    this.load_git(cx);
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    pub fn git_generate_message(&mut self, cx: &mut Context<Self>) {
        let root = self.git.path.clone();
        self.git.generating = true;
        self.post::<serde_json::Value, _>(
            cx,
            "/api/git/ai-message".into(),
            json!({ "path": root }),
            |this, result, cx| {
                this.git.generating = false;
                match result {
                    Ok(value) => {
                        let message = value
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        this.git
                            .commit_message
                            .update(cx, |editor, cx| editor.set_text(message, cx));
                    }
                    Err(error) => this.report(error, cx),
                }
            },
        );
    }

    pub fn git_sync(&mut self, action: &'static str, cx: &mut Context<Self>) {
        let root = self.git.path.clone();
        self.post::<serde_json::Value, _>(
            cx,
            format!("/api/git/{action}"),
            json!({ "path": root }),
            move |this, result, cx| match result {
                Ok(_) => {
                    this.notify(format!("{action} ok"), cx);
                    this.load_git(cx);
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    pub fn set_git_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.git.path = path;
        self.git.status = None;
        self.git.selected = None;
        self.git.diff = None;
        self.load_git(cx);
    }

    // ---------------------------------------------------------------- sessions

    pub fn new_session_in(
        &mut self,
        directory: Option<String>,
        project_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let mut body = serde_json::Map::new();
        if let Some(directory) = directory {
            body.insert("directory".into(), json!(directory));
        }
        if let Some(project_id) = project_id {
            body.insert("projectId".into(), json!(project_id));
        }
        if let Some(model) = self.model.clone() {
            body.insert("model".into(), json!(model));
        }
        if let Some(agent) = self.agent.clone() {
            body.insert("agent".into(), json!(agent));
        }
        self.dialog = None;
        self.dialog_subscription = None;
        self.post::<dto::Session, _>(
            cx,
            "/api/session".into(),
            serde_json::Value::Object(body),
            |this, result, cx| match result {
                Ok(session) => {
                    this.sessions.insert(0, session.clone());
                    this.open_session(session.id, cx);
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    pub fn adopt_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.post::<dto::Session, _>(
            cx,
            format!("/api/session/{session_id}/adopt"),
            json!({}),
            |this, result, cx| match result {
                Ok(session) => {
                    this.current = Some(session.clone());
                    if let Some(existing) = this.sessions.iter_mut().find(|s| s.id == session.id) {
                        *existing = session;
                    }
                    this.notify("Session adopted", cx);
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    pub fn delete_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let worker = backend.clone();
        let target = session_id.clone();
        let rx = backend.spawn(async move {
            worker
                .delete::<serde_json::Value>(&format!("/api/session/{target}"))
                .await
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(_)) = rx.await {
                let _ = this.update(cx, |this, cx| {
                    this.sessions.retain(|session| session.id != session_id);
                    if this.current.as_ref().map(|s| s.id.as_str()) == Some(session_id.as_str()) {
                        this.current = None;
                        this.view = View::Inbox;
                        this.ui.last_session = None;
                        crate::persistence::save(&this.persisted());
                    }
                    this.refresh_inbox(cx);
                    cx.notify();
                });
            }
        })
        .detach();
        self.dialog = None;
        self.dialog_subscription = None;
    }

    pub fn rename_session(&mut self, session_id: String, title: String, cx: &mut Context<Self>) {
        self.dialog = None;
        self.dialog_subscription = None;
        let backend = self.backend.clone();
        let worker = backend.clone();
        let target = session_id.clone();
        let rx = backend.spawn(async move {
            worker
                .patch::<dto::Session>(&format!("/api/session/{target}"), json!({ "title": title }))
                .await
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(session)) = rx.await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(existing) = this.sessions.iter_mut().find(|s| s.id == session.id) {
                        *existing = session.clone();
                    }
                    if let Some(current) = this.current.as_mut() {
                        if current.id == session.id {
                            *current = session.clone();
                        }
                    }
                    this.notify("Renamed", cx);
                });
            }
        })
        .detach();
    }

    pub fn filtered_sessions(&self) -> Vec<dto::Session> {
        let query = self.search_query.to_lowercase();
        let mut sessions: Vec<dto::Session> = self
            .sessions
            .iter()
            .filter(|session| {
                let matches_project = self
                    .ui
                    .project_filter
                    .as_ref()
                    .map(|project| *project == session.project_id)
                    .unwrap_or(true);
                let matches_query = query.is_empty()
                    || session.label().to_lowercase().contains(&query)
                    || session.directory.to_lowercase().contains(&query);
                matches_project && matches_query
            })
            .cloned()
            .collect();
        sessions.sort_by_key(|session| -session.time_updated);
        sessions
    }

    pub fn inbox_groups(
        &self,
    ) -> (
        Vec<dto::InboxEntry>,
        Vec<dto::InboxEntry>,
        Vec<dto::InboxEntry>,
    ) {
        let mut needs = Vec::new();
        let mut working = Vec::new();
        let mut done = Vec::new();
        for entry in &self.inbox {
            match entry.state.attention.as_str() {
                "needs_you" => needs.push(entry.clone()),
                "working" => working.push(entry.clone()),
                _ => done.push(entry.clone()),
            }
        }
        needs.sort_by_key(|entry| -entry.state.updated);
        working.sort_by_key(|entry| -entry.state.updated);
        done.sort_by_key(|entry| -entry.state.updated);
        (needs, working, done)
    }

    pub fn project_name(&self, id: &str) -> String {
        self.projects
            .iter()
            .find(|project| project.id == id)
            .map(|project| project.label().to_string())
            .unwrap_or_else(|| id.to_string())
    }

    // ------------------------------------------------------------------ studio

    pub fn load_studio(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        self.get(
            cx,
            format!("/api/studio/{}", session.id),
            |this, info: dto::StudioInfo, cx| {
                this.preview_url = info.preview_url.clone();
                this.studio = Some(info);
                cx.notify();
            },
        );
    }

    pub fn studio_start(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        self.preview_error = None;
        self.post::<serde_json::Value, _>(
            cx,
            format!("/api/studio/{}/start", session.id),
            json!({}),
            |this, result, cx| match result {
                Ok(_) => {
                    this.notify("Preview starting", cx);
                    this.load_studio(cx);
                }
                Err(error) => {
                    this.preview_error = Some(error.clone());
                    this.report(error, cx);
                }
            },
        );
    }

    pub fn studio_stop(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.current.clone() else {
            return;
        };
        self.post_quiet(cx, format!("/api/studio/{}/stop", session.id), json!({}));
        self.studio = None;
        self.preview_url = None;
        cx.notify();
    }

    pub fn open_preview_external(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.preview_url.clone() {
            if let Err(error) = open::that(&url) {
                self.report(format!("Could not open browser: {error}"), cx);
            }
        } else {
            self.report("No preview URL yet — start the preview first", cx);
        }
    }

    // ---------------------------------------------------------------- auth

    pub fn load_auth(&mut self, cx: &mut Context<Self>) {
        self.get(
            cx,
            "/api/auth".into(),
            |this, auth: serde_json::Value, cx| {
                this.auth = Some(auth);
                cx.notify();
            },
        );
    }

    pub fn start_device_login(&mut self, cx: &mut Context<Self>) {
        self.post::<serde_json::Value, _>(
            cx,
            "/api/auth/opencode/device/start".into(),
            json!({}),
            |this, result, cx| match result {
                Ok(value) => {
                    let id = value
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let code = value
                        .get("userCode")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let uri = value
                        .get("verificationUri")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    this.device = Some(DeviceFlow {
                        id,
                        code,
                        uri,
                        connected: false,
                        error: None,
                    });
                    cx.notify();
                    this.poll_device_login(cx);
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    fn poll_device_login(&mut self, cx: &mut Context<Self>) {
        let Some(device) = self.device.clone() else {
            return;
        };
        let backend = self.backend.clone();
        let path = format!("/api/auth/opencode/device/poll/{}", device.id);
        cx.spawn(async move |this, cx| {
            for _ in 0..150 {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let rx = backend.spawn({
                    let backend = backend.clone();
                    let path = path.clone();
                    async move { backend.post::<serde_json::Value>(&path, json!({})).await }
                });
                let Ok(result) = rx.await else { break };
                let result = result.map_err(|error| error.to_string());
                match result {
                    Ok(value) => {
                        let status = value
                            .get("status")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        if status == "connected" {
                            let label = value
                                .get("label")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Connected")
                                .to_string();
                            let _ = this.update(cx, |this, cx| {
                                if let Some(device) = this.device.as_mut() {
                                    device.connected = true;
                                }
                                this.notify(format!("{label} connected"), cx);
                                this.load_auth(cx);
                                this.load_models(cx);
                            });
                            return;
                        }
                    }
                    Err(error) => {
                        let _ = this.update(cx, |this, cx| {
                            if let Some(device) = this.device.as_mut() {
                                device.error = Some(error.clone());
                            }
                            this.report(error, cx);
                        });
                        return;
                    }
                }
            }
        })
        .detach();
    }

    pub fn logout_provider(&mut self, integration: &'static str, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let worker = backend.clone();
        let rx = backend.spawn(async move {
            worker
                .post::<serde_json::Value>(&format!("/api/auth/{integration}/logout"), json!({}))
                .await
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(_)) = rx.await {
                let _ = this.update(cx, |this, cx| {
                    this.notify("Logged out", cx);
                    this.load_auth(cx);
                });
            }
        })
        .detach();
    }

    pub fn load_models(&mut self, cx: &mut Context<Self>) {
        self.get(
            cx,
            "/api/model".into(),
            |this, models: Vec<dto::ModelInfo>, cx| {
                this.models = models;
                cx.notify();
            },
        );
    }

    /// Insert a suggested prompt into the composer and focus it.
    pub fn insert_prompt(&mut self, text: &str, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |editor, cx| editor.set_text(text.to_string(), cx));
        self.pending_focus = Some(self.composer.read(cx).focus_handle());
        cx.notify();
    }

    // ---------------------------------------------------------------- settings

    pub fn set_never_ask(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.post::<serde_json::Value, _>(
            cx,
            "/api/config".into(),
            json!({ "neverAskPermissions": enabled }),
            move |this, result, cx| match result {
                Ok(_) => {
                    this.config = json!({ "neverAskPermissions": enabled });
                    this.notify(
                        if enabled {
                            "Approvals are now automatic"
                        } else {
                            "Approvals restored"
                        },
                        cx,
                    );
                }
                Err(error) => this.report(error, cx),
            },
        );
    }

    pub fn never_ask(&self) -> bool {
        self.config
            .get("neverAskPermissions")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }

    // ------------------------------------------------------------------ palette

    pub fn open_palette(&mut self, cx: &mut Context<Self>) {
        let query = cx.new(|cx| {
            Editor::new(cx)
                .placeholder("Type a command or session name…")
                .font_size(px(15.))
                .padding(px(10.))
                .min_height(px(44.))
        });
        self.palette_subscription = Some(cx.subscribe(&query, |this, _, event, cx| match event {
            EditorEvent::Submit => {
                let selected = this.palette_selected();
                let items = this.palette_items();
                if let Some(item) = items.get(selected) {
                    let action = item.id.clone();
                    this.run_palette(action, cx);
                }
            }
            EditorEvent::Escape => this.dismiss(cx),
            EditorEvent::Changed(text) => {
                this.palette_text = text.to_string();
                if let Some(palette) = this.palette.as_mut() {
                    palette.selected = 0;
                }
                cx.notify();
            }
        }));
        self.palette_text.clear();
        self.palette = Some(PaletteState {
            query: query.clone(),
            selected: 0,
        });
        self.pending_focus = Some(query.read(cx).focus_handle());
        cx.notify();
    }

    pub fn palette_items(&self) -> Vec<PaletteItem> {
        let query = self.palette_text.to_lowercase();
        let mut items: Vec<PaletteItem> = Vec::new();
        let mut push = |id: String,
                        title: String,
                        subtitle: String,
                        icon: &'static str,
                        shortcut: Option<&str>| {
            if query.is_empty()
                || title.to_lowercase().contains(&query)
                || subtitle.to_lowercase().contains(&query)
            {
                items.push(PaletteItem {
                    id,
                    title,
                    subtitle,
                    icon,
                    shortcut: shortcut.map(str::to_owned),
                });
            }
        };
        push(
            "nav.inbox".into(),
            "Go to Inbox".into(),
            "Attention queue".into(),
            "inbox",
            Some("1"),
        );
        push(
            "nav.sessions".into(),
            "Go to Sessions".into(),
            "All sessions".into(),
            "chat",
            Some("2"),
        );
        push(
            "nav.git".into(),
            "Go to Git".into(),
            "Status, diff, commit".into(),
            "branch",
            Some("3"),
        );
        push(
            "nav.settings".into(),
            "Go to Settings".into(),
            "Connection, models, permissions".into(),
            "settings",
            Some("4"),
        );
        push(
            "nav.preview".into(),
            "Go to Preview".into(),
            "Studio preview and browser boundary".into(),
            "eye",
            Some("5"),
        );
        push(
            "session.new".into(),
            "New session".into(),
            "Start an agent session".into(),
            "plus",
            Some("N"),
        );
        push(
            "session.stop".into(),
            "Stop the current run".into(),
            "Interrupt the agent".into(),
            "stop",
            Some("."),
        );
        push(
            "panel.context".into(),
            "Toggle session list".into(),
            "Show or hide the context panel".into(),
            "panel-left",
            Some("B"),
        );
        push(
            "panel.signal".into(),
            "Toggle signal rail".into(),
            "Status, context and queue".into(),
            "panel-right",
            Some("J"),
        );
        push(
            "detail.compact".into(),
            "Timeline detail: Compact".into(),
            "Activity collapsed".into(),
            "list",
            None,
        );
        push(
            "detail.standard".into(),
            "Timeline detail: Standard".into(),
            "Activity summarised".into(),
            "list",
            None,
        );
        push(
            "detail.full".into(),
            "Timeline detail: Full".into(),
            "Every tool expanded".into(),
            "list",
            None,
        );
        push(
            "models.refresh".into(),
            "Refresh model catalog".into(),
            "Reload providers and models".into(),
            "refresh",
            None,
        );
        for model in &self.models {
            push(
                format!("model.{}/{}", model.provider_id, model.model_id),
                format!("Model · {}", model.label()),
                format!(
                    "{} · {}",
                    views::format::provider_label(&model.provider_id),
                    model.model_id
                ),
                "sparkle",
                None,
            );
        }
        for session in self.sessions.iter().take(60) {
            push(
                format!("session.{}", session.id),
                session.label().to_string(),
                format!(
                    "Open session · {}",
                    views::format::age(session.time_updated)
                ),
                "chat",
                None,
            );
        }
        items
    }

    pub fn palette_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.palette_items().len();
        if count == 0 {
            return;
        }
        if let Some(palette) = self.palette.as_mut() {
            let next = (palette.selected as isize + delta).rem_euclid(count as isize) as usize;
            palette.selected = next;
        }
        cx.notify();
    }

    pub fn run_palette(&mut self, item_id: String, cx: &mut Context<Self>) {
        self.palette = None;
        self.palette_subscription = None;
        if let Some(model) = item_id.strip_prefix("model.") {
            self.set_model(model.to_string(), cx);
            return;
        }
        if let Some(session_id) = item_id.strip_prefix("session.") {
            self.open_session(session_id.to_string(), cx);
            return;
        }
        match item_id.as_str() {
            "nav.inbox" => self.navigate(View::Inbox, cx),
            "nav.sessions" => self.navigate(View::Sessions, cx),
            "nav.git" => self.navigate(View::Git, cx),
            "nav.settings" => self.navigate(View::Settings, cx),
            "nav.preview" => self.navigate(View::Preview, cx),
            "session.new" => self.open_new_session_dialog(cx),
            "session.stop" => self.stop_run(cx),
            "panel.context" => {
                self.context_open = !self.context_open;
                crate::persistence::save(&self.persisted());
                cx.notify();
            }
            "panel.signal" => {
                self.signal_open = !self.signal_open;
                crate::persistence::save(&self.persisted());
                cx.notify();
            }
            "detail.compact" => self.set_detail(Detail::Compact, cx),
            "detail.standard" => self.set_detail(Detail::Standard, cx),
            "detail.full" => self.set_detail(Detail::Full, cx),
            "models.refresh" => {
                self.post_quiet(cx, "/api/model/refresh".into(), json!({}));
                self.get(
                    cx,
                    "/api/model".into(),
                    |this, models: Vec<dto::ModelInfo>, cx| {
                        this.models = models;
                        this.notify("Model catalog refreshed", cx);
                    },
                );
            }
            _ => {}
        }
    }

    pub fn set_detail(&mut self, detail: Detail, cx: &mut Context<Self>) {
        self.detail = detail;
        if detail == Detail::Full {
            self.groups_open = self
                .timeline
                .iter()
                .flat_map(|item| item.parts.iter())
                .filter_map(|part| part.id.clone())
                .collect();
        }
        if detail == Detail::Compact {
            self.groups_open.clear();
        }
        crate::persistence::save(&self.persisted());
        cx.notify();
    }

    // ------------------------------------------------------------------ dialogs

    pub fn open_new_session_dialog(&mut self, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            Editor::new(cx)
                .placeholder("/absolute/path/to/project")
                .font_size(px(13.))
                .padding(px(8.))
                .min_height(px(32.))
                .monospace(true)
        });
        if let Some(session) = self.current.as_ref() {
            let directory = session.directory.clone();
            input.update(cx, |editor, cx| editor.set_text(directory, cx));
        } else if let Some(project) = self.projects.first() {
            let worktree = project.worktree.clone();
            input.update(cx, |editor, cx| editor.set_text(worktree, cx));
        }
        self.dialog_subscription = Some(cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, EditorEvent::Submit) {
                this.confirm_dialog(cx);
            }
            if matches!(event, EditorEvent::Escape) {
                this.dismiss(cx);
            }
        }));
        self.dialog = Some(DialogState {
            kind: DialogKind::NewSession,
            title: "New session".into(),
            body: "The agent runs in this directory. Pick a project path or type one.".into(),
            confirm: "Create session".into(),
            danger: false,
            input: input.clone(),
            target: None,
            error: None,
        });
        self.pending_focus = Some(input.read(cx).focus_handle());
        cx.notify();
    }

    pub fn open_rename_dialog(
        &mut self,
        session_id: String,
        current_title: String,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            Editor::new(cx)
                .placeholder("Session title")
                .font_size(px(14.))
                .padding(px(9.))
                .min_height(px(36.))
        });
        input.update(cx, |editor, cx| editor.set_text(current_title, cx));
        self.dialog_subscription = Some(cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, EditorEvent::Submit) {
                this.confirm_dialog(cx);
            }
            if matches!(event, EditorEvent::Escape) {
                this.dismiss(cx);
            }
        }));
        self.dialog = Some(DialogState {
            kind: DialogKind::Rename,
            title: "Rename session".into(),
            body: "The title is local; it does not change the working directory.".into(),
            confirm: "Rename".into(),
            danger: false,
            input: input.clone(),
            target: Some(session_id),
            error: None,
        });
        self.pending_focus = Some(input.read(cx).focus_handle());
        cx.notify();
    }

    pub fn open_deny_dialog(&mut self, permission_id: String, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            Editor::new(cx)
                .multiline(true)
                .submit_on_enter(false)
                .placeholder("Tell the agent what to do instead…")
                .font_size(px(13.))
                .auto_grow(px(60.), px(140.))
                .padding(px(9.))
        });
        self.dialog_subscription = Some(cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, EditorEvent::Submit) {
                this.confirm_dialog(cx);
            }
            if matches!(event, EditorEvent::Escape) {
                this.dismiss(cx);
            }
        }));
        self.dialog = Some(DialogState {
            kind: DialogKind::Deny,
            title: "Deny with instruction".into(),
            body: "The agent receives your note as its next prompt.".into(),
            confirm: "Deny & send".into(),
            danger: true,
            input: input.clone(),
            target: Some(permission_id),
            error: None,
        });
        self.pending_focus = Some(input.read(cx).focus_handle());
        cx.notify();
    }

    pub fn open_delete_dialog(
        &mut self,
        session_id: String,
        title: String,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            Editor::new(cx)
                .font_size(px(13.))
                .min_height(px(1.))
                .padding(px(0.))
        });
        self.dialog = Some(DialogState {
            kind: DialogKind::Delete,
            title: "Delete session?".into(),
            body: format!(
                "\u{201c}{title}\u{201d} and its messages will be removed. Files are untouched."
            ),
            confirm: "Delete".into(),
            danger: true,
            input,
            target: Some(session_id),
            error: None,
        });
        self.dialog_subscription = None;
        cx.notify();
    }

    pub fn confirm_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let value = dialog.input.read(cx).text().trim().to_string();
        match dialog.kind {
            DialogKind::NewSession => {
                if value.is_empty() {
                    self.dialog = Some(dialog);
                    return;
                }
                let project = self
                    .projects
                    .iter()
                    .find(|project| project.worktree == value || project.id == value)
                    .map(|project| project.id.clone());
                self.new_session_in(Some(value), project, cx);
            }
            DialogKind::Rename => {
                self.dialog_subscription = None;
                if let Some(target) = dialog.target {
                    self.rename_session(target, value, cx);
                }
            }
            DialogKind::Deny => {
                self.dialog_subscription = None;
                if let Some(target) = dialog.target {
                    self.deny_with_note(target, value, cx);
                }
            }
            DialogKind::Delete => {
                self.dialog_subscription = None;
                if let Some(target) = dialog.target {
                    self.delete_session(target, cx);
                }
            }
        }
    }

    // --------------------------------------------------------------- overlays

    pub fn open_menu(
        &mut self,
        anchor: gpui::Point<gpui::Pixels>,
        items: Vec<views::MenuItem>,
        cx: &mut Context<Self>,
    ) {
        self.menu = Some(MenuState {
            anchor,
            items,
            selected: 0,
        });
        cx.notify();
    }

    pub fn menu_action(&mut self, action: String, cx: &mut Context<Self>) {
        self.menu = None;
        if let Some(model) = action.strip_prefix("model:") {
            self.set_model(model.to_string(), cx);
            return;
        }
        if let Some(agent) = action.strip_prefix("agent:") {
            self.set_agent(agent.to_string(), cx);
            return;
        }
        if let Some(id) = action.strip_prefix("session:") {
            self.open_session(id.to_string(), cx);
            return;
        }
        if let Some(id) = action.strip_prefix("project:") {
            self.ui.project_filter = Some(id.to_string());
            cx.notify();
            return;
        }
        if let Some(path) = action.strip_prefix("file:") {
            self.git.selected = Some(path.to_string());
            self.load_git_diff(cx);
            cx.notify();
            return;
        }
        if let Some(directory) = action.strip_prefix("directory:") {
            self.set_git_path(directory.to_string(), cx);
            return;
        }
        match action.as_str() {
            "new_session" => self.open_new_session_dialog(cx),
            "rename" => {
                if let Some(session) = self.current.clone() {
                    self.open_rename_dialog(session.id.clone(), session.label().to_string(), cx);
                }
            }
            "delete" => {
                if let Some(session) = self.current.clone() {
                    self.open_delete_dialog(session.id.clone(), session.label().to_string(), cx);
                }
            }
            "refresh" => {
                self.refresh_inbox(cx);
                if let Some(session) = self.current.clone() {
                    self.load_timeline(session.id, cx);
                }
            }
            "open_external" => self.open_preview_external(cx),
            "studio_start" => self.studio_start(cx),
            "studio_stop" => self.studio_stop(cx),
            "git_commit" => self.git_commit(cx),
            "git_generate" => self.git_generate_message(cx),
            "git_push" => self.git_sync("push", cx),
            "git_pull" => self.git_sync("pull", cx),
            "git_fetch" => self.git_sync("fetch", cx),
            _ => {}
        }
    }

    // ------------------------------------------------------------------ render

    pub fn render_stage(&mut self, cx: &mut Context<Self>) -> AnyElement {
        match self.view {
            View::Inbox => views::inbox::stage(self, cx),
            View::Sessions => views::inbox::sessions_stage(self, cx),
            View::Session => views::session::stage(self, cx),
            View::Git => views::git::stage(self, cx),
            View::Settings => views::settings::stage(self, cx),
            View::Preview => views::preview::stage(self, cx),
        }
    }

    pub fn render_overlays(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.palette.is_some() {
            return Some(views::palette::overlay(self, cx));
        }
        if self.dialog.is_some() {
            return Some(views::dialog::overlay(self, cx));
        }
        if self.menu.is_some() {
            return Some(views::menu::overlay(self, cx));
        }
        None
    }

    pub fn palette_selected(&self) -> usize {
        self.palette
            .as_ref()
            .map(|palette| palette.selected)
            .unwrap_or(0)
    }

    /// Toggle a tool group's expanded state.
    pub fn toggle_group(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.groups_open.remove(key) {
            self.groups_open.insert(key.to_string());
        }
        cx.notify();
    }

    // ---- small helpers ----

    pub fn model_label(&self) -> String {
        self.model
            .as_deref()
            .map(|model| {
                self.models
                    .iter()
                    .find(|info| format!("{}/{}", info.provider_id, info.model_id) == model)
                    .map(|info| info.label().to_string())
                    .unwrap_or_else(|| model.rsplit('/').next().unwrap_or(model).to_string())
            })
            .unwrap_or_else(|| "No model".into())
    }

    pub fn model_provider(&self) -> String {
        self.model
            .as_deref()
            .and_then(|model| model.split('/').next())
            .map(views::format::provider_label)
            .unwrap_or_else(|| "—".into())
    }

    pub fn agent_label(&self) -> String {
        self.agent.clone().unwrap_or_else(|| "build".into())
    }

    pub fn context_used(&self) -> f64 {
        let used = self
            .timeline
            .iter()
            .rev()
            .flat_map(|item| item.parts.iter().rev())
            .find_map(|part| {
                if part.kind == "step-finish" {
                    part.tokens
                        .as_ref()
                        .map(|tokens| tokens.input + tokens.output)
                } else {
                    None
                }
            })
            .unwrap_or(0);
        if used == 0 {
            return 0.;
        }
        let model = self.models.iter().find(|model| {
            self.model
                .as_deref()
                .map(|current| format!("{}/{}", model.provider_id, model.model_id) == current)
                .unwrap_or(false)
        });
        let limit = model.map(|model| model.context).unwrap_or(200_000).max(1);
        (used as f64 / limit as f64).clamp(0., 1.)
    }

    pub fn needs_count(&self) -> usize {
        self.inbox
            .iter()
            .filter(|entry| entry.state.attention == "needs_you")
            .count()
    }

    pub fn working_count(&self) -> usize {
        self.inbox
            .iter()
            .filter(|entry| entry.state.attention == "working")
            .count()
    }

    pub fn attention_label(attention: &str) -> &'static str {
        match attention {
            "needs_you" => "NEEDS YOU",
            "working" => "WORKING",
            "done" => "DONE",
            _ => "IDLE",
        }
    }
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(handle) = self.pending_focus.take() {
            window.focus(&handle);
        }
        if std::mem::take(&mut self.pending_repaint) {
            self.timeline_scroll.scroll_to_bottom();
            window.refresh();
        }
        let overlays = self.render_overlays(cx);
        let titlebar = views::chrome::titlebar(self, cx);
        let rail = views::chrome::rail(self, cx);
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        let context_open = self.context_open;
        let signal_requested =
            self.signal_open && self.view == View::Session && self.current.is_some();
        // Below these widths the rails would leave less than a readable stage:
        // they become overlays instead of taking layout space.
        let context_reserved = context_open && width >= 1024.;
        let signal_reserved = signal_requested && width >= 1320.;
        let context = if context_open {
            Some(views::context::panel(self, cx))
        } else {
            None
        };
        let stage = self.render_stage(cx);
        let signal = if signal_requested {
            Some(views::signal::panel(self, cx))
        } else {
            None
        };
        let toast = self
            .toast
            .clone()
            .map(|toast| views::chrome::toast(self, &toast, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(Theme::BG)
            .text_color(Theme::TEXT)
            .font_family(FONT_SANS)
            .text_size(Type::BODY)
            .track_focus(&self.focus)
            .key_context("RCode")
            .relative()
            .on_action(cx.listener(|this, _: &views::TogglePalette, _, cx| this.open_palette(cx)))
            .on_action(
                cx.listener(|this, _: &views::NewSession, _, cx| this.open_new_session_dialog(cx)),
            )
            .on_action(
                cx.listener(|this, _: &views::NavInbox, _, cx| this.navigate(View::Inbox, cx)),
            )
            .on_action(
                cx.listener(|this, _: &views::NavSessions, _, cx| {
                    this.navigate(View::Sessions, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &views::NavGit, _, cx| this.navigate(View::Git, cx)))
            .on_action(
                cx.listener(|this, _: &views::NavSettings, _, cx| {
                    this.navigate(View::Settings, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &views::NavPreview, _, cx| this.navigate(View::Preview, cx)),
            )
            .on_action(cx.listener(|this, _: &views::ToggleContext, _, cx| {
                this.context_open = !this.context_open;
                crate::persistence::save(&this.persisted());
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &views::ToggleSignal, _, cx| {
                this.signal_open = !this.signal_open;
                crate::persistence::save(&this.persisted());
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &views::StopRun, _, cx| this.stop_run(cx)))
            .on_action(cx.listener(|this, _: &views::SubmitComposer, _, cx| this.send_message(cx)))
            .on_action(cx.listener(|this, _: &views::RefreshData, _, cx| {
                this.refresh_inbox(cx);
                this.load_models(cx);
            }))
            .on_action(cx.listener(|this, _: &views::CloseOverlay, _, cx| this.dismiss(cx)))
            .on_action(cx.listener(|this, _: &views::ScrollUp, _, cx| {
                let offset = this.timeline_scroll.offset();
                this.timeline_scroll
                    .set_offset(gpui::point(offset.x, offset.y + px(320.)));
                cx.notify();
            }))
            .on_action(cx.listener(|_this, _: &views::Repaint, window, cx| {
                window.refresh();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &views::ScrollDown, _, cx| {
                let offset = this.timeline_scroll.offset();
                this.timeline_scroll
                    .set_offset(gpui::point(offset.x, (offset.y - px(320.)).min(px(0.))));
                cx.notify();
            }))
            .child(titlebar)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(Theme::RAIL)
                            .child(rail),
                    )
                    .when(context.is_some(), |element| {
                        element.child(
                            div()
                                .absolute()
                                .left(Theme::RAIL)
                                .top_0()
                                .bottom_0()
                                .w(Theme::CONTEXT)
                                .when(!context_reserved, |element| {
                                    element.shadow_lg().border_r_1().border_color(Theme::BORDER)
                                })
                                .children(context),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .left(if context_reserved {
                                Theme::RAIL + Theme::CONTEXT
                            } else {
                                Theme::RAIL
                            })
                            .right(if signal_reserved {
                                Theme::SIGNAL
                            } else {
                                px(0.)
                            })
                            .top_0()
                            .bottom_0()
                            .child(stage),
                    )
                    .when(signal.is_some(), |element| {
                        element.child(
                            div()
                                .absolute()
                                .right_0()
                                .top_0()
                                .bottom_0()
                                .w(Theme::SIGNAL)
                                .when(!signal_reserved, |element| {
                                    element.shadow_lg().border_l_1().border_color(Theme::BORDER)
                                })
                                .children(signal),
                        )
                    }),
            )
            .children(overlays)
            .children(toast)
    }
}
