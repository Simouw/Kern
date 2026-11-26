use rcode_core::PermissionEngine;
use rcode_plugin::runtime::register_tools;
use rcode_plugin::{PluginManifest, PluginTool, PortabilitySheet};
use rcode_schema::PluginConfig;
use rcode_tools::{ToolContext, ToolRegistry};
use serde_json::json;

const PLUGIN: &str = r#"
const readline = require('readline');
const rl = readline.createInterface({ input: process.stdin });
function send(value) { process.stdout.write(JSON.stringify(value) + "\n"); }
rl.on('line', (line) => {
  const message = JSON.parse(line);
  if (message.method === 'shutdown') {
    send({ jsonrpc: '2.0', id: message.id, result: { ok: true } });
    process.exit(0);
  }
  if (message.method === 'tool') {
    send({ jsonrpc: '2.0', id: message.id, result: {
      output: 'echo:' + message.params.arguments.text,
      title: 'Echo'
    }});
    return;
  }
  send({ jsonrpc: '2.0', id: message.id, result: { ok: true } });
});
"#;

#[tokio::test]
async fn t3_plugin_registers_and_executes_a_tool() {
    let dir = tempfile::tempdir().expect("tmp");
    let script = dir.path().join("plugin.js");
    std::fs::write(&script, PLUGIN).expect("script");
    let manifest = PluginManifest {
        id: "demo".into(),
        name: "Demo".into(),
        version: "1.0.0".into(),
        runtime: "t3".into(),
        capabilities: vec!["fs:read:src".into()],
        portability: Some(PortabilitySheet {
            level: "t3".into(),
            justification: "Node bridge is required by the vendor SDK.".into(),
            tests: vec!["tool contract".into()],
            reviewed: "2026-11-26".into(),
        }),
        bridge_opt_in: true,
        entrypoint: vec!["node".into(), script.to_string_lossy().to_string()],
        tools: vec![PluginTool {
            name: "echo".into(),
            description: "Echo a string".into(),
            input_schema: json!({"type": "object", "properties": {"text": {"type": "string"}}}),
        }],
        hooks: Vec::new(),
    };
    let manifest_path = dir.path().join("manifest.json");
    std::fs::write(&manifest_path, serde_json::to_vec(&manifest).expect("json")).expect("manifest");
    let config = PluginConfig {
        id: "demo".into(),
        enabled: true,
        manifest: Some(manifest_path.to_string_lossy().to_string()),
        runtime: Some("t3".into()),
        capabilities: vec!["fs:read:src".into()],
        config: json!({}),
    };

    let mut registry = ToolRegistry::new();
    let report = register_tools(&mut registry, &[config], true, dir.path()).await;
    assert_eq!(report[0].1, Ok(1));
    let tool = registry.get("plugin__demo__echo").expect("tool");
    let ctx = ToolContext::new(
        dir.path(),
        PermissionEngine::new(Default::default(), dir.path()),
    );
    let output = tool
        .execute(&ctx, json!({"text": "hello"}))
        .await
        .expect("execute");
    assert_eq!(output.output, "echo:hello");
}
