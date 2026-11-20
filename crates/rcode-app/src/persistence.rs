//! Lightweight UI state persistence (no user data beyond view preferences).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiState {
    pub view: String,
    pub detail: String,
    pub context_open: bool,
    pub signal_open: bool,
    pub tabs: Vec<String>,
    pub favorites: Vec<String>,
    pub project_filter: Option<String>,
    pub model: Option<String>,
    pub agent: Option<String>,
    pub window_width: Option<f32>,
    pub window_height: Option<f32>,
    pub last_session: Option<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            view: "inbox".into(),
            detail: "standard".into(),
            context_open: true,
            signal_open: true,
            tabs: Vec::new(),
            favorites: Vec::new(),
            project_filter: None,
            model: None,
            agent: None,
            window_width: None,
            window_height: None,
            last_session: None,
        }
    }
}

fn path() -> PathBuf {
    rcode_core::Paths::discover().config.join("gpui-ui.json")
}

pub fn load() -> UiState {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(state: &UiState) {
    let path = path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(state) {
        let _ = std::fs::write(path, text);
    }
}
