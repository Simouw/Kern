use std::path::Path;

use kern_schema::Config;

/// Loads the global config and, if present, the project `kern.json`.
/// Project values win; permissions are appended so a project can add rules but
/// enterprise policies are merged last at call sites (deny always wins).
pub fn load_config(project_dir: Option<&Path>) -> Config {
    let paths = crate::Paths::discover();
    let mut config = match std::fs::read_to_string(paths.global_config()) {
        Ok(text) => match Config::parse(&text) {
            Ok(config) => config,
            Err(error) => {
                tracing::warn!(%error, path = %paths.global_config().display(), "ignoring invalid global config");
                Config::default()
            }
        },
        Err(_) => Config::default(),
    };

    if let Some(dir) = project_dir {
        let primary = dir.join("kern.json");
        let legacy = dir.join("rcode.json");
        let path = if primary.exists() { primary } else { legacy };
        if let Ok(text) = std::fs::read_to_string(&path) {
            match Config::parse(&text) {
                Ok(project) => config = merge_config(config, project),
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "ignoring invalid project config")
                }
            }
        }
    }
    config
}

/// Deterministic overlay: `project` wins for scalars, maps are extended.
pub fn merge_config(mut base: Config, project: Config) -> Config {
    if project.model.is_some() {
        base.model = project.model;
    }
    if project.default_agent.is_some() {
        base.default_agent = project.default_agent;
    }
    if project.shell.is_some() {
        base.shell = project.shell;
    }
    if project.username.is_some() {
        base.username = project.username;
    }
    base.permissions.merge(&project.permissions);
    base.policies.merge(&project.policies);
    base.agents.extend(project.agents);
    base.providers.extend(project.providers);
    base.mcp.servers.extend(project.mcp.servers);
    base.instructions.extend(project.instructions);
    base.plugins.extend(project.plugins);
    base.snapshots |= project.snapshots;
    if project.compaction.enabled {
        base.compaction = project.compaction;
    }
    if !project.experimental.is_null() {
        base.experimental = project.experimental;
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_permissions_are_appended_and_models_override() {
        let base = Config::parse(
            r#"{"model":"a/one","permissions":[{"permission":"bash","pattern":"*","action":"allow"}]}"#,
        )
        .expect("base");
        let project = Config::parse(
            r#"{"model":"b/two","permissions":[{"permission":"bash","pattern":"rm *","action":"deny"}]}"#,
        )
        .expect("project");
        let merged = merge_config(base, project);
        assert_eq!(merged.model.as_deref(), Some("b/two"));
        assert_eq!(merged.permissions.rules.len(), 2);
        assert_eq!(
            merged.permissions.evaluate("bash", "rm -rf /"),
            Some(kern_schema::PermissionAction::Deny)
        );
    }
}
