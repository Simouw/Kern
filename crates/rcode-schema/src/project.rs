use serde::{Deserialize, Serialize};

use crate::session::ModelRef;

/// A workspace root known to R-Code. Mirrors OpenCode's `project` table.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: super::ProjectId,
    /// Absolute path of the primary worktree.
    pub worktree: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub vcs: Option<String>,
    #[serde(default)]
    pub icon_color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub default_model: Option<ModelRef>,
    #[serde(default)]
    pub default_agent: Option<String>,
    /// Additional directories attached to this project.
    #[serde(default)]
    pub directories: Vec<String>,
    #[serde(default)]
    pub time_created: i64,
    #[serde(default)]
    pub time_updated: i64,
    #[serde(default)]
    pub time_active: i64,
    #[serde(default)]
    pub time_archived: Option<i64>,
}

/// Lightweight per-Space scratchpad sticky note for vibecoder ideas and todos.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StickyNote {
    pub id: String,
    pub project_id: super::ProjectId,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub pinned: bool,
    pub time_created: i64,
    pub time_updated: i64,
}
