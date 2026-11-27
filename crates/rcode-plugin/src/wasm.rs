//! T1 WASM runtime.
//!
//! ABI: the guest exports `memory`, `alloc(len) -> ptr` and
//! `handle(ptr, len) -> i64`, where the result packs the response pointer in the
//! high 32 bits and its length in the low 32 bits. No WASI imports are provided,
//! so the guest has no filesystem, network or environment access.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use rcode_tools::{Tool, ToolContext, ToolError, ToolOutput};
use serde_json::Value;
use wasmtime::{Config, Engine, Linker, Module, Store};

use crate::{PluginManifest, PluginTool};

#[derive(Debug, thiserror::Error)]
pub enum WasmPluginError {
    #[error("wasm: {0}")]
    Wasm(#[from] wasmtime::Error),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub struct WasmPluginRuntime {
    engine: Engine,
    module: Module,
}

impl WasmPluginRuntime {
    pub fn start(
        manifest: &PluginManifest,
        workspace: &std::path::Path,
    ) -> Result<Self, WasmPluginError> {
        let path = manifest
            .entrypoint
            .first()
            .ok_or_else(|| WasmPluginError::Protocol("T1 plugin has no .wasm path".into()))?;
        let path = PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            workspace.join(path)
        };
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config)?;
        let module = Module::from_file(&engine, path)?;
        Ok(Self { engine, module })
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<ToolOutput, ToolError> {
        let engine = self.engine.clone();
        let module = self.module.clone();
        let name = name.to_string();
        tokio::task::spawn_blocking(move || {
            let mut store = Store::new(&engine, ());
            store
                .set_fuel(50_000_000)
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            let linker = Linker::new(&engine);
            let instance = linker
                .instantiate(&mut store, &module)
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            let memory = instance
                .get_memory(&mut store, "memory")
                .ok_or_else(|| ToolError::Failed("WASM plugin has no exported memory".into()))?;
            let alloc = instance
                .get_typed_func::<i32, i32>(&mut store, "alloc")
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            let handle = instance
                .get_typed_func::<(i32, i32), i64>(&mut store, "handle")
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            let request = serde_json::to_vec(&serde_json::json!({
                "tool": name,
                "arguments": arguments,
            }))
            .map_err(|error| ToolError::Failed(error.to_string()))?;
            let ptr = alloc
                .call(&mut store, request.len() as i32)
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            if ptr < 0 {
                return Err(ToolError::Failed(
                    "WASM alloc returned a negative pointer".into(),
                ));
            }
            memory
                .write(&mut store, ptr as usize, &request)
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            let packed = handle
                .call(&mut store, (ptr, request.len() as i32))
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            let response_ptr = (packed >> 32) as u32 as usize;
            let response_len = (packed & 0xffff_ffff) as u32 as usize;
            let data = memory.data(&store);
            let end = response_ptr
                .checked_add(response_len)
                .filter(|end| *end <= data.len())
                .ok_or_else(|| ToolError::Failed("WASM response is out of bounds".into()))?;
            let value: Value = serde_json::from_slice(&data[response_ptr..end])
                .map_err(|error| ToolError::Failed(error.to_string()))?;
            Ok(ToolOutput {
                title: value
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("WASM plugin")
                    .to_string(),
                output: value
                    .get("output")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                metadata: value.get("metadata").cloned().unwrap_or(Value::Null),
            })
        })
        .await
        .map_err(|error| ToolError::Failed(error.to_string()))?
    }
}

pub struct WasmToolAdapter {
    runtime: Arc<WasmPluginRuntime>,
    name: String,
    call_name: String,
    description: String,
    schema: Value,
}

impl WasmToolAdapter {
    pub fn new(runtime: Arc<WasmPluginRuntime>, plugin_id: &str, tool: &PluginTool) -> Self {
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
impl Tool for WasmToolAdapter {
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
