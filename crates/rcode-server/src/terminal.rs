//! Interactive PTY terminal for a session workspace.
//!
//! One WebSocket owns one PTY for its lifetime. Output is streamed as binary
//! frames; input, resize and kill arrive as JSON text frames. The shell runs in
//! the session workspace and is killed when the socket closes.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::response::Response;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::Value;

use crate::api::{ApiError, ApiResult};
use crate::AppState;

fn shell_program() -> String {
    if let Ok(shell) = std::env::var("RCODE_SHELL") {
        return shell;
    }
    #[cfg(windows)]
    {
        "powershell.exe".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())
    }
}

pub async fn terminal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    ws: WebSocketUpgrade,
) -> ApiResult<Response> {
    let id = rcode_schema::SessionId::parse(&id)
        .ok_or_else(|| ApiError::bad_request("invalid session id"))?;
    let session = state
        .store
        .get_session(&id)?
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    if session.read_only {
        return Err(ApiError::conflict(
            "session is read-only; adopt it before opening a terminal",
        ));
    }
    let workspace = std::path::PathBuf::from(&session.directory)
        .canonicalize()
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    if !workspace.is_dir() {
        return Err(ApiError::not_found("workspace directory not found"));
    }
    Ok(ws.on_upgrade(move |socket| run(socket, workspace)))
}

async fn run(socket: WebSocket, workspace: std::path::PathBuf) {
    let pty = match native_pty_system().openpty(PtySize {
        rows: 24,
        cols: 80,
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(pty) => pty,
        Err(_) => return,
    };
    let mut command = CommandBuilder::new(shell_program());
    command.cwd(&workspace);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    let child = match pty.slave.spawn_command(command) {
        Ok(child) => child,
        Err(_) => return,
    };
    drop(pty.slave);
    let master = pty.master;
    let mut reader = match master.try_clone_reader() {
        Ok(reader) => reader,
        Err(_) => return,
    };
    let mut writer = match master.take_writer() {
        Ok(writer) => writer,
        Err(_) => return,
    };
    let child: Arc<Mutex<Box<dyn Child + Send + Sync>>> = Arc::new(Mutex::new(child));
    let master: Arc<Mutex<Box<dyn MasterPty + Send>>> = Arc::new(Mutex::new(master));
    let (output_tx, mut output_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    if output_tx.send(buffer[..read].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut socket = socket;
    loop {
        tokio::select! {
            output = output_rx.recv() => {
                let Some(output) = output else { break };
                if socket.send(Message::Binary(output.into())).await.is_err() {
                    break;
                }
            }
            message = socket.recv() => {
                let Some(Ok(message)) = message else { break };
                match message {
                    Message::Text(text) => {
                        let Ok(value) = serde_json::from_str::<Value>(&text) else { continue };
                        match value.get("type").and_then(Value::as_str) {
                            Some("input") => {
                                if let Some(data) = value.get("data").and_then(Value::as_str) {
                                    let _ = writer.write_all(data.as_bytes());
                                    let _ = writer.flush();
                                }
                            }
                            Some("resize") => {
                                let cols = value.get("cols").and_then(Value::as_u64).unwrap_or(80) as u16;
                                let rows = value.get("rows").and_then(Value::as_u64).unwrap_or(24) as u16;
                                if let Ok(master) = master.lock() {
                                    let _ = master.resize(PtySize {
                                        rows: rows.max(2),
                                        cols: cols.max(2),
                                        pixel_width: 0,
                                        pixel_height: 0,
                                    });
                                }
                            }
                            Some("kill") => break,
                            _ => {}
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
        }
    }
    if let Ok(mut child) = child.lock() {
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(writer);
    drop(master);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn pty_runs_a_command_in_a_workspace() {
        let dir = tempfile::tempdir().expect("tmp");
        let pty = native_pty_system()
            .openpty(PtySize {
                rows: 12,
                cols: 60,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("pty");
        let mut command = CommandBuilder::new("sh");
        command.args(["-c", "printf hello-from-pty"]);
        command.cwd(dir.path());
        let mut child = pty.slave.spawn_command(command).expect("spawn");
        drop(pty.slave);
        let mut reader = pty.master.try_clone_reader().expect("reader");
        let mut output = String::new();
        reader.read_to_string(&mut output).expect("read");
        let _ = child.wait();
        assert!(output.contains("hello-from-pty"));
    }
}
