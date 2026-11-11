use std::path::Path;

use async_trait::async_trait;
use serde_json::{json, Value};
use similar::TextDiff;

use crate::{arg_bool, arg_opt_str, arg_str, arg_u64, Tool, ToolContext, ToolError, ToolOutput};

const MAX_READ_LINES: usize = 4000;
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

// --------------------------------------------------------------------- read

pub struct ReadTool;

#[async_trait]
impl Tool for ReadTool {
    fn name(&self) -> &str {
        "read"
    }

    fn description(&self) -> &str {
        "Read a UTF-8 text file inside the workspace. Returns numbered lines. Use offset and limit for large files."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({
                "path": {"type": "string", "description": "Path relative to the workspace"},
                "offset": {"type": "integer", "description": "1-based first line"},
                "limit": {"type": "integer", "description": "Maximum number of lines"}
            }),
            &["path"],
        )
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = arg_str(&args, "path")?;
        let resolved = ctx.permissions.resolve(Path::new(&path))?;
        let bytes = tokio::fs::read(&resolved).await.map_err(|error| {
            ToolError::Io(format!("cannot read {}: {error}", resolved.display()))
        })?;
        if bytes.contains(&0) {
            return Err(ToolError::Failed(format!(
                "{} looks binary; this tool only reads text",
                resolved.display()
            )));
        }
        let text = String::from_utf8_lossy(&bytes);
        let offset = arg_u64(&args, "offset")?.unwrap_or(1).max(1) as usize;
        let limit = arg_u64(&args, "limit")?
            .map(|value| value as usize)
            .unwrap_or(MAX_READ_LINES)
            .min(MAX_READ_LINES);
        let mut out = String::new();
        let mut total = 0usize;
        for (index, line) in text.lines().enumerate() {
            total += 1;
            let number = index + 1;
            if number < offset || number >= offset + limit {
                continue;
            }
            out.push_str(&format!("{number}: {line}\n"));
            if out.len() > MAX_OUTPUT_BYTES {
                out.push_str("[truncated: output limit reached]\n");
                break;
            }
        }
        if total == 0 {
            return Ok(ToolOutput::text(format!("Read {path}"), "(empty file)"));
        }
        Ok(ToolOutput::text(
            format!("Read {path}"),
            format!("{out}\n({total} lines total)"),
        ))
    }
}

// -------------------------------------------------------------------- write

pub struct WriteTool;

#[async_trait]
impl Tool for WriteTool {
    fn name(&self) -> &str {
        "write"
    }

    fn description(&self) -> &str {
        "Create or fully replace a file inside the workspace. Fails if the path escapes the workspace."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({
                "path": {"type": "string"},
                "content": {"type": "string"}
            }),
            &["path", "content"],
        )
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = arg_str(&args, "path")?;
        let content = arg_str(&args, "content")?;
        let resolved = ctx.permissions.resolve_for_write(Path::new(&path))?;
        let existed = resolved.exists();
        if let Some(parent) = resolved.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&resolved, content.as_bytes()).await?;
        let metadata = resolved.metadata()?;
        Ok(ToolOutput {
            title: if existed {
                format!("Replaced {path}")
            } else {
                format!("Created {path}")
            },
            output: format!("{} bytes written to {}", metadata.len(), resolved.display()),
            metadata: json!({"path": resolved, "bytes": metadata.len(), "existed": existed}),
        })
    }
}

// --------------------------------------------------------------------- edit

pub struct EditTool;

#[async_trait]
impl Tool for EditTool {
    fn name(&self) -> &str {
        "edit"
    }

    fn description(&self) -> &str {
        "Replace an exact string in a file. By default `oldString` must occur exactly once; set replaceAll to replace every occurrence."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({
                "path": {"type": "string"},
                "oldString": {"type": "string", "description": "Exact text to find"},
                "newString": {"type": "string", "description": "Replacement text"},
                "replaceAll": {"type": "boolean", "description": "Replace every occurrence"}
            }),
            &["path", "oldString", "newString"],
        )
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = arg_str(&args, "path")?;
        let old = arg_str(&args, "oldString")?;
        let new = arg_str(&args, "newString")?;
        let replace_all = arg_bool(&args, "replaceAll")?;
        if old == new {
            return Err(ToolError::InvalidArgs(
                "oldString and newString are identical".into(),
            ));
        }
        let resolved = ctx.permissions.resolve(Path::new(&path))?;
        let original = tokio::fs::read_to_string(&resolved)
            .await
            .map_err(|error| {
                ToolError::Io(format!("cannot read {}: {error}", resolved.display()))
            })?;
        let count = original.matches(&old).count();
        match count {
            0 => {
                return Err(ToolError::Failed(format!(
                    "oldString not found in {path}; read the file and retry with exact text"
                )))
            }
            1 => {}
            n if !replace_all => {
                return Err(ToolError::Failed(format!(
                    "oldString occurs {n} times in {path}; add context to make it unique or set replaceAll=true"
                )))
            }
            _ => {}
        }
        let updated = if replace_all {
            original.replace(&old, &new)
        } else {
            original.replacen(&old, &new, 1)
        };
        tokio::fs::write(&resolved, updated.as_bytes()).await?;
        let diff = TextDiff::from_lines(&original, &updated)
            .unified_diff()
            .header(&format!("a/{path}"), &format!("b/{path}"))
            .to_string();
        Ok(ToolOutput {
            title: format!("Edited {path}"),
            output: diff.clone(),
            metadata: json!({"path": resolved, "replacements": count, "diff": diff}),
        })
    }
}

// -------------------------------------------------------------------- patch

pub struct PatchTool;

#[async_trait]
impl Tool for PatchTool {
    fn name(&self) -> &str {
        "patch"
    }

    fn description(&self) -> &str {
        "Apply a unified diff to one file. Supports @@ hunks with context lines; fails atomically if a hunk does not match."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({
                "path": {"type": "string"},
                "patch": {"type": "string", "description": "Unified diff (---/+++/@@)"}
            }),
            &["path", "patch"],
        )
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = arg_str(&args, "path")?;
        let patch = arg_str(&args, "patch")?;
        let resolved = ctx.permissions.resolve(Path::new(&path))?;
        let original = tokio::fs::read_to_string(&resolved).await?;
        let updated = apply_unified(&original, &patch)?;
        tokio::fs::write(&resolved, updated.as_bytes()).await?;
        let diff = TextDiff::from_lines(&original, &updated)
            .unified_diff()
            .header(&format!("a/{path}"), &format!("b/{path}"))
            .to_string();
        Ok(ToolOutput {
            title: format!("Patched {path}"),
            output: diff.clone(),
            metadata: json!({"path": resolved, "diff": diff}),
        })
    }
}

/// Minimal unified-diff applier. Kept dependency-free and strict: a hunk that
/// does not match the file aborts the whole patch (never a silent partial write).
pub fn apply_unified(original: &str, patch: &str) -> Result<String, ToolError> {
    #[derive(Debug)]
    struct Hunk {
        old_start: usize,
        lines: Vec<(char, String)>,
    }
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut current: Option<Hunk> = None;
    let mut seen_hunk = false;
    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix("@@") {
            let mut parts = rest.split_whitespace();
            let old = parts
                .next()
                .and_then(|value| value.trim_start_matches('-').split(',').next())
                .and_then(|value| value.parse::<usize>().ok())
                .ok_or_else(|| ToolError::InvalidArgs("malformed @@ header".into()))?;
            if let Some(hunk) = current.take() {
                hunks.push(hunk);
            }
            seen_hunk = true;
            current = Some(Hunk {
                old_start: old,
                lines: Vec::new(),
            });
            continue;
        }
        if !seen_hunk
            && (line.starts_with("---") || line.starts_with("+++") || line.starts_with("diff "))
        {
            continue;
        }
        if line == "\\ No newline at end of file" {
            continue;
        }
        if let Some(hunk) = current.as_mut() {
            let mut chars = line.chars();
            let marker = chars.next().unwrap_or(' ');
            if matches!(marker, ' ' | '+' | '-') {
                hunk.lines.push((marker, chars.collect()));
            }
        }
    }
    if let Some(hunk) = current {
        hunks.push(hunk);
    }
    if hunks.is_empty() {
        return Err(ToolError::InvalidArgs("patch contains no @@ hunk".into()));
    }

    let original_lines: Vec<&str> = original.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cursor = 0usize;
    for hunk in hunks {
        let target = hunk.old_start.saturating_sub(1);
        if target < cursor || target > original_lines.len() {
            return Err(ToolError::Failed(format!(
                "hunk starts at line {} which is out of order",
                hunk.old_start
            )));
        }
        while cursor < target {
            out.push(original_lines[cursor].to_string());
            cursor += 1;
        }
        for (marker, text) in hunk.lines {
            match marker {
                ' ' => {
                    if original_lines.get(cursor).map(|line| line.to_string()) != Some(text.clone())
                    {
                        return Err(ToolError::Failed(format!(
                            "hunk context mismatch at line {}: expected {:?}",
                            cursor + 1,
                            text
                        )));
                    }
                    out.push(text);
                    cursor += 1;
                }
                '-' => {
                    if original_lines.get(cursor).map(|line| line.to_string()) != Some(text.clone())
                    {
                        return Err(ToolError::Failed(format!(
                            "hunk removal mismatch at line {}: expected {:?}",
                            cursor + 1,
                            text
                        )));
                    }
                    cursor += 1;
                }
                '+' => out.push(text),
                _ => {}
            }
        }
    }
    while cursor < original_lines.len() {
        out.push(original_lines[cursor].to_string());
        cursor += 1;
    }
    let mut result = out.join("\n");
    if original.ends_with('\n') {
        result.push('\n');
    }
    Ok(result)
}

// --------------------------------------------------------------------- glob

pub struct GlobTool;

#[async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &str {
        "glob"
    }

    fn description(&self) -> &str {
        "Find files by glob pattern (e.g. `**/*.rs`), respecting .gitignore. Read-only."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({
                "pattern": {"type": "string"},
                "path": {"type": "string", "description": "Directory to search, defaults to workspace"}
            }),
            &["pattern"],
        )
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let pattern = arg_str(&args, "pattern")?;
        let base = match arg_opt_str(&args, "path")? {
            Some(path) => ctx.permissions.resolve(Path::new(&path))?,
            None => ctx.permissions.resolve(Path::new("."))?,
        };
        let glob = globset::Glob::new(&pattern)
            .map_err(|error| ToolError::InvalidArgs(format!("bad glob: {error}")))?
            .compile_matcher();
        let root = base.clone();
        let matches = tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for entry in ignore::WalkBuilder::new(&root)
                .hidden(false)
                .git_ignore(true)
                .max_depth(Some(32))
                .build()
                .flatten()
            {
                if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                    continue;
                }
                let path = entry.path();
                let relative = path.strip_prefix(&root).unwrap_or(path);
                if glob.is_match(relative) {
                    found.push(relative.to_string_lossy().to_string());
                    if found.len() >= 500 {
                        break;
                    }
                }
            }
            found.sort();
            found
        })
        .await
        .map_err(|error| ToolError::Failed(error.to_string()))?;
        if matches.is_empty() {
            return Ok(ToolOutput::text(format!("Glob {pattern}"), "No matches."));
        }
        Ok(ToolOutput::text(
            format!("Glob {pattern} ({} matches)", matches.len()),
            matches.join("\n"),
        ))
    }
}

// --------------------------------------------------------------------- grep

pub struct GrepTool;

#[async_trait]
impl Tool for GrepTool {
    fn name(&self) -> &str {
        "grep"
    }

    fn description(&self) -> &str {
        "Search file contents with a regular expression, respecting .gitignore. Read-only."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({
                "pattern": {"type": "string"},
                "path": {"type": "string"},
                "include": {"type": "string", "description": "Glob filter for file names, e.g. **/*.rs"}
            }),
            &["pattern"],
        )
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let pattern = arg_str(&args, "pattern")?;
        let include = arg_opt_str(&args, "include")?;
        let base = match arg_opt_str(&args, "path")? {
            Some(path) => ctx.permissions.resolve(Path::new(&path))?,
            None => ctx.permissions.resolve(Path::new("."))?,
        };
        let regex = regex::Regex::new(&pattern)
            .map_err(|error| ToolError::InvalidArgs(format!("bad regex: {error}")))?;
        let include = include
            .map(|glob| {
                globset::Glob::new(&glob)
                    .map(|glob| glob.compile_matcher())
                    .map_err(|error| ToolError::InvalidArgs(format!("bad include glob: {error}")))
            })
            .transpose()?;
        let root = base.clone();
        let lines = tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for entry in ignore::WalkBuilder::new(&root)
                .hidden(false)
                .git_ignore(true)
                .build()
                .flatten()
            {
                if !entry
                    .file_type()
                    .map(|kind| kind.is_file())
                    .unwrap_or(false)
                {
                    continue;
                }
                let path = entry.path();
                let relative = path.strip_prefix(&root).unwrap_or(path);
                if let Some(include) = &include {
                    if !include.is_match(relative) {
                        continue;
                    }
                }
                let Ok(bytes) = std::fs::read(path) else {
                    continue;
                };
                if bytes.contains(&0) || bytes.len() > 2 * 1024 * 1024 {
                    continue;
                }
                let text = String::from_utf8_lossy(&bytes);
                for (number, line) in text.lines().enumerate() {
                    if regex.is_match(line) {
                        found.push(format!(
                            "{}:{}: {}",
                            relative.display(),
                            number + 1,
                            line.chars().take(400).collect::<String>()
                        ));
                        if found.len() >= 200 {
                            return found;
                        }
                    }
                }
            }
            found
        })
        .await
        .map_err(|error| ToolError::Failed(error.to_string()))?;
        if lines.is_empty() {
            return Ok(ToolOutput::text(format!("Grep {pattern}"), "No matches."));
        }
        Ok(ToolOutput::text(
            format!("Grep {pattern} ({} matches)", lines.len()),
            lines.join("\n"),
        ))
    }
}

// --------------------------------------------------------------------- list

pub struct ListTool;

#[async_trait]
impl Tool for ListTool {
    fn name(&self) -> &str {
        "list"
    }

    fn description(&self) -> &str {
        "List a directory (one level) inside the workspace. Read-only."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({"path": {"type": "string", "description": "Defaults to the workspace root"}}),
            &[],
        )
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let relative = arg_opt_str(&args, "path")?.unwrap_or_else(|| ".".into());
        let resolved = ctx.permissions.resolve(Path::new(&relative))?;
        let mut entries = Vec::new();
        let mut reader = tokio::fs::read_dir(&resolved).await?;
        while let Some(entry) = reader.next_entry().await? {
            let metadata = entry.metadata().await?;
            let name = entry.file_name().to_string_lossy().to_string();
            entries.push(if metadata.is_dir() {
                format!("{name}/")
            } else {
                name
            });
        }
        entries.sort();
        if entries.is_empty() {
            return Ok(ToolOutput::text(
                format!("List {relative}"),
                "(empty directory)",
            ));
        }
        Ok(ToolOutput::text(
            format!("List {relative} ({} entries)", entries.len()),
            entries.join("\n"),
        ))
    }
}

// --------------------------------------------------------------------- todo

pub struct TodoTool;

#[async_trait]
impl Tool for TodoTool {
    fn name(&self) -> &str {
        "todo"
    }

    fn description(&self) -> &str {
        "Read or replace the session task list. Stored in `.rcode/todos.json` inside the workspace."
    }

    fn parameters(&self) -> Value {
        schema(
            json!({
                "todos": {
                    "type": "array",
                    "description": "Full replacement list; omit to read the current list",
                    "items": {
                        "type": "object",
                        "properties": {
                            "content": {"type": "string"},
                            "status": {"type": "string", "enum": ["pending", "in_progress", "completed"]}
                        },
                        "required": ["content", "status"]
                    }
                }
            }),
            &[],
        )
    }

    fn mutating(&self) -> bool {
        true
    }

    async fn execute(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let path = ctx.workspace.join(".rcode/todos.json");
        let Some(todos) = args.get("todos").filter(|value| value.is_array()) else {
            let current = tokio::fs::read_to_string(&path)
                .await
                .unwrap_or_else(|_| "[]".into());
            return Ok(ToolOutput::text("Todos", current));
        };
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let text = serde_json::to_string_pretty(todos)
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        tokio::fs::write(&path, text.as_bytes()).await?;
        Ok(ToolOutput::text("Todos updated", text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ctx_for(dir: &Path) -> ToolContext {
        crate::tests::context(dir)
    }

    #[tokio::test]
    async fn read_write_edit_round_trip() {
        let dir = tempfile::tempdir().expect("tmp");
        let ctx = ctx_for(dir.path());
        WriteTool
            .execute(
                &ctx,
                json!({"path": "src/a.txt", "content": "one\ntwo\nthree\n"}),
            )
            .await
            .expect("write");
        let read = ReadTool
            .execute(&ctx, json!({"path": "src/a.txt", "offset": 2, "limit": 1}))
            .await
            .expect("read");
        assert!(read.output.contains("2: two"));
        assert!(!read.output.contains("1: one"));

        EditTool
            .execute(
                &ctx,
                json!({"path": "src/a.txt", "oldString": "two", "newString": "TWO"}),
            )
            .await
            .expect("edit");
        let content = std::fs::read_to_string(dir.path().join("src/a.txt")).expect("content");
        assert_eq!(content, "one\nTWO\nthree\n");
    }

    #[tokio::test]
    async fn edit_requires_unique_match_unless_replace_all() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("a.txt"), "x x x").expect("file");
        let ctx = ctx_for(dir.path());
        let error = EditTool
            .execute(
                &ctx,
                json!({"path": "a.txt", "oldString": "x", "newString": "y"}),
            )
            .await
            .expect_err("ambiguous");
        assert!(error.to_string().contains("3 times"));
        EditTool
            .execute(
                &ctx,
                json!({"path": "a.txt", "oldString": "x", "newString": "y", "replaceAll": true}),
            )
            .await
            .expect("replace all");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("a.txt")).expect("file"),
            "y y y"
        );
    }

    #[tokio::test]
    async fn tools_reject_escapes_and_sensitive_files() {
        let dir = tempfile::tempdir().expect("tmp");
        let ctx = ctx_for(dir.path());
        let escape = ReadTool
            .execute(&ctx, json!({"path": "../outside"}))
            .await
            .expect_err("escape");
        assert!(escape.to_string().contains("traversal"));
        std::fs::write(dir.path().join(".env"), "SECRET=1").expect("env");
        let sensitive = ReadTool
            .execute(&ctx, json!({"path": ".env"}))
            .await
            .expect_err("sensitive");
        assert!(sensitive.to_string().contains("sensitive"));
    }

    #[tokio::test]
    async fn glob_and_grep_respect_patterns() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("src")).expect("dir");
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").expect("file");
        std::fs::write(dir.path().join("src/lib.rs"), "pub fn x() {}\n").expect("file");
        let ctx = ctx_for(dir.path());
        let glob = GlobTool
            .execute(&ctx, json!({"pattern": "**/*.rs"}))
            .await
            .expect("glob");
        assert!(glob.output.contains("src/main.rs"));
        let grep = GrepTool
            .execute(&ctx, json!({"pattern": "fn main", "include": "**/*.rs"}))
            .await
            .expect("grep");
        assert!(grep.output.contains("src/main.rs:1"));
    }

    #[test]
    fn unified_patch_applies_and_rejects_mismatch() {
        let original = "a\nb\nc\nd\n";
        let patch = "--- a/x\n+++ b/x\n@@ -2,3 +2,3 @@\n b\n-c\n+C\n d\n";
        assert_eq!(
            apply_unified(original, patch).expect("patch"),
            "a\nb\nC\nd\n"
        );
        let bad = "@@ -2,2 +2,2 @@\n b\n-zzz\n+X\n";
        assert!(apply_unified(original, bad).is_err());
    }
}
