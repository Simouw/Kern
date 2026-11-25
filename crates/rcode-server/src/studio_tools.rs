//! Studio tools exposed to the agent only when a studio state exists.
//!
//! The tools resolve the session from [`rcode_tools::ToolContext::session_id`].
//! They read attachments, report the live preview and inventory the project.

use std::sync::Arc;

use async_trait::async_trait;
use rcode_tools::{arg_str, Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};
use serde_json::{json, Value};

use crate::studio::StudioManager;

fn session(ctx: &ToolContext) -> Result<&str, ToolError> {
    ctx.session_id
        .as_deref()
        .ok_or_else(|| ToolError::Failed("no studio session in this run".into()))
}

pub struct StudioContext(Arc<StudioManager>);
pub struct StudioAttachments(Arc<StudioManager>);
pub struct StudioPreview(Arc<StudioManager>);
pub struct StudioAnnotate(Arc<StudioManager>);
pub struct RecrafterScan(Arc<StudioManager>);

#[async_trait]
impl Tool for StudioContext {
    fn name(&self) -> &str {
        "studio_context"
    }

    fn description(&self) -> &str {
        "Read the current Studio state: real project directory, selection and pending attachments. Read-only."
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
impl Tool for StudioAttachments {
    fn name(&self) -> &str {
        "studio_attachments"
    }

    fn description(&self) -> &str {
        "List the selections and comments waiting in the user's composer. Read-only."
    }

    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    }

    async fn execute(&self, ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
        let id = session(ctx)?;
        let attachments = self
            .0
            .attachments(id)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput {
            title: format!("Studio attachments · {}", attachments.len()),
            output: serde_json::to_string_pretty(&attachments).unwrap_or_default(),
            metadata: json!({"attachments": attachments.len()}),
        })
    }
}

#[async_trait]
impl Tool for StudioPreview {
    fn name(&self) -> &str {
        "studio_preview"
    }

    fn description(&self) -> &str {
        "Report the Studio preview URL, project directory and dev-server upstream."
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
                "project": info.source,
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
        "Attach a note to the current Studio selection. The note is shown to the user in the composer, not silently applied."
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
        let attachment = self
            .0
            .annotate(id, note, priority, None)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(
            "Studio attachment",
            serde_json::to_string_pretty(&attachment).unwrap_or_default(),
        ))
    }
}

#[async_trait]
impl Tool for RecrafterScan {
    fn name(&self) -> &str {
        "recrafter_scan"
    }

    fn description(&self) -> &str {
        "Inventory a web project (framework, package manager, scripts, routes, components, assets) without running it. Read-only."
    }

    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    }

    async fn execute(&self, ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
        let id = session(ctx)?;
        let report = self
            .0
            .recrafter(id)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        Ok(ToolOutput::text(
            format!(
                "Recrafter · {} · {} route(s)",
                report
                    .frameworks
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "web".into()),
                report.routes.len()
            ),
            serde_json::to_string_pretty(&report).unwrap_or_default(),
        ))
    }
}

pub fn register(registry: &mut ToolRegistry, manager: Arc<StudioManager>) {
    registry.register(Arc::new(StudioContext(manager.clone())));
    registry.register(Arc::new(StudioAttachments(manager.clone())));
    registry.register(Arc::new(StudioPreview(manager.clone())));
    registry.register(Arc::new(StudioAnnotate(manager.clone())));
    registry.register(Arc::new(RecrafterScan(manager)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcode_core::PermissionEngine;
    use rcode_schema::{PermissionRules, ProjectId, Session};

    async fn context() -> (Arc<StudioManager>, Session, ToolContext, tempfile::TempDir) {
        let source = tempfile::tempdir().expect("source");
        std::fs::write(source.path().join("index.html"), "<html></html>").expect("html");
        std::fs::write(
            source.path().join("package.json"),
            r#"{"name":"demo","dependencies":{"react":"18"}}"#,
        )
        .expect("package");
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
        let ctx = ToolContext {
            workspace: source.path().to_path_buf(),
            permissions: PermissionEngine::new(PermissionRules::default(), source.path()),
            cancel: tokio_util::sync::CancellationToken::new(),
            session_id: Some(session.id.to_string()),
            subagent: None,
            depth: 0,
        };
        (manager, session, ctx, source)
    }

    #[tokio::test]
    async fn tools_read_context_attachments_and_recrafter() {
        let (manager, _session, ctx, _source) = context().await;
        let mut registry = ToolRegistry::new();
        register(&mut registry, manager);
        let context = registry
            .get("studio_context")
            .expect("context tool")
            .execute(&ctx, json!({}))
            .await
            .expect("context");
        assert!(context.output.contains("# Studio"));

        let report = registry
            .get("recrafter_scan")
            .expect("scan")
            .execute(&ctx, json!({}))
            .await
            .expect("scan");
        assert!(report.output.contains("demo"));
    }
}
