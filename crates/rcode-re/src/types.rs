//! Core public types for the Kern RE engine and REST/Tool surface.

use craft_anything_evidence::{Evidence, Unknown};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Analysis mode governing what operations are allowed.
///
/// - `CleanRoom`: external observation only (web fetch, DOM/UI study, HAR mocks, clean-room specs,
///   rebuild expectations & ledger). Internal binary/ASAR/JS source inspection is blocked.
/// - `Deep`: full offline inspection across all native/JS/container parsers plus optional host RE
///   bridges (`ghidra`, `jadx`, `frida`, `gdb`, `rizin`, `objdump`, `tshark`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReMode {
    CleanRoom,
    #[default]
    Deep,
}

impl ReMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CleanRoom => "clean_room",
            Self::Deep => "deep",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clean_room" | "clean-room" | "cleanroom" => Some(Self::CleanRoom),
            "deep" => Some(Self::Deep),
            _ => None,
        }
    }
}

/// High-level target classification shown to the UI and agent tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Native,
    JavaScript,
    WebSite,
    Wasm,
    Android,
    AppleBundle,
    Sqlite,
    Har,
    Pcap,
    Archive,
    AiModel,
    Evm,
    Generic,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetStats {
    pub functions: usize,
    pub strings: usize,
    pub imports: usize,
    pub exports: usize,
    pub modules: usize,
    pub endpoints: usize,
    pub ipc_channels: usize,
    pub archive_entries: usize,
    pub tables: usize,
    pub requests: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetSummary {
    pub id: String,
    pub name: String,
    pub path: String,
    pub sha256: String,
    pub size: u64,
    pub kind: TargetKind,
    pub format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    pub bits: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    pub summary: String,
    pub languages: Vec<String>,
    pub stats: TargetStats,
    pub mitigations: Value,
    pub notes: Vec<String>,
    pub opened_at: i64,
}

/// User annotations saved per target SHA-256 on disk.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetAnnotations {
    /// Hex address string -> custom name (e.g. `"0x401000"` -> `"verify_license"`).
    #[serde(default)]
    pub renames: BTreeMap<String, String>,
    /// Hex address or symbol/module key -> markdown note.
    #[serde(default)]
    pub comments: BTreeMap<String, String>,
    /// Bookmarked addresses / paths.
    #[serde(default)]
    pub bookmarks: Vec<String>,
}

/// Detected host-level RE / inspection binary (optional enrichment).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub note: String,
}

/// Top-level overview returned to the UI and `re_overview`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReOverview {
    pub mode: ReMode,
    pub workspace: String,
    pub active_target_id: Option<String>,
    pub targets: Vec<TargetSummary>,
    pub engines: Vec<EngineInfo>,
    pub evidence_count: usize,
    pub open_unknowns: usize,
    pub unknowns_total: usize,
    pub studies: Vec<WebStudySummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebStudySummary {
    pub id: String,
    pub url: String,
    pub title: String,
    pub framework: Vec<String>,
    pub scripts_count: usize,
    pub endpoints_count: usize,
    pub screenshot_path: Option<String>,
    pub created_at: i64,
}

/// Detailed website / web-app Study report (Clean-Room safe!).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyReport {
    pub id: String,
    pub url: String,
    pub final_url: String,
    pub status: u16,
    pub title: String,
    pub description: Option<String>,
    pub mode: ReMode,
    pub frameworks: Vec<String>,
    pub stylesheets: Vec<String>,
    pub script_urls: Vec<String>,
    pub endpoints: Vec<Value>,
    pub routes: Vec<Value>,
    pub api_operations: Vec<Value>,
    pub dom_headings: Vec<String>,
    pub colors_detected: Vec<String>,
    pub fonts_detected: Vec<String>,
    pub screenshot_path: Option<String>,
    pub screenshot_base64: Option<String>,
    pub expectations: Vec<Value>,
    pub notes: Vec<String>,
    pub target_id: Option<String>,
    pub created_at: i64,
}

/// Request payload when adding/updating an Unknown.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUnknownInput {
    pub question: String,
    pub domain: String,
    #[serde(default)]
    pub severity: Option<String>,
    #[serde(default)]
    pub probes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUnknownInput {
    pub based_on_revision: u64,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub severity: Option<String>,
    #[serde(default)]
    pub probes: Option<Vec<String>>,
    #[serde(default)]
    pub add_evidence_for: Option<String>,
    #[serde(default)]
    pub add_evidence_against: Option<String>,
    #[serde(default)]
    pub resolution: Option<String>,
}

/// Persisted ledger snapshot inside `.kern/re/`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    pub mode: ReMode,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    #[serde(default)]
    pub unknowns: Vec<Unknown>,
    #[serde(default)]
    pub annotations: BTreeMap<String, TargetAnnotations>,
    #[serde(default)]
    pub studies: Vec<StudyReport>,
}
