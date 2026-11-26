use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::PermissionRules;

/// Root configuration, compatible with the main keys of `opencode.json`.
/// R-Code reads `rcode.json` / `~/.config/rcode/config.json`; OpenCode files are
/// only read by the explicit migration command.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub default_agent: Option<String>,
    #[serde(default)]
    pub permissions: PermissionRules,
    /// Skip approval prompts for actions that would normally ask. Explicit deny
    /// rules, path confinement and sensitive-file protections still apply.
    #[serde(default)]
    pub never_ask_permissions: bool,
    #[serde(default)]
    pub policies: PermissionRules,
    #[serde(default)]
    pub agents: BTreeMap<String, AgentConfig>,
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderConfig>,
    #[serde(default)]
    pub mcp: McpConfig,
    #[serde(default)]
    pub instructions: Vec<String>,
    #[serde(default)]
    pub snapshots: bool,
    #[serde(default)]
    pub compaction: CompactionConfig,
    #[serde(default)]
    pub shell: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub plugins: Vec<PluginConfig>,
    #[serde(default)]
    pub experimental: serde_json::Value,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentConfig {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// `primary` or `subagent`.
    #[serde(default)]
    pub mode: Option<String>,
    /// Explicit tool allow-list; absent means "inherit defaults".
    #[serde(default)]
    pub tools: Option<BTreeMap<String, bool>>,
    #[serde(default)]
    pub permission: PermissionRules,
    /// Inline prompt additions (the compiled system prompt is never configurable).
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub steps: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub models: BTreeMap<String, crate::ModelInfo>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpConfig {
    #[serde(default)]
    pub servers: BTreeMap<String, McpServerConfig>,
    #[serde(default)]
    pub timeout: McpTimeout,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTimeout {
    #[serde(default = "default_startup_timeout")]
    pub startup: u64,
    #[serde(default = "default_request_timeout")]
    pub request: u64,
}

impl Default for McpTimeout {
    fn default() -> Self {
        Self {
            startup: default_startup_timeout(),
            request: default_request_timeout(),
        }
    }
}

fn default_startup_timeout() -> u64 {
    5_000
}
fn default_request_timeout() -> u64 {
    60_000
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum McpServerConfig {
    Local {
        command: Vec<String>,
        #[serde(default)]
        environment: BTreeMap<String, String>,
        #[serde(default)]
        cwd: Option<String>,
        #[serde(default = "default_true")]
        enabled: bool,
    },
    Remote {
        url: String,
        #[serde(default)]
        headers: BTreeMap<String, String>,
        #[serde(default)]
        oauth: bool,
        #[serde(default = "default_true")]
        enabled: bool,
    },
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionConfig {
    /// Fraction of the context window at which compaction starts.
    #[serde(default = "default_threshold")]
    pub threshold: f64,
    /// Number of recent messages always retained.
    #[serde(default = "default_keep")]
    pub keep_messages: usize,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            threshold: default_threshold(),
            keep_messages: default_keep(),
            enabled: true,
        }
    }
}

fn default_threshold() -> f64 {
    0.8
}
fn default_keep() -> usize {
    6
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginConfig {
    pub id: String,
    #[serde(default)]
    pub enabled: bool,
    /// Path to the plugin manifest (absolute or relative to the process cwd).
    #[serde(default)]
    pub manifest: Option<String>,
    /// `t0`, `t1`, `t2` or `t3`. `t3` requires a portability sheet and opt-in.
    #[serde(default)]
    pub runtime: Option<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub config: serde_json::Value,
}

impl Config {
    /// Parses an `rcode.json`-style document.
    pub fn parse(value: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(value)
    }

    /// Resolves `provider/model` or `provider/model#variant` references.
    pub fn parse_model_ref(value: &str) -> Option<crate::session::ModelRef> {
        let (path, variant) = match value.split_once('#') {
            Some((path, variant)) => (path, Some(variant.to_string())),
            None => (value, None),
        };
        let (provider_id, model_id) = path.split_once('/')?;
        if provider_id.is_empty() || model_id.is_empty() {
            return None;
        }
        Some(crate::session::ModelRef {
            provider_id: provider_id.to_string(),
            model_id: model_id.to_string(),
            variant,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_config_and_model_refs() {
        let config = Config::parse(
            r#"{"model":"opencode-go/deepseek-v4.1-flash","permissions":[{"permission":"bash","pattern":"rm *","action":"deny"}],"mcp":{"servers":{"remote":{"type":"remote","url":"https://x/mcp"}}}}"#,
        )
        .expect("config");
        assert_eq!(
            config.model.as_deref(),
            Some("opencode-go/deepseek-v4.1-flash")
        );
        assert_eq!(config.permissions.rules.len(), 1);
        assert!(matches!(
            config.mcp.servers.get("remote"),
            Some(McpServerConfig::Remote { .. })
        ));
        let model = Config::parse_model_ref("opencode-go/glm-5.3#high").expect("ref");
        assert_eq!(model.provider_id, "opencode-go");
        assert_eq!(model.model_id, "glm-5.3");
        assert_eq!(model.variant.as_deref(), Some("high"));
    }
}
