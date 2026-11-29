use serde::{Deserialize, Serialize};

use crate::{ProjectId, SessionId, Tokens};

/// A coding session. Field names match OpenCode's `session_v2` table.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: SessionId,
    pub project_id: ProjectId,
    #[serde(default)]
    pub parent_id: Option<SessionId>,
    #[serde(default)]
    pub slug: String,
    pub directory: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub model: Option<ModelRef>,
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub tokens: Tokens,
    /// Imported OpenCode sessions stay read-only until explicitly adopted.
    #[serde(default)]
    pub read_only: bool,
    /// Free-form revert/snapshot marker, preserved for parity.
    #[serde(default)]
    pub revert: Option<serde_json::Value>,
    #[serde(default)]
    pub time_created: i64,
    #[serde(default)]
    pub time_updated: i64,
    #[serde(default)]
    pub time_archived: Option<i64>,
    #[serde(default)]
    pub share_url: Option<String>,
}

/// Durable, user-facing state of a session. `state` is the attention state
/// (`needs_approval`, `working`, `done`, ...); `attention` is a coarse bucket
/// used for sorting and badges.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    pub session_id: SessionId,
    pub state: String,
    pub attention: String,
    pub since: i64,
    #[serde(default)]
    pub current_action: Option<String>,
    #[serde(default)]
    pub last_outcome: Option<String>,
    #[serde(default)]
    pub unread: bool,
    #[serde(default)]
    pub reviewed_at: Option<i64>,
    #[serde(default)]
    pub dismissed_at: Option<i64>,
    pub updated: i64,
}

impl SessionState {
    pub fn idle(session_id: SessionId, now: i64) -> Self {
        Self {
            session_id,
            state: "idle".into(),
            attention: "none".into(),
            since: now,
            current_action: None,
            last_outcome: None,
            unread: false,
            reviewed_at: None,
            dismissed_at: None,
            updated: now,
        }
    }
}

/// Provider + model pair selected for a session.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct ModelRef {
    pub provider_id: String,
    pub model_id: String,
    #[serde(default)]
    pub variant: Option<String>,
}

impl Session {
    pub fn new(project_id: ProjectId, directory: impl Into<String>) -> Self {
        let now = crate::now_ms();
        Self {
            id: SessionId::new(),
            project_id,
            parent_id: None,
            slug: slug(),
            directory: directory.into(),
            title: None,
            version: crate::PROTOCOL_VERSION.to_string(),
            agent: None,
            model: None,
            cost: 0.0,
            tokens: Tokens::default(),
            read_only: false,
            revert: None,
            time_created: now,
            time_updated: now,
            time_archived: None,
            share_url: None,
        }
    }
}

fn slug() -> String {
    const WORDS: [&str; 12] = [
        "rapid", "quiet", "amber", "static", "carbon", "modest", "distant", "hollow", "velvet",
        "narrow", "bright", "slow",
    ];
    let ulid = ulid::Ulid::new().to_string();
    let idx = ulid
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_add(b as usize))
        % WORDS.len();
    format!(
        "{}-{}",
        WORDS[idx],
        ulid[ulid.len() - 6..].to_ascii_lowercase()
    )
}
