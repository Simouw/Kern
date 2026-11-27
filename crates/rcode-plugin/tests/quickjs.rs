use rcode_core::PermissionEngine;
use rcode_plugin::runtime::register_tools;
use rcode_plugin::{PluginManifest, PluginTool, PortabilitySheet};
use rcode_schema::PluginConfig;
use rcode_tools::{ToolContext, ToolRegistry};
use serde_json::json;

const PLUGIN: &str = r#"
function handle(input) {
  const request = JSON.parse(input);
  return JSON.stringify({ output: "quickjs-echo", title: request.tool });
}
"#;

#[tokio::test]
async fn t2_quickjs_plugin_registers_and_executes_a_tool() {
    let dir = tempfile::tempdir().expect("tmp");
    let script = dir.path().join("plugin.js");
    std::fs::write(&script, PLUGIN).expect("script");
    let manifest = PluginManifest {
        id: "qjs-demo".into(),
        name: "QuickJS Demo".into(),
        version: "1.0.0".into(),
        runtime: "t2".into(),
        capabilities: vec![],
        portability: Some(PortabilitySheet {
            level: "t2".into(),
            justification: "Pure JS with no native or I/O dependencies.".into(),
            tests: vec!["tool contract".into()],
            reviewed: "2026-11-27".into(),
        }),
        bridge_opt_in: false,
        entrypoint: vec![script.to_string_lossy().to_string()],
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
        id: "qjs-demo".into(),
        enabled: true,
        manifest: Some(manifest_path.to_string_lossy().to_string()),
        runtime: Some("t2".into()),
        capabilities: vec![],
        config: json!({}),
    };
    let mut registry = ToolRegistry::new();
    let report = register_tools(&mut registry, &[config], false, dir.path()).await;
    assert_eq!(report[0].1, Ok(1));
    let tool = registry.get("plugin__qjs-demo__echo").expect("tool");
    let ctx = ToolContext::new(
        dir.path(),
        PermissionEngine::new(Default::default(), dir.path()),
    );
    let output = tool.execute(&ctx, json!({})).await.expect("execute");
    assert_eq!(output.output, "quickjs-echo");
}
