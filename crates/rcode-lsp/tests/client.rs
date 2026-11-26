use std::time::Duration;

use rcode_lsp::LspClient;

const SERVER: &str = r#"
import json, sys

def read_message():
    length = None
    while True:
        line = sys.stdin.buffer.readline()
        if not line:
            return None
        line = line.decode().strip()
        if not line:
            break
        if line.lower().startswith("content-length:"):
            length = int(line.split(":", 1)[1].strip())
    if length is None:
        return None
    return json.loads(sys.stdin.buffer.read(length))

def send(value):
    body = json.dumps(value).encode()
    sys.stdout.buffer.write(f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
    sys.stdout.buffer.flush()

while True:
    message = read_message()
    if message is None:
        break
    if "id" in message:
        method = message.get("method")
        if method == "initialize":
            send({"jsonrpc": "2.0", "id": message["id"], "result": {"capabilities": {"hoverProvider": True}}})
        elif method == "textDocument/hover":
            send({"jsonrpc": "2.0", "id": message["id"], "result": {"contents": {"kind": "plaintext", "value": "hover ok"}}})
        elif method == "textDocument/definition":
            send({"jsonrpc": "2.0", "id": message["id"], "result": []})
        elif method == "textDocument/references":
            send({"jsonrpc": "2.0", "id": message["id"], "result": []})
        else:
            send({"jsonrpc": "2.0", "id": message["id"], "result": None})
    elif message.get("method") == "textDocument/didOpen":
        uri = message["params"]["textDocument"]["uri"]
        send({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {
            "uri": uri,
            "diagnostics": [{
                "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}},
                "severity": 1,
                "source": "mock-lsp",
                "message": "mock diagnostic"
            }]
        }})
    elif message.get("method") == "exit":
        break
"#;

#[tokio::test]
async fn client_initializes_opens_diagnostics_and_queries_hover() {
    let dir = tempfile::tempdir().expect("tmp");
    let script = dir.path().join("mock_lsp.py");
    std::fs::write(&script, SERVER).expect("script");
    let file = dir.path().join("main.rs");
    std::fs::write(&file, "fn main() {}\n").expect("file");

    let client = LspClient::start(
        &["python3".to_string(), script.to_string_lossy().to_string()],
        dir.path(),
        "rust",
    )
    .await
    .expect("start");
    client.open(&file).await.expect("open");

    let mut diagnostics = std::collections::HashMap::new();
    for _ in 0..100 {
        diagnostics = client.diagnostics().await;
        if !diagnostics.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let entries = diagnostics.values().next().expect("diagnostics");
    assert_eq!(entries[0]["message"], "mock diagnostic");

    let hover = client.hover(&file, 0, 0).await.expect("hover");
    assert_eq!(hover["contents"]["value"], "hover ok");
    let definition = client.definition(&file, 0, 0).await.expect("definition");
    assert_eq!(definition, serde_json::json!([]));
    client.stop().await;
}
