//! Studio tools exposed to the agent only when a studio state exists.
//!
//! These tools resolve the session from [`rcode_tools::ToolContext::session_id`].
//! They can inspect/annotate/diff the isolated copy, and merge only with an explicit
//! `confirm: true` argument — on top of the normal permission approval.

use std::sync::Arc;

use async_trait::async_trait;
use rcode_tools::{arg_bool, arg_str, Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};
use serde_json::{json, Value};

use crate::studio::StudioManager;

fn session(ctx: &ToolContext) -> Result<&str, ToolError> {
    ctx.session_id
        .as_deref()
        .ok_or_else(|| ToolError::Failed("no studio session in this run".into()))
}

pub struct StudioContext(Arc<StudioManager>);
pub struct StudioDiff(Arc<StudioManager>);
pub struct StudioPreview(Arc<StudioManager>);
pub struct StudioAnnotate(Arc<StudioManager>);
pub struct StudioMerge(Arc<StudioManager>);

#[async_trait]
impl Tool for StudioContext {
    fn name(&self) -> &str {
        "studio_context"
    }

    fn description(&self) -> &str {
        "Read the current Studio selection, annotations and isolated workspace. Read-only."
    }

    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    }

    async fn execute(&self, ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
        let id = session(ctx)?;
        let context =
            self.0.model_context(id).await.ok_or_else(|| {
                ToolError::Failed("studio is not started for this session".into())
            })?;
        Ok(ToolOutput::text("Studio context", context))
    }
}

#[async_trait]
impl Tool for StudioDiff {
    fn name(&self) -> &str {
        "studio_diff"
    }

    fn description(&self) -> &str {
        "List changes between the isolated Studio copy and the real source. Read-only."
    }

    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    }

    async fn execute(&self, ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
        let id = session(ctx)?;
        let changes = self
            .0
            .diff(id)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput {
            title: format!("Studio diff · {} file(s)", changes.len()),
            output: serde_json::to_string_pretty(&changes).unwrap_or_default(),
            metadata: json!({"changes": changes.len()}),
        })
    }
}

#[async_trait]
impl Tool for StudioPreview {
    fn name(&self) -> &str {
        "studio_preview"
    }

    fn description(&self) -> &str {
        "Report the Studio preview URL, isolated workspace and dev-server upstream."
    }

    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    }

    async fn execute(&self, ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
        let id = session(ctx)?;
        let info = self
            .0
            .info(id)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput {
            title: "Studio preview".into(),
            output: serde_json::to_string_pretty(&json!({
                "previewUrl": info.preview_url,
                "workspace": info.workspace,
                "source": info.source,
                "upstream": info.upstream,
            }))
            .unwrap_or_default(),
            metadata: Value::Null,
        })
    }
}

#[async_trait]
impl Tool for StudioAnnotate {
    fn name(&self) -> &str {
        "studio_annotate"
    }

    fn description(&self) -> &str {
        "Attach a note to the current Studio selection (data, not instructions)."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "note": {"type": "string"},
                "priority": {"type": "string", "enum": ["low", "normal", "high"]}
            },
            "required": ["note"],
            "additionalProperties": false
        })
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let id = session(ctx)?;
        let note = arg_str(&args, "note")?;
        let priority = args
            .get("priority")
            .and_then(Value::as_str)
            .map(str::to_string);
        let annotation = self
            .0
            .annotate(id, note, priority, None)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(
            "Studio annotation",
            serde_json::to_string_pretty(&annotation).unwrap_or_default(),
        ))
    }
}

#[async_trait]
impl Tool for StudioMerge {
    fn name(&self) -> &str {
        "studio_merge"
    }

    fn description(&self) -> &str {
        "Apply the isolated copy to the real source. Requires `confirm: true` and a user permission approval. A backup is created."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {"confirm": {"type": "boolean"}},
            "required": ["confirm"],
            "additionalProperties": false
        })
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let id = session(ctx)?;
        let confirm = arg_bool(&args, "confirm")?;
        if !confirm {
            return Err(ToolError::Failed(
                "studio_merge needs confirm=true after the user reviewed the diff".into(),
            ));
        }
        let changes = self
            .0
            .merge(id, true)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput {
            title: format!("Studio merged {} file(s)", changes.len()),
            output: serde_json::to_string_pretty(&changes).unwrap_or_default(),
            metadata: json!({"merged": changes.len()}),
        })
    }
}

pub fn register(registry: &mut ToolRegistry, manager: Arc<StudioManager>) {
    registry.register(Arc::new(StudioContext(manager.clone())));
    registry.register(Arc::new(StudioDiff(manager.clone())));
    registry.register(Arc::new(StudioPreview(manager.clone())));
    registry.register(Arc::new(StudioAnnotate(manager.clone())));
    registry.register(Arc::new(StudioMerge(manager)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcode_core::PermissionEngine;
    use rcode_schema::{PermissionRules, ProjectId, Session};

    #[tokio::test]
    async fn tools_resolve_the_studio_session_and_require_merge_confirmation() {
        let source = tempfile::tempdir().expect("source");
        std::fs::write(source.path().join("index.html"), "<html></html>").expect("html");
        std::fs::write(source.path().join("a.txt"), "one\n").expect("file");
        let cache = tempfile::tempdir().expect("cache");
        let manager = Arc::new(StudioManager::new(cache.path().to_path_buf()));
        let session = Session::new(
            ProjectId::new(),
            source.path().to_string_lossy().to_string(),
        );
        manager
            .start(&session, crate::StartStudio::default())
            .await
            .expect("start");
        let mut registry = ToolRegistry::new();
        register(&mut registry, manager.clone());
        let ctx = ToolContext {
            workspace: source.path().to_path_buf(),
            permissions: PermissionEngine::new(PermissionRules::default(), source.path()),
            cancel: tokio_util::sync::CancellationToken::new(),
            session_id: Some(session.id.to_string()),
        };
        let context = registry
            .get("studio_context")
            .expect("context tool")
            .execute(&ctx, json!({}))
            .await
            .expect("context");
        assert!(context.output.contains("Studio mode"));

        let workspace = manager
            .workspace(session.id.as_str())
            .await
            .expect("workspace");
        std::fs::write(workspace.join("a.txt"), "two\n").expect("edit");
        let diff = registry
            .get("studio_diff")
            .expect("diff")
            .execute(&ctx, json!({}))
            .await
            .expect("diff");
        assert!(diff.output.contains("two"));

        let refused = registry
            .get("studio_merge")
            .expect("merge")
            .execute(&ctx, json!({"confirm": false}))
            .await;
        assert!(refused.is_err());
        registry
            .get("studio_merge")
            .expect("merge")
            .execute(&ctx, json!({"confirm": true}))
            .await
            .expect("merge");
        assert_eq!(
            std::fs::read_to_string(source.path().join("a.txt")).expect("read"),
            "two\n"
        );
    }
}
