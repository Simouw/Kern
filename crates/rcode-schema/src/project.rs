use serde::{Deserialize, Serialize};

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
