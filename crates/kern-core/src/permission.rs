use std::path::{Component, Path, PathBuf};

use kern_schema::{PermissionAction, PermissionRules};

/// Final decision for one tool invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
    Deny,
}

impl From<PermissionAction> for Decision {
    fn from(action: PermissionAction) -> Self {
        match action {
            PermissionAction::Allow => Decision::Allow,
            PermissionAction::Ask => Decision::Ask,
            PermissionAction::Deny => Decision::Deny,
        }
    }
}

/// Evaluates tool permissions with safe defaults and path confinement.
///
/// Defaults (when no rule matches):
/// * read-only inspection tools are allowed inside the workspace;
/// * mutating tools (`write`, `edit`, `patch`, `shell`) ask;
/// * network tools ask;
/// * anything that escapes the workspace is denied.
#[derive(Clone, Debug)]
pub struct PermissionEngine {
    rules: PermissionRules,
    workspace: PathBuf,
}

impl PermissionEngine {
    pub fn new(rules: PermissionRules, workspace: impl Into<PathBuf>) -> Self {
        Self {
            rules,
            workspace: workspace.into(),
        }
    }

    pub fn workspace(&self) -> &Path {
        &self.workspace
    }

    /// Absolute, canonicalized path or an error when it escapes the workspace.
    pub fn resolve(&self, candidate: &Path) -> Result<PathBuf, PathEscape> {
        let joined = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            self.workspace.join(candidate)
        };
        if joined
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            return Err(PathEscape::ParentTraversal(joined));
        }
        let canonical = joined
            .canonicalize()
            .map_err(|_| PathEscape::NotFound(joined.clone()))?;
        let root = self
            .workspace
            .canonicalize()
            .unwrap_or_else(|_| self.workspace.clone());
        if !canonical.starts_with(&root) {
            return Err(PathEscape::Outside(canonical));
        }
        if is_sensitive(&canonical) {
            return Err(PathEscape::Sensitive(canonical));
        }
        Ok(canonical)
    }

    /// Resolves a path that may not exist yet (write/edit). The parent directory
    /// is canonicalized and confined; the file name is validated for traversal.
    pub fn resolve_for_write(&self, candidate: &Path) -> Result<PathBuf, PathEscape> {
        let joined = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            self.workspace.join(candidate)
        };
        if joined
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            return Err(PathEscape::ParentTraversal(joined));
        }
        let parent = joined
            .parent()
            .ok_or_else(|| PathEscape::NotFound(joined.clone()))?;
        let root = self
            .workspace
            .canonicalize()
            .unwrap_or_else(|_| self.workspace.clone());
        // Walk up to the nearest existing ancestor so brand-new nested paths work
        // without creating anything before the confinement check succeeds.
        let mut existing = parent;
        let mut suffix: Vec<std::ffi::OsString> = Vec::new();
        while !existing.exists() {
            let name = existing
                .file_name()
                .ok_or_else(|| PathEscape::NotFound(existing.to_path_buf()))?;
            suffix.push(name.to_os_string());
            existing = existing
                .parent()
                .ok_or_else(|| PathEscape::NotFound(existing.to_path_buf()))?;
        }
        let canonical = existing
            .canonicalize()
            .map_err(|_| PathEscape::NotFound(existing.to_path_buf()))?;
        if !canonical.starts_with(&root) {
            return Err(PathEscape::Outside(canonical));
        }
        let mut resolved = canonical;
        for component in suffix.into_iter().rev() {
            resolved.push(component);
        }
        let file_name = joined
            .file_name()
            .ok_or_else(|| PathEscape::NotFound(joined.clone()))?;
        resolved.push(file_name);
        if is_sensitive(&resolved) {
            return Err(PathEscape::Sensitive(resolved));
        }
        Ok(resolved)
    }

    pub fn evaluate(&self, permission: &str, resource: &str) -> Decision {
        if matches!(permission, "read" | "glob" | "grep" | "list" | "todo") && !resource.is_empty()
        {
            if let Err(escape) = self.resolve(Path::new(resource)) {
                tracing::debug!(%escape, "read denied by path confinement");
                return Decision::Deny;
            }
        }
        if let Some(action) = self.rules.evaluate(permission, resource) {
            return action.into();
        }
        match permission {
            "read" | "glob" | "grep" | "list" | "todo" | "skill" | "question"
            | "kern_skills_list" | "kern_skill_load" | "kern_skills_search" | "studio_context"
            | "studio_diff" | "studio_preview" => Decision::Allow,
            "write" | "edit" | "patch" | "shell" | "webfetch" | "websearch" | "task" | "mcp"
            | "external_directory" => Decision::Ask,
            _ if permission.starts_with("mcp:") || permission.starts_with("studio_") => {
                Decision::Ask
            }
            _ => Decision::Ask,
        }
    }

    /// Merges extra rules (project, agent, plugin). Deny rules are preserved.
    pub fn with_rules(mut self, rules: &PermissionRules) -> Self {
        self.rules.merge(rules);
        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PathEscape {
    #[error("path traversal is not allowed: {0}")]
    ParentTraversal(PathBuf),
    #[error("path is outside the workspace: {0}")]
    Outside(PathBuf),
    #[error("sensitive path is protected: {0}")]
    Sensitive(PathBuf),
    #[error("path does not exist or cannot be resolved: {0}")]
    NotFound(PathBuf),
}

fn is_sensitive(path: &Path) -> bool {
    let text = path.to_string_lossy();
    let components: Vec<String> = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect();
    let sensitive_names = [
        ".ssh",
        ".gnupg",
        ".aws",
        ".config",
        ".kern",
        "id_rsa",
        "id_ed25519",
    ];
    if components
        .iter()
        .any(|part| sensitive_names.contains(&part.as_str()))
    {
        return true;
    }
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.starts_with(".env")
        || matches!(
            name.as_str(),
            ".npmrc"
                | ".pypirc"
                | ".netrc"
                | ".git-credentials"
                | "credentials"
                | "credentials.json"
                | "secrets.json"
        )
        || text.contains("/.git/config")
        || [".pem", ".key", ".p12", ".pfx"]
            .iter()
            .any(|extension| name.ends_with(extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(root: &Path) -> PermissionEngine {
        PermissionEngine::new(
            PermissionRules::new(vec![kern_schema::PermissionRule {
                permission: "shell".into(),
                pattern: "rm *".into(),
                action: PermissionAction::Deny,
            }]),
            root,
        )
    }

    #[test]
    fn defaults_ask_for_mutations_and_allow_reads() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("a.txt"), "hello").expect("file");
        let engine = engine(dir.path());
        assert_eq!(engine.evaluate("read", "a.txt"), Decision::Allow);
        assert_eq!(engine.evaluate("write", "a.txt"), Decision::Ask);
        assert_eq!(engine.evaluate("shell", "ls"), Decision::Ask);
        assert_eq!(engine.evaluate("shell", "rm -rf /"), Decision::Deny);
    }

    #[test]
    fn path_confinement_rejects_escape_and_sensitive_files() {
        let dir = tempfile::tempdir().expect("tmp");
        let outside = tempfile::tempdir().expect("outside");
        std::fs::write(outside.path().join("secret"), "no").expect("secret");
        std::fs::write(dir.path().join(".env"), "TOKEN=1").expect("env");
        std::fs::write(dir.path().join(".env.local"), "TOKEN=1").expect("env local");
        std::fs::write(dir.path().join(".npmrc"), "//registry/:_authToken=x").expect("npmrc");
        let engine = engine(dir.path());

        assert!(matches!(
            engine.resolve(Path::new("../x")),
            Err(PathEscape::ParentTraversal(_))
        ));
        assert!(matches!(
            engine.resolve(&outside.path().join("secret")),
            Err(PathEscape::Outside(_))
        ));
        assert!(matches!(
            engine.resolve(Path::new(".env")),
            Err(PathEscape::Sensitive(_))
        ));
        assert!(matches!(
            engine.resolve(Path::new(".env.local")),
            Err(PathEscape::Sensitive(_))
        ));
        assert!(matches!(
            engine.resolve(Path::new(".npmrc")),
            Err(PathEscape::Sensitive(_))
        ));
        assert_eq!(engine.evaluate("read", ".env"), Decision::Deny);
    }

    #[test]
    fn extensionless_absolute_paths_stay_inside() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("main.rs");
        std::fs::write(&file, "fn main() {}").expect("file");
        let engine = engine(dir.path());
        assert_eq!(
            engine.resolve(&file).expect("inside"),
            file.canonicalize().unwrap()
        );
    }
}
