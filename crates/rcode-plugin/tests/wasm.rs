use rcode_core::PermissionEngine;
use rcode_plugin::runtime::register_tools;
use rcode_plugin::{PluginManifest, PluginTool, PortabilitySheet};
use rcode_schema::PluginConfig;
use rcode_tools::{ToolContext, ToolRegistry};
use serde_json::json;

const WASM: &str = r#"
(module
  (memory (export "memory") 1)
  (data (i32.const 1024) "{\22output\22:\22wasm-echo\22}")
  (func (export "alloc") (param i32) (result i32) (i32.const 2048))
  (func (export "handle") (param i32 i32) (result i64)
    (i64.or
      (i64.shl (i64.const 1024) (i64.const 32))
      (i64.const 22))))
"#;

#[tokio::test]
async fn t1_wasm_plugin_registers_and_executes_a_tool() {
    let dir = tempfile::tempdir().expect("tmp");
    let wasm = dir.path().join("plugin.wat");
    std::fs::write(&wasm, WASM).expect("wasm");
    let manifest = PluginManifest {
        id: "wasm-demo".into(),
        name: "WASM Demo".into(),
        version: "1.0.0".into(),
        runtime: "t1".into(),
        capabilities: vec![],
        portability: Some(PortabilitySheet {
            level: "t1".into(),
            justification: "Pure WASM logic with no imports.".into(),
            tests: vec!["tool contract".into()],
            reviewed: "2026-11-27".into(),
        }),
        bridge_opt_in: false,
        entrypoint: vec![wasm.to_string_lossy().to_string()],
        tools: vec![PluginTool {
            name: "echo".into(),
            description: "Echo".into(),
            input_schema: json!({"type": "object"}),
        }],
        hooks: Vec::new(),
    };
    let manifest_path = dir.path().join("manifest.json");
    std::fs::write(&manifest_path, serde_json::to_vec(&manifest).expect("json")).expect("manifest");
    let config = PluginConfig {
        id: "wasm-demo".into(),
        enabled: true,
        manifest: Some(manifest_path.to_string_lossy().to_string()),
        runtime: Some("t1".into()),
        capabilities: vec![],
        config: json!({}),
    };
    let mut registry = ToolRegistry::new();
    let report = register_tools(&mut registry, &[config], false, dir.path()).await;
    assert_eq!(report[0].1, Ok(1));
    let tool = registry.get("plugin__wasm-demo__echo").expect("tool");
    let ctx = ToolContext::new(
        dir.path(),
        PermissionEngine::new(Default::default(), dir.path()),
    );
    let output = tool.execute(&ctx, json!({})).await.expect("execute");
    assert_eq!(output.output, "wasm-echo");
}
