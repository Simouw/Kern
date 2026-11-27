use rcode_core::PermissionEngine;
use rcode_plugin::runtime::register_tools;
use rcode_plugin::{PluginManifest, PluginTool, PortabilitySheet};
use rcode_schema::PluginConfig;
use rcode_tools::{ToolContext, ToolRegistry};
use serde_json::json;

const PLUGIN: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"tool"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"output":"native-echo"}}\n' "$id"
      ;;
    *'"method":"shutdown"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"ok":true}}\n' "$id"
      exit 0
      ;;
    *)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"ok":true}}\n' "$id"
      ;;
  esac
done
"#;

#[tokio::test]
async fn t0_native_plugin_registers_and_executes_a_tool() {
    let dir = tempfile::tempdir().expect("tmp");
    let script = dir.path().join("plugin.sh");
    std::fs::write(&script, PLUGIN).expect("script");
    let manifest = PluginManifest {
        id: "native-demo".into(),
        name: "Native Demo".into(),
        version: "1.0.0".into(),
        runtime: "t0".into(),
        capabilities: vec![],
        portability: Some(PortabilitySheet {
            level: "t0".into(),
            justification: "Native executable with a line-delimited JSON contract.".into(),
            tests: vec!["tool contract".into()],
            reviewed: "2026-11-27".into(),
        }),
        bridge_opt_in: false,
        entrypoint: vec!["/bin/sh".into(), script.to_string_lossy().to_string()],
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
        id: "native-demo".into(),
        enabled: true,
        manifest: Some(manifest_path.to_string_lossy().to_string()),
        runtime: Some("t0".into()),
        capabilities: vec![],
        config: json!({}),
    };
    let mut registry = ToolRegistry::new();
    let report = register_tools(&mut registry, &[config], false, dir.path()).await;
    assert_eq!(report[0].1, Ok(1));
    let tool = registry.get("plugin__native-demo__echo").expect("tool");
    let ctx = ToolContext::new(
        dir.path(),
        PermissionEngine::new(Default::default(), dir.path()),
    );
    let output = tool.execute(&ctx, json!({})).await.expect("execute");
    assert_eq!(output.output, "native-echo");
}
