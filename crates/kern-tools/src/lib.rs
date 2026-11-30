//! Built-in tools. Every filesystem tool enforces workspace confinement through
//! [`kern_core::PermissionEngine`]; every command runs without shell interpolation
//! of arguments, through an explicitly chosen shell.

mod fs;
mod shell;
pub mod skills;
mod web;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use kern_core::PermissionEngine;
use kern_schema::llm::ToolDef;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

pub use shell::ShellTool;
pub use web::WebFetchTool;

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("invalid arguments: {0}")]
    InvalidArgs(String),
    #[error("permission denied: {0}")]
    Denied(String),
    #[error("path error: {0}")]
    Path(String),
    #[error("io error: {0}")]
    Io(String),
    #[error("timed out after {0:?}")]
    Timeout(Duration),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Failed(String),
}

impl From<kern_core::permission::PathEscape> for ToolError {
    fn from(error: kern_core::permission::PathEscape) -> Self {
        ToolError::Path(error.to_string())
    }
}

impl From<std::io::Error> for ToolError {
    fn from(error: std::io::Error) -> Self {
        ToolError::Io(error.to_string())
    }
}

#[derive(Clone, Debug)]
pub struct ToolOutput {
    pub title: String,
    pub output: String,
    pub metadata: Value,
}

impl ToolOutput {
    pub fn text(title: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            output: output.into(),
            metadata: Value::Null,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SubagentResult {
    pub session_id: String,
    pub text: String,
}

/// Executes a child agent session on behalf of the `task` tool.
#[async_trait]
pub trait SubagentRunner: Send + Sync {
    async fn run_subagent(
        &self,
        parent_session: Option<String>,
        prompt: String,
        agent: Option<String>,
        depth: u32,
        cancel: CancellationToken,
    ) -> Result<SubagentResult, String>;
}

#[derive(Clone)]
pub struct ToolContext {
    pub workspace: PathBuf,
    pub permissions: PermissionEngine,
    pub cancel: CancellationToken,
    /// Set by the agent loop so session-scoped tools (Studio) can resolve state.
    pub session_id: Option<String>,
    pub subagent: Option<Arc<dyn SubagentRunner>>,
    pub depth: u32,
}

impl ToolContext {
    pub fn new(workspace: impl Into<PathBuf>, permissions: PermissionEngine) -> Self {
        Self {
            workspace: workspace.into(),
            permissions,
            cancel: CancellationToken::new(),
            session_id: None,
            subagent: None,
            depth: 0,
        }
    }

    pub fn check_cancelled(&self) -> Result<(), ToolError> {
        if self.cancel.is_cancelled() {
            Err(ToolError::Cancelled)
        } else {
            Ok(())
        }
    }
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn parameters(&self) -> Value;
    /// Whether this tool mutates the workspace (drives permissions and diff UI).
    fn mutating(&self) -> bool {
        false
    }
    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError>;
}

pub struct TaskTool;

#[async_trait]
impl Tool for TaskTool {
    fn name(&self) -> &str {
        "task"
    }

    fn description(&self) -> &str {
        "Delegate a focused task to a child agent session. The child shares the workspace and returns its final answer. Use for independent research or implementation subtasks."
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "prompt": {"type": "string", "description": "Complete, self-contained task for the child agent."},
                "agent": {"type": "string", "description": "Optional agent profile, for example build or plan."}
            },
            "required": ["prompt"],
            "additionalProperties": false
        })
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        const MAX_DEPTH: u32 = 2;
        if ctx.depth >= MAX_DEPTH {
            return Err(ToolError::Denied(format!(
                "subagent depth limit reached ({MAX_DEPTH})"
            )));
        }
        let prompt = args
            .get("prompt")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| ToolError::InvalidArgs("prompt is required".into()))?;
        let agent = args
            .get("agent")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let runner = ctx
            .subagent
            .clone()
            .ok_or_else(|| ToolError::Failed("subagents are not available in this run".into()))?;
        let result = runner
            .run_subagent(
                ctx.session_id.clone(),
                prompt.to_string(),
                agent,
                ctx.depth,
                ctx.cancel.clone(),
            )
            .await
            .map_err(ToolError::Failed)?;
        Ok(ToolOutput {
            title: "Subagent".into(),
            output: result.text,
            metadata: serde_json::json!({"sessionId": result.session_id}),
        })
    }
}

#[derive(Clone, Default)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registry used by primary coding agents.
    pub fn builtin() -> Self {
        let mut registry = Self::new();
        registry.register(Arc::new(fs::ReadTool));
        registry.register(Arc::new(fs::WriteTool));
        registry.register(Arc::new(fs::EditTool));
        registry.register(Arc::new(fs::PatchTool));
        registry.register(Arc::new(fs::GlobTool));
        registry.register(Arc::new(fs::GrepTool));
        registry.register(Arc::new(fs::ListTool));
        registry.register(Arc::new(fs::TodoTool));
        registry.register(Arc::new(ShellTool));
        registry.register(Arc::new(WebFetchTool));
        registry.register(Arc::new(TaskTool));
        registry.register(Arc::new(skills::SkillsListTool));
        registry.register(Arc::new(skills::SkillLoadTool));
        registry.register(Arc::new(skills::SkillsSearchTool));
        registry
    }

    /// Plan mode exposes read-only tools only.
    pub fn read_only() -> Self {
        let mut registry = Self::new();
        registry.register(Arc::new(fs::ReadTool));
        registry.register(Arc::new(fs::GlobTool));
        registry.register(Arc::new(fs::GrepTool));
        registry.register(Arc::new(fs::ListTool));
        registry.register(Arc::new(WebFetchTool));
        registry.register(Arc::new(skills::SkillsListTool));
        registry.register(Arc::new(skills::SkillLoadTool));
        registry.register(Arc::new(skills::SkillsSearchTool));
        registry
    }

    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        self.tools.insert(tool.name().to_string(), tool);
    }

    pub fn remove(&mut self, name: &str) {
        self.tools.remove(name);
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.tools.get(name)
    }

    pub fn names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }

    pub fn definitions(&self) -> Vec<ToolDef> {
        self.tools
            .values()
            .map(|tool| ToolDef {
                name: tool.name().to_string(),
                description: tool.description().to_string(),
                parameters: tool.parameters(),
            })
            .collect()
    }

    /// Applies an agent's explicit allow/deny map (`false` removes a tool).
    pub fn retain_allowlist(&mut self, allow: &BTreeMap<String, bool>) {
        for (name, enabled) in allow {
            if !*enabled {
                self.tools.remove(name);
            }
        }
    }
}

pub fn arg_str(args: &Value, key: &str) -> Result<String, ToolError> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| ToolError::InvalidArgs(format!("`{key}` must be a string")))
}

pub fn arg_opt_str(args: &Value, key: &str) -> Result<Option<String>, ToolError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(ToolError::InvalidArgs(format!("`{key}` must be a string"))),
    }
}

pub fn arg_u64(args: &Value, key: &str) -> Result<Option<u64>, ToolError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| ToolError::InvalidArgs(format!("`{key}` must be a positive integer"))),
    }
}

pub fn arg_bool(args: &Value, key: &str) -> Result<bool, ToolError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| ToolError::InvalidArgs(format!("`{key}` must be a boolean"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kern_schema::PermissionRules;

    pub(crate) fn context(dir: &std::path::Path) -> ToolContext {
        ToolContext::new(dir, PermissionEngine::new(PermissionRules::default(), dir))
    }

    #[test]
    fn registry_exposes_stable_tool_names() {
        let registry = ToolRegistry::builtin();
        for name in [
            "read", "write", "edit", "patch", "glob", "grep", "list", "todo", "shell", "webfetch",
            "task",
        ] {
            assert!(registry.get(name).is_some(), "missing {name}");
        }
        assert!(ToolRegistry::read_only().get("write").is_none());
    }

    struct MockRunner;

    #[async_trait]
    impl SubagentRunner for MockRunner {
        async fn run_subagent(
            &self,
            parent: Option<String>,
            prompt: String,
            _agent: Option<String>,
            _depth: u32,
            _cancel: CancellationToken,
        ) -> Result<SubagentResult, String> {
            Ok(SubagentResult {
                session_id: format!("child-of-{}", parent.unwrap_or_default()),
                text: format!("done: {prompt}"),
            })
        }
    }

    #[tokio::test]
    async fn task_tool_delegates_and_enforces_depth() {
        let dir = tempfile::tempdir().expect("tmp");
        let mut ctx = context(dir.path());
        ctx.session_id = Some("ses_parent".into());
        ctx.subagent = Some(Arc::new(MockRunner));
        let output = TaskTool
            .execute(&ctx, serde_json::json!({"prompt": "inspect"}))
            .await
            .expect("task");
        assert!(output.output.contains("done: inspect"));
        assert_eq!(output.metadata["sessionId"], "child-of-ses_parent");

        ctx.depth = 2;
        let error = TaskTool
            .execute(&ctx, serde_json::json!({"prompt": "again"}))
            .await
            .expect_err("depth limit");
        assert!(error.to_string().contains("depth limit"));
    }
}
