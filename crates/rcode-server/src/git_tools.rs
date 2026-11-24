//! Git tools exposed to the agent.

use async_trait::async_trait;
use rcode_git::repo;
use rcode_tools::{arg_str, Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};
use serde_json::{json, Value};

fn path(ctx: &ToolContext) -> &std::path::Path {
    &ctx.workspace
}

pub struct GitStatus;
pub struct GitDiff;
pub struct GitCommit;
pub struct GitPush;
pub struct GitBranch;

#[async_trait]
impl Tool for GitStatus {
    fn name(&self) -> &str {
        "git_status"
    }

    fn description(&self) -> &str {
        "Read the Git status of the workspace: branch, upstream, ahead/behind, staged, unstaged, untracked and conflicted files. Read-only."
    }

    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    }

    async fn execute(&self, ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
        let path = path(ctx).to_path_buf();
        let status = tokio::task::spawn_blocking(move || repo::status(&path))
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(
            format!(
                "Git · {} · {}",
                status.branch.as_deref().unwrap_or("detached"),
                status.state
            ),
            serde_json::to_string_pretty(&status).unwrap_or_default(),
        ))
    }
}

#[async_trait]
impl Tool for GitDiff {
    fn name(&self) -> &str {
        "git_diff"
    }

    fn description(&self) -> &str {
        "Read the workspace diff. Set `staged` for the index, or `file` for one path. Read-only."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "staged": {"type": "boolean"},
                "file": {"type": "string"}
            },
            "additionalProperties": false
        })
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = path(ctx).to_path_buf();
        let staged = args.get("staged").and_then(Value::as_bool).unwrap_or(false);
        let file = args.get("file").and_then(Value::as_str).map(str::to_string);
        let diff = tokio::task::spawn_blocking(move || repo::diff(&path, staged, file.as_deref()))
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(
            format!("Git diff · {}", diff.path),
            diff.patch,
        ))
    }
}

#[async_trait]
impl Tool for GitCommit {
    fn name(&self) -> &str {
        "git_commit"
    }

    fn description(&self) -> &str {
        "Commit the staged changes with a Conventional Commits message. Mutating; requires user permission."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "message": {"type": "string"},
                "amend": {"type": "boolean"}
            },
            "required": ["message"],
            "additionalProperties": false
        })
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = path(ctx).to_path_buf();
        let message = arg_str(&args, "message")?;
        let amend = args.get("amend").and_then(Value::as_bool).unwrap_or(false);
        let branch = repo::commit(&path, &message, amend)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(
            format!("Committed on {branch}"),
            message.to_string(),
        ))
    }
}

#[async_trait]
impl Tool for GitPush {
    fn name(&self) -> &str {
        "git_push"
    }

    fn description(&self) -> &str {
        "Push the current branch to origin, setting the upstream when needed. Never force-pushes unless `forceWithLease` and `confirm` are both true. Mutating."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "branch": {"type": "string"},
                "forceWithLease": {"type": "boolean"},
                "confirm": {"type": "boolean"}
            },
            "additionalProperties": false
        })
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = path(ctx).to_path_buf();
        let force = args
            .get("forceWithLease")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let confirm = args
            .get("confirm")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if force && !confirm {
            return Err(ToolError::Failed(
                "forceWithLease needs confirm=true after the user reviewed the branch".into(),
            ));
        }
        let branch = args
            .get("branch")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| repo::current_branch(&path))
            .ok_or_else(|| ToolError::Failed("detached HEAD: choose a branch".into()))?;
        let output = repo::push(&path, &branch, force)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(format!("Pushed {branch}"), output))
    }
}

#[async_trait]
impl Tool for GitBranch {
    fn name(&self) -> &str {
        "git_branch"
    }

    fn description(&self) -> &str {
        "Create, checkout, merge or delete a branch. Mutating; requires user permission."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ["create", "checkout", "merge", "delete", "rebase"]},
                "name": {"type": "string"},
                "start": {"type": "string"},
                "checkout": {"type": "boolean"},
                "force": {"type": "boolean"},
                "noFf": {"type": "boolean"}
            },
            "required": ["action", "name"],
            "additionalProperties": false
        })
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = path(ctx).to_path_buf();
        let action = arg_str(&args, "action")?;
        let name = arg_str(&args, "name")?;
        let output = match action.as_str() {
            "create" => {
                let start = args.get("start").and_then(Value::as_str);
                let checkout = args
                    .get("checkout")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                repo::branch_create(&path, &name, start, checkout).await
            }
            "checkout" => repo::checkout(&path, &name).await,
            "merge" => {
                let no_ff = args.get("noFf").and_then(Value::as_bool).unwrap_or(false);
                repo::merge(&path, &name, no_ff).await
            }
            "rebase" => repo::rebase(&path, &name).await,
            "delete" => {
                let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
                repo::branch_delete(&path, &name, force).await
            }
            other => {
                return Err(ToolError::Failed(format!("unknown branch action {other}")));
            }
        }
        .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(format!("git {action} {name}"), output))
    }
}

pub fn register(registry: &mut ToolRegistry) {
    registry.register(std::sync::Arc::new(GitStatus));
    registry.register(std::sync::Arc::new(GitDiff));
    registry.register(std::sync::Arc::new(GitCommit));
    registry.register(std::sync::Arc::new(GitPush));
    registry.register(std::sync::Arc::new(GitBranch));
}
