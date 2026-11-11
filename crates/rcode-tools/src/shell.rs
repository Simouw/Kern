use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

use crate::{arg_bool, arg_str, arg_u64, Tool, ToolContext, ToolError, ToolOutput};

const MAX_OUTPUT: usize = 64 * 1024;
const DEFAULT_TIMEOUT_SECS: u64 = 120;
const MAX_TIMEOUT_SECS: u64 = 600;

pub struct ShellTool;

fn shell_program() -> String {
    if let Ok(shell) = std::env::var("RCODE_SHELL") {
        return shell;
    }
    #[cfg(windows)]
    {
        "powershell".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())
    }
}

#[async_trait]
impl Tool for ShellTool {
    fn name(&self) -> &str {
        "shell"
    }

    fn description(&self) -> &str {
        "Run a shell command in the workspace. Output is truncated at 64 KiB; timeouts kill the process group. This is the only tool that intentionally uses a shell."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": {"type": "string"},
                "timeout": {"type": "integer", "description": "Seconds, default 120, max 600"},
                "background": {"type": "boolean", "description": "Detach and return immediately"}
            },
            "required": ["command"],
            "additionalProperties": false
        })
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let command = arg_str(&args, "command")?;
        if command.trim().is_empty() {
            return Err(ToolError::InvalidArgs("command is empty".into()));
        }
        if command.contains('\0') {
            return Err(ToolError::InvalidArgs("command contains a NUL byte".into()));
        }
        if arg_bool(&args, "background")? {
            return spawn_background(ctx, &command);
        }
        let timeout = Duration::from_secs(
            arg_u64(&args, "timeout")?
                .unwrap_or(DEFAULT_TIMEOUT_SECS)
                .clamp(1, MAX_TIMEOUT_SECS),
        );
        let mut command_builder = Command::new(shell_program());
        #[cfg(windows)]
        command_builder.args(["-NoProfile", "-Command", &command]);
        #[cfg(not(windows))]
        command_builder.args(["-lc", &command]);
        command_builder
            .current_dir(&ctx.workspace)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        {
            // New process group so a timeout can kill the whole tree.
            command_builder.process_group(0);
        }
        let mut child = command_builder
            .spawn()
            .map_err(|error| ToolError::Failed(format!("cannot start shell: {error}")))?;
        let pid = child.id();
        let mut stdout = child.stdout.take();
        let mut stderr = child.stderr.take();

        let wait = async {
            let (out, err) = tokio::join!(read_capped(stdout.take()), read_capped(stderr.take()));
            let status = child.wait().await;
            (out, err, status)
        };

        let result = tokio::select! {
            _ = ctx.cancel.cancelled() => {
                kill_tree(pid).await;
                return Err(ToolError::Cancelled);
            }
            result = tokio::time::timeout(timeout, wait) => result,
        };

        match result {
            Err(_) => {
                kill_tree(pid).await;
                Err(ToolError::Timeout(timeout))
            }
            Ok((out, err, status)) => {
                let status = status.map_err(|error| ToolError::Failed(error.to_string()))?;
                let mut text = String::new();
                if !out.is_empty() {
                    text.push_str(&out);
                }
                if !err.is_empty() {
                    if !text.is_empty() {
                        text.push_str("\n[stderr]\n");
                    }
                    text.push_str(&err);
                }
                if text.trim().is_empty() {
                    text.push_str("(no output)");
                }
                let code = status.code();
                if !status.success() {
                    text.push_str(&format!(
                        "\n[exit {}]",
                        code.map(|code| code.to_string())
                            .unwrap_or_else(|| "signal".into())
                    ));
                }
                Ok(ToolOutput {
                    title: format!(
                        "Shell · {}",
                        command
                            .lines()
                            .next()
                            .unwrap_or("")
                            .chars()
                            .take(80)
                            .collect::<String>()
                    ),
                    output: text,
                    metadata: json!({"exit": code, "command": command}),
                })
            }
        }
    }
}

async fn read_capped<R>(reader: Option<R>) -> String
where
    R: AsyncRead + Unpin,
{
    let Some(mut reader) = reader else {
        return String::new();
    };
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk).await {
            Ok(0) => break,
            Ok(n) => {
                if buffer.len() >= MAX_OUTPUT {
                    break;
                }
                let take = n.min(MAX_OUTPUT - buffer.len());
                buffer.extend_from_slice(&chunk[..take]);
            }
            Err(_) => break,
        }
    }
    let mut text = String::from_utf8_lossy(&buffer).to_string();
    if text.len() >= MAX_OUTPUT {
        text.push_str("\n[truncated at 64 KiB]");
    }
    text
}

fn spawn_background(ctx: &ToolContext, command: &str) -> Result<ToolOutput, ToolError> {
    use std::process::Stdio as StdStdio;
    #[allow(unused_mut)]
    let mut builder = std::process::Command::new(shell_program());
    #[cfg(windows)]
    builder.args(["-NoProfile", "-Command", command]);
    #[cfg(not(windows))]
    builder.args(["-lc", command]);
    builder
        .current_dir(&ctx.workspace)
        .stdin(StdStdio::null())
        .stdout(StdStdio::null())
        .stderr(StdStdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        builder.process_group(0);
    }
    let child = builder
        .spawn()
        .map_err(|error| ToolError::Failed(format!("cannot start background shell: {error}")))?;
    Ok(ToolOutput {
        title: "Shell · background".into(),
        output: format!("started pid {}", child.id()),
        metadata: json!({"pid": child.id(), "background": true, "command": command}),
    })
}

async fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid else {
        return;
    };
    #[cfg(unix)]
    {
        // Safe, external kill: no unsafe code and it targets the whole group.
        let _ = tokio::process::Command::new("/bin/kill")
            .args(["-KILL", &format!("-{pid}")])
            .status()
            .await;
    }
    let _ = pid;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn runs_commands_without_argument_interpolation() {
        let dir = tempfile::tempdir().expect("tmp");
        let ctx = crate::tests::context(dir.path());
        let output = ShellTool
            .execute(&ctx, json!({"command": "printf 'hello'"}))
            .await
            .expect("shell");
        assert_eq!(output.output.trim(), "hello");
    }

    #[tokio::test]
    async fn captures_nonzero_exit() {
        let dir = tempfile::tempdir().expect("tmp");
        let ctx = crate::tests::context(dir.path());
        let output = ShellTool
            .execute(&ctx, json!({"command": "exit 3"}))
            .await
            .expect("shell");
        assert!(output.output.contains("[exit 3]"));
    }

    #[tokio::test]
    async fn timeout_kills_the_command() {
        let dir = tempfile::tempdir().expect("tmp");
        let ctx = crate::tests::context(dir.path());
        let error = ShellTool
            .execute(&ctx, json!({"command": "sleep 5", "timeout": 1}))
            .await
            .expect_err("timeout");
        assert!(matches!(error, ToolError::Timeout(_)));
    }
}
