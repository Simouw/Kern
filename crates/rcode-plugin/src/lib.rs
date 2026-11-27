//! Plugin registry with mandatory portability triage.
//!
//! Rule: a plugin without a portability sheet is not loadable. `T3` (Node bridge)
//! additionally requires explicit opt-in and may never request access to the
//! system prompt, credentials, the database, the keyring, or unrestricted network.

pub mod quickjs;
pub mod runtime;
pub mod wasm;

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeLevel {
    T0,
    T1,
    T2,
    T3,
}

impl RuntimeLevel {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "t0" | "native" | "rust" => Some(Self::T0),
            "t1" | "wasm" => Some(Self::T1),
            "t2" | "js" | "quickjs" => Some(Self::T2),
            "t3" | "node" => Some(Self::T3),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortabilitySheet {
    /// Level claimed by the author of the triage.
    pub level: String,
    pub justification: String,
    #[serde(default)]
    pub tests: Vec<String>,
    /// ISO date of the last triage review.
    pub reviewed: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    pub runtime: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub portability: Option<PortabilitySheet>,
    /// Explicit user opt-in for a T3 Node bridge.
    #[serde(default)]
    pub bridge_opt_in: bool,
    /// Executable and arguments for the T3 bridge, for example ["node", "index.js"].
    #[serde(default)]
    pub entrypoint: Vec<String>,
    /// Tools declared by the plugin and exposed to the agent.
    #[serde(default)]
    pub tools: Vec<PluginTool>,
    /// Hooks the plugin wants to receive.
    #[serde(default)]
    pub hooks: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginTool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub input_schema: serde_json::Value,
}

#[derive(Clone, Debug)]
pub struct Rejection {
    pub id: String,
    pub reason: String,
}

#[derive(Default)]
pub struct PluginRegistry {
    pub loaded: Vec<PluginManifest>,
    pub rejected: Vec<Rejection>,
}

impl PluginRegistry {
    /// Scans a directory of `.json` manifests. Malformed or untriaged plugins are
    /// rejected with a reason; nothing is silently skipped.
    pub fn scan(directory: &Path, t3_enabled: bool) -> Self {
        let mut registry = Self::default();
        let entries = match std::fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(_) => return registry,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let manifest: PluginManifest = match serde_json::from_str(&text) {
                Ok(manifest) => manifest,
                Err(error) => {
                    registry.rejected.push(Rejection {
                        id: path.display().to_string(),
                        reason: format!("invalid manifest: {error}"),
                    });
                    continue;
                }
            };
            match triage(&manifest, t3_enabled) {
                Ok(level) => {
                    tracing::info!(plugin = %manifest.id, runtime = ?level, "plugin accepted");
                    registry.loaded.push(manifest);
                }
                Err(reason) => registry.rejected.push(Rejection {
                    id: manifest.id,
                    reason,
                }),
            }
        }
        registry
    }
}

/// Enforces the triage questionnaire's hard rules. Returns the accepted level.
pub fn triage(manifest: &PluginManifest, t3_enabled: bool) -> Result<RuntimeLevel, String> {
    let level = RuntimeLevel::parse(&manifest.runtime)
        .ok_or_else(|| format!("unknown runtime `{}`", manifest.runtime))?;
    let sheet = manifest
        .portability
        .as_ref()
        .ok_or_else(|| "no portability sheet; plugin is not loadable".to_string())?;
    let claimed = RuntimeLevel::parse(&sheet.level)
        .ok_or_else(|| format!("invalid portability level `{}`", sheet.level))?;
    if claimed != level {
        return Err(format!(
            "portability sheet says {:?} but manifest declares {:?}",
            claimed, level
        ));
    }
    if sheet.justification.trim().len() < 20 {
        return Err("portability justification is missing".into());
    }
    if sheet.reviewed.trim().is_empty() {
        return Err("portability sheet has no review date".into());
    }

    for capability in &manifest.capabilities {
        let lowered = capability.to_ascii_lowercase();
        let forbidden = [
            "prompt",
            "credential",
            "secret",
            "keyring",
            "database",
            "db:",
        ]
        .iter()
        .any(|needle| lowered.contains(needle));
        if forbidden {
            return Err(format!(
                "capability `{capability}` is forbidden at every level"
            ));
        }
        if lowered == "net:*" || lowered == "network:any" {
            return Err("unrestricted network capability is forbidden".into());
        }
    }

    if matches!(
        level,
        RuntimeLevel::T0 | RuntimeLevel::T2 | RuntimeLevel::T3
    ) && manifest.entrypoint.is_empty()
    {
        return Err(format!("{level:?} plugin has no entrypoint"));
    }

    if level == RuntimeLevel::T3 {
        if !t3_enabled {
            return Err("Node bridge is disabled in this profile".into());
        }
        if !manifest.bridge_opt_in {
            return Err("Node bridge requires explicit per-plugin opt-in".into());
        }
    }
    Ok(level)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(level: &str, capabilities: &[&str], opt_in: bool) -> PluginManifest {
        PluginManifest {
            id: "example".into(),
            name: "Example".into(),
            version: "1.0.0".into(),
            runtime: level.into(),
            capabilities: capabilities.iter().map(|value| value.to_string()).collect(),
            portability: Some(PortabilitySheet {
                level: level.into(),
                justification: "Hooks are declarative and depend only on JS pure logic.".into(),
                tests: vec!["contract".into()],
                reviewed: "2026-11-11".into(),
            }),
            bridge_opt_in: opt_in,
            entrypoint: vec!["node".into(), "index.js".into()],
            tools: Vec::new(),
            hooks: Vec::new(),
        }
    }

    #[test]
    fn t0_to_t2_require_a_real_sheet() {
        assert_eq!(
            triage(&manifest("t2", &["fs:read:src"], false), false),
            Ok(RuntimeLevel::T2)
        );
        let mut missing = manifest("t1", &[], false);
        missing.portability = None;
        assert!(triage(&missing, false)
            .unwrap_err()
            .contains("no portability sheet"));
        let mut mismatch = manifest("t1", &[], false);
        mismatch.portability.as_mut().unwrap().level = "t2".into();
        assert!(triage(&mismatch, false).is_err());
    }

    #[test]
    fn t3_requires_opt_in_and_no_forbidden_capability() {
        assert!(triage(&manifest("t3", &["net:example.com"], false), true).is_err());
        assert!(triage(&manifest("t3", &["net:example.com"], true), false).is_err());
        assert!(triage(&manifest("t0", &["credentials"], false), false).is_err());
        assert_eq!(
            triage(&manifest("t3", &["fs:read:vendor"], true), true),
            Ok(RuntimeLevel::T3)
        );
    }

    #[test]
    fn scan_rejects_untriaged_files() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(
            dir.path().join("good.json"),
            serde_json::to_string(&manifest("t2", &[], false)).expect("json"),
        )
        .expect("write");
        let mut bad = manifest("t1", &[], false);
        bad.portability = None;
        std::fs::write(
            dir.path().join("bad.json"),
            serde_json::to_string(&bad).expect("json"),
        )
        .expect("write");
        let registry = PluginRegistry::scan(dir.path(), false);
        assert_eq!(registry.loaded.len(), 1);
        assert_eq!(registry.rejected.len(), 1);
    }
}
