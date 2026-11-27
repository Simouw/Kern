//! T2 QuickJS runtime.
//!
//! The plugin script defines a global `handle(inputJson)` returning a JSON
//! string. The host provides no filesystem, network or process APIs; the runtime
//! has a memory cap, stack cap and a wall-clock interrupt.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use rcode_tools::{Tool, ToolContext, ToolError, ToolOutput};
use rquickjs::{Context, Function, Runtime};
use serde_json::Value;

use crate::PluginTool;

pub struct QuickJsPluginRuntime {
    script: PathBuf,
}

impl QuickJsPluginRuntime {
    pub fn start(script: impl Into<PathBuf>) -> Self {
        Self {
            script: script.into(),
        }
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<ToolOutput, ToolError> {
        let script = self.script.clone();
        let name = name.to_string();
        tokio::task::spawn_blocking(move || {
            let source = std::fs::read_to_string(&script)
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            let runtime = Runtime::new().map_err(|error| ToolError::Failed(error.to_string()))?;
            runtime.set_memory_limit(64 * 1024 * 1024);
            runtime.set_max_stack_size(512 * 1024);
            let deadline = Instant::now() + Duration::from_secs(5);
            runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
            let context =
                Context::full(&runtime).map_err(|error| ToolError::Failed(error.to_string()))?;
            context.with(|ctx| {
                ctx.eval::<(), _>(source.as_bytes())
                    .map_err(|error| ToolError::Failed(error.to_string()))?;
                let handle: Function = ctx
                    .globals()
                    .get("handle")
                    .map_err(|error| ToolError::Failed(error.to_string()))?;
                let request = serde_json::to_string(&serde_json::json!({
                    "tool": name,
                    "arguments": arguments,
                }))
                .map_err(|error| ToolError::Failed(error.to_string()))?;
                let response: String = handle
                    .call((request,))
                    .map_err(|error| ToolError::Failed(error.to_string()))?;
                let value: Value = serde_json::from_str(&response)
                    .map_err(|error| ToolError::Failed(error.to_string()))?;
                Ok(ToolOutput {
                    title: value
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("QuickJS plugin")
                        .to_string(),
                    output: value
                        .get("output")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    metadata: value.get("metadata").cloned().unwrap_or(Value::Null),
                })
            })
        })
        .await
        .map_err(|error| ToolError::Failed(error.to_string()))?
    }
}

pub struct QuickJsToolAdapter {
    runtime: Arc<QuickJsPluginRuntime>,
    name: String,
    call_name: String,
    description: String,
    schema: Value,
}

impl QuickJsToolAdapter {
    pub fn new(runtime: Arc<QuickJsPluginRuntime>, plugin_id: &str, tool: &PluginTool) -> Self {
        Self {
            runtime,
            name: format!(
                "plugin__{}__{}",
                plugin_id.replace(['/', '.', ':'], "_"),
                tool.name
            ),
            call_name: tool.name.clone(),
            description: tool.description.clone(),
            schema: if tool.input_schema.is_null() {
                serde_json::json!({"type": "object"})
            } else {
                tool.input_schema.clone()
            },
        }
    }
}

#[async_trait]
impl Tool for QuickJsToolAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn parameters(&self) -> Value {
        self.schema.clone()
    }

    async fn execute(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        self.runtime.call_tool(&self.call_name, args).await
    }
}
