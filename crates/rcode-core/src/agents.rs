use std::collections::BTreeMap;

use rcode_schema::Config;

/// A primary agent or subagent definition.
#[derive(Clone, Debug)]
pub struct AgentInfo {
    pub name: String,
    pub description: String,
    pub mode: AgentMode,
    pub model: Option<String>,
    pub tools: Option<BTreeMap<String, bool>>,
    pub steps: u32,
    pub prompt: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentMode {
    Primary,
    Subagent,
}

#[derive(Clone, Debug)]
pub struct AgentRegistry {
    agents: BTreeMap<String, AgentInfo>,
}

impl Default for AgentRegistry {
    fn default() -> Self {
        Self::builtin()
    }
}

impl AgentRegistry {
    /// Built-in agents mirror OpenCode v2's `build`, `plan` and `general`.
    pub fn builtin() -> Self {
        let mut agents = BTreeMap::new();
        let mut insert = |name: &str, description: &str, mode: AgentMode, steps: u32| {
            agents.insert(
                name.to_string(),
                AgentInfo {
                    name: name.to_string(),
                    description: description.to_string(),
                    mode,
                    model: None,
                    tools: None,
                    steps,
                    prompt: None,
                },
            );
        };
        insert(
            "build",
            "Implements changes in the workspace.",
            AgentMode::Primary,
            50,
        );
        insert(
            "plan",
            "Reads and plans without modifying files.",
            AgentMode::Primary,
            20,
        );
        insert(
            "general",
            "Handles delegated multi-step work.",
            AgentMode::Subagent,
            30,
        );
        Self { agents }
    }

    pub fn merge_config(&mut self, config: &Config) {
        for (name, agent) in &config.agents {
            let mode = match agent.mode.as_deref() {
                Some("subagent") => AgentMode::Subagent,
                _ => AgentMode::Primary,
            };
            self.agents.insert(
                name.clone(),
                AgentInfo {
                    name: name.clone(),
                    description: agent.description.clone().unwrap_or_default(),
                    mode,
                    model: agent.model.clone(),
                    tools: agent.tools.clone(),
                    steps: agent.steps.unwrap_or(50),
                    prompt: agent.prompt.clone(),
                },
            );
        }
    }

    pub fn get(&self, name: &str) -> Option<&AgentInfo> {
        self.agents.get(name)
    }

    pub fn default_agent(&self, configured: Option<&str>) -> &AgentInfo {
        configured
            .and_then(|name| self.agents.get(name))
            .or_else(|| self.agents.get("build"))
            .expect("builtin build agent")
    }

    pub fn list(&self) -> impl Iterator<Item = &AgentInfo> {
        self.agents.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_agents_and_config_overrides() {
        let mut registry = AgentRegistry::builtin();
        assert_eq!(
            registry.get("build").map(|a| a.mode),
            Some(AgentMode::Primary)
        );
        assert_eq!(
            registry.get("general").map(|a| a.mode),
            Some(AgentMode::Subagent)
        );
        let config = Config::parse(
            r#"{"agents":{"reviewer":{"mode":"subagent","description":"reviews code","steps":8}}}"#,
        )
        .expect("config");
        registry.merge_config(&config);
        let reviewer = registry.get("reviewer").expect("reviewer");
        assert_eq!(reviewer.steps, 8);
        assert_eq!(reviewer.mode, AgentMode::Subagent);
    }
}
