//! Read-only import of an existing OpenCode v2 database.
//!
//! The source is opened with `SQLITE_OPEN_READ_ONLY`; it is never modified.
//! Credentials are *never* copied: only their presence is reported. A user must
//! re-authenticate so secrets land in the OS keyring through R-Code itself.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rcode_schema::{
    Message, MessageId, Part, PartData, PartId, Project, ProjectId, Role, Session, SessionId,
    Tokens, ToolStatus,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::Value;

use crate::{Error, Result, Store};

#[derive(Clone, Debug)]
pub struct ImportOptions {
    /// Report credential presence (never imports secrets).
    pub report_credentials: bool,
    /// Import sessions flagged read-only (the safe default).
    pub read_only_sessions: bool,
    /// Optional project worktree prefix filter.
    pub only_project: Option<String>,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            report_credentials: true,
            read_only_sessions: true,
            only_project: None,
        }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub dry_run: bool,
    pub projects: usize,
    pub sessions: usize,
    pub messages: usize,
    pub parts: usize,
    pub credentials_detected: usize,
    pub conflicts: Vec<String>,
    pub skipped: Vec<String>,
}

impl std::fmt::Display for ImportReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "OpenCode import ({})",
            if self.dry_run { "dry run" } else { "applied" }
        )?;
        writeln!(f, "  projects:            {}", self.projects)?;
        writeln!(f, "  sessions:            {}", self.sessions)?;
        writeln!(f, "  messages:            {}", self.messages)?;
        writeln!(f, "  parts:               {}", self.parts)?;
        writeln!(f, "  credentials found:   {}", self.credentials_detected)?;
        for conflict in &self.conflicts {
            writeln!(f, "  conflict: {conflict}")?;
        }
        for skipped in &self.skipped {
            writeln!(f, "  skipped:  {skipped}")?;
        }
        Ok(())
    }
}

/// Default OpenCode data paths (`$XDG_DATA_HOME/opencode` or `~/.local/share/opencode`).
pub fn default_source_db() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
        })?;
    let path = data.join("opencode/opencode.db");
    path.exists().then_some(path)
}

/// Default OpenCode config file, used only by the migration command.
pub fn default_source_config() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    let path = config.join("opencode/opencode.json");
    path.exists().then_some(path)
}

fn open_source(path: &Path) -> Result<Connection> {
    if !path.exists() {
        return Err(Error::NotFound(path.display().to_string()));
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(conn)
}

fn has_table(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1",
        [name],
        |_| Ok(()),
    )
    .optional()
    .ok()
    .flatten()
    .is_some()
}

/// Reads the source and produces a report without touching the destination.
pub fn inspect(path: &Path) -> Result<ImportReport> {
    let conn = open_source(path)?;
    let mut report = ImportReport {
        dry_run: true,
        ..Default::default()
    };
    if !has_table(&conn, "session_v2") {
        let hint = if has_table(&conn, "session") {
            "source uses the OpenCode v1 schema; migrate it with OpenCode first"
        } else {
            "source does not look like an OpenCode database (missing session_v2)"
        };
        report.skipped.push(hint.to_string());
        return Ok(report);
    }
    report.projects = count(&conn, "project")?;
    report.sessions = count(&conn, "session_v2")?;
    report.messages = count(&conn, "session_message")?;
    report.parts = count(&conn, "session_part")?;
    if has_table(&conn, "credential") {
        report.credentials_detected = count(&conn, "credential")?;
        if report.credentials_detected > 0 {
            report.skipped.push(
                "credentials are not copied; reconnect the providers in R-Code to store them in the OS keyring"
                    .into(),
            );
        }
    }
    Ok(report)
}

fn count(conn: &Connection, table: &str) -> Result<usize> {
    Ok(
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get::<_, i64>(0)
        })? as usize,
    )
}

/// Copies projects, sessions, messages and parts into `store`.
pub fn apply(store: &Store, path: &Path, options: &ImportOptions) -> Result<ImportReport> {
    let source = open_source(path)?;
    let inspected = inspect(path)?;
    let mut report = ImportReport {
        dry_run: false,
        credentials_detected: inspected.credentials_detected,
        skipped: inspected.skipped.clone(),
        ..Default::default()
    };

    if !has_table(&source, "session_v2") {
        return Ok(report);
    }

    // ---- projects
    {
        let mut stmt = source.prepare(
            "SELECT id, worktree, vcs, name, icon_color, time_created, time_updated, time_active, time_archived
             FROM project",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Project {
                id: ProjectId(row.get(0)?),
                worktree: row.get(1)?,
                vcs: row.get(2)?,
                name: row.get(3)?,
                icon_color: row.get(4)?,
                icon: None,
                instructions: None,
                default_model: None,
                default_agent: None,
                directories: Vec::new(),
                time_created: row.get(5)?,
                time_updated: row.get(6)?,
                time_active: row.get(7)?,
                time_archived: row.get(8)?,
            })
        })?;
        for project in rows {
            let mut project = project?;
            if let Some(filter) = &options.only_project {
                if !project.worktree.starts_with(filter.as_str()) {
                    continue;
                }
            }
            if store.get_project(&project.id)?.is_some() {
                report
                    .conflicts
                    .push(format!("project {} already exists", project.id));
                continue;
            }
            project.directories = vec![project.worktree.clone()];
            store.upsert_project(&project)?;
            report.projects += 1;
        }
    }

    // ---- sessions
    {
        let mut stmt = source.prepare(
            "SELECT id, project_id, parent_id, slug, directory, title, version, cost,
                    tokens_input, tokens_output, tokens_reasoning, tokens_cache_read, tokens_cache_write,
                    agent, model, time_created, time_updated, time_archived
             FROM session_v2",
        )?;
        let rows = stmt.query_map([], |row| {
            let model: Option<String> = row.get(14)?;
            Ok(Session {
                id: SessionId(row.get(0)?),
                project_id: ProjectId(row.get(1)?),
                parent_id: row.get::<_, Option<String>>(2)?.map(SessionId),
                slug: row.get(3)?,
                directory: row.get(4)?,
                title: row.get(5)?,
                version: row.get(6)?,
                cost: row.get(7)?,
                tokens: Tokens {
                    input: row.get::<_, i64>(8)? as u64,
                    output: row.get::<_, i64>(9)? as u64,
                    reasoning: row.get::<_, i64>(10)? as u64,
                    cache_read: row.get::<_, i64>(11)? as u64,
                    cache_write: row.get::<_, i64>(12)? as u64,
                },
                agent: row.get(13)?,
                model: model.and_then(|model| serde_json::from_str(&model).ok()),
                share_url: None,
                revert: None,
                read_only: options.read_only_sessions,
                time_created: row.get(15)?,
                time_updated: row.get(16)?,
                time_archived: row.get(17)?,
            })
        })?;
        for session in rows {
            let session = session?;
            if store.get_project(&session.project_id)?.is_none() {
                report.skipped.push(format!(
                    "session {} references an unknown project",
                    session.id
                ));
                continue;
            }
            if store.get_session(&session.id)?.is_some() {
                report
                    .conflicts
                    .push(format!("session {} already exists", session.id));
                continue;
            }
            store.create_session(&session)?;
            report.sessions += 1;
        }
    }

    // ---- messages + parts
    let mut imported_parts: HashSet<(String, u32)> = HashSet::new();
    if has_table(&source, "session_message") {
        let mut stmt = source.prepare(
            "SELECT id, session_id, type, seq, time_created, time_updated, data
             FROM session_message ORDER BY session_id, seq",
        )?;
        let rows = stmt.query_map([], |row| {
            let data: String = row.get(6)?;
            Ok((
                MessageId(row.get(0)?),
                SessionId(row.get(1)?),
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)? as u64,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                serde_json::from_str::<Value>(&data).unwrap_or(Value::Null),
            ))
        })?;
        for row in rows {
            let (id, session_id, kind, seq, created, updated, data) = row?;
            if store.get_session(&session_id)?.is_none() {
                continue;
            }
            let message = Message {
                id,
                session_id: session_id.clone(),
                role: match kind.as_str() {
                    "assistant" => Role::Assistant,
                    "system" | "synthetic" => Role::System,
                    _ => Role::User,
                },
                seq,
                time_created: created,
                time_updated: updated,
                model: data
                    .get("model")
                    .and_then(|model| model.get("modelID").or_else(|| model.get("id")))
                    .and_then(Value::as_str)
                    .map(str::to_string),
                agent: data
                    .get("agent")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            store.add_message(&message)?;
            report.messages += 1;
            for (ordinal, part_data) in parts_from_message_data(&kind, &data)
                .into_iter()
                .enumerate()
            {
                let part = Part {
                    id: PartId(format!(
                        "prt_{}_{}",
                        message.id.as_str().trim_start_matches("msg_"),
                        ordinal
                    )),
                    message_id: message.id.clone(),
                    session_id: session_id.clone(),
                    ordinal: ordinal as u32,
                    data: part_data,
                    time_created: created,
                    time_updated: updated,
                };
                store.put_part(&part)?;
                imported_parts.insert((part.message_id.as_str().to_string(), part.ordinal));
                report.parts += 1;
            }
        }
    }

    if has_table(&source, "session_part") {
        let mut stmt = source.prepare(
            "SELECT message_id, session_id, ordinal, data, time_created, time_updated
             FROM session_part ORDER BY message_id, ordinal",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                MessageId(row.get(0)?),
                SessionId(row.get(1)?),
                row.get::<_, i64>(2)? as u32,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })?;
        for row in rows {
            let (message_id, session_id, ordinal, data, created, updated) = row?;
            if store.get_session(&session_id)?.is_none() {
                continue;
            }
            let Ok(value) = serde_json::from_str::<Value>(&data) else {
                report
                    .skipped
                    .push(format!("unreadable part {ordinal} of {message_id}"));
                continue;
            };
            let Some(part_data) = map_part(&value) else {
                report.skipped.push(format!(
                    "unsupported part type {:?} in {message_id}",
                    value.get("type").and_then(Value::as_str)
                ));
                continue;
            };
            if imported_parts.contains(&(message_id.as_str().to_string(), ordinal)) {
                continue;
            }
            let part = Part {
                id: PartId(format!(
                    "prt_{}_{}",
                    message_id.as_str().trim_start_matches("msg_"),
                    ordinal
                )),
                message_id,
                session_id,
                ordinal,
                data: part_data,
                time_created: created,
                time_updated: updated,
            };
            store.put_part(&part)?;
            report.parts += 1;
        }
    }

    if options.report_credentials && report.credentials_detected > 0 {
        report.skipped.push(format!(
            "{} credential(s) left in OpenCode; reconnect providers to re-encrypt them in the R-Code keyring",
            report.credentials_detected
        ));
    }

    Ok(report)
}

/// OpenCode v2 stores user text and assistant content directly in
/// `session_message.data`; `session_part` is only used by newer rows.
fn parts_from_message_data(kind: &str, data: &Value) -> Vec<PartData> {
    match kind {
        "user" | "synthetic" | "system" => data
            .get("text")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(|text| {
                vec![PartData::Text {
                    text: text.to_string(),
                }]
            })
            .unwrap_or_default(),
        "assistant" => data
            .get("content")
            .and_then(Value::as_array)
            .map(|content| content.iter().filter_map(map_part).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Maps an OpenCode assistant-content JSON value onto R-Code's part model.
fn map_part(value: &Value) -> Option<PartData> {
    match value.get("type").and_then(Value::as_str)? {
        "text" => Some(PartData::Text {
            text: value.get("text")?.as_str().unwrap_or_default().to_string(),
        }),
        "reasoning" => Some(PartData::Reasoning {
            text: value.get("text")?.as_str().unwrap_or_default().to_string(),
        }),
        "tool" => {
            let state = value.get("state").cloned().unwrap_or(Value::Null);
            let status = match state.get("status").and_then(Value::as_str) {
                Some("completed") => ToolStatus::Completed,
                Some("error") => ToolStatus::Error,
                Some("running") => ToolStatus::Running,
                _ => ToolStatus::Pending,
            };
            let input = state
                .get("input")
                .cloned()
                .filter(|input| !input.is_string())
                .unwrap_or(Value::Null);
            let output = state.get("content").map(|content| match content {
                Value::String(text) => text.clone(),
                Value::Array(blocks) => blocks
                    .iter()
                    .filter_map(|block| {
                        block
                            .get("text")
                            .and_then(Value::as_str)
                            .or_else(|| block.as_str())
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                other => serde_json::to_string(other).unwrap_or_default(),
            });
            Some(PartData::Tool {
                call_id: value
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("call")
                    .to_string(),
                tool: value
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string(),
                status,
                input,
                output,
                title: None,
                error: state
                    .get("error")
                    .and_then(|error| error.get("message"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
                time_start: value
                    .get("time")
                    .and_then(|time| time.get("ran"))
                    .and_then(Value::as_i64),
                time_end: value
                    .get("time")
                    .and_then(|time| time.get("completed"))
                    .and_then(Value::as_i64),
            })
        }
        other => {
            tracing::debug!(part_type = other, "skipping unsupported part during import");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_source(path: &Path) {
        let conn = Connection::open(path).expect("source db");
        conn.execute_batch(
            r#"
            CREATE TABLE project (id TEXT PRIMARY KEY, worktree TEXT NOT NULL, vcs TEXT, name TEXT,
              icon_url TEXT, icon_url_override TEXT, icon_color TEXT, time_created INTEGER NOT NULL,
              time_updated INTEGER NOT NULL, time_initialized INTEGER, time_active INTEGER NOT NULL DEFAULT 0,
              time_archived INTEGER, sandboxes TEXT NOT NULL DEFAULT '[]', commands TEXT);
            CREATE TABLE session_v2 (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, parent_id TEXT,
              slug TEXT NOT NULL, directory TEXT NOT NULL, title TEXT, version TEXT NOT NULL, cost REAL DEFAULT 0,
              tokens_input INTEGER DEFAULT 0, tokens_output INTEGER DEFAULT 0, tokens_reasoning INTEGER DEFAULT 0,
              tokens_cache_read INTEGER DEFAULT 0, tokens_cache_write INTEGER DEFAULT 0, agent TEXT, model TEXT,
              time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, time_archived INTEGER);
            CREATE TABLE session_message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL, type TEXT NOT NULL,
              seq INTEGER NOT NULL, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
            CREATE TABLE session_part (message_id TEXT NOT NULL, session_id TEXT NOT NULL, ordinal INTEGER NOT NULL,
              type TEXT NOT NULL, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
            CREATE TABLE credential (id TEXT PRIMARY KEY, value TEXT);
            INSERT INTO project VALUES ('prj_a','/tmp/demo','git','demo',NULL,NULL,'#fff',1,1,NULL,1,NULL,'[]',NULL);
            INSERT INTO session_v2 VALUES ('ses_a','prj_a',NULL,'slug','/tmp/demo','Imported','2.2.7',0,10,20,0,0,0,'build',NULL,1,1,NULL);
            INSERT INTO session_message VALUES ('msg_a','ses_a','user',1,1,1,'{"type":"user","text":"hello"}');
            INSERT INTO session_message VALUES ('msg_b','ses_a','assistant',2,2,2,'{"type":"assistant","content":[{"type":"text","text":"world"}]}');
            INSERT INTO session_part VALUES ('msg_b','ses_a',0,'text',2,2,'{"type":"text","text":"world"}');
            INSERT INTO credential VALUES ('opencode','secret');
            "#,
        )
        .expect("fixture");
    }

    #[test]
    fn dry_run_does_not_write_and_reports_credentials() {
        let dir = tempfile::tempdir().expect("tmp");
        let source = dir.path().join("opencode.db");
        build_source(&source);
        let report = inspect(&source).expect("inspect");
        assert_eq!(report.projects, 1);
        assert_eq!(report.sessions, 1);
        assert_eq!(report.credentials_detected, 1);
        assert!(report.dry_run);

        let store = Store::open_memory().expect("store");
        assert_eq!(store.list_projects().expect("projects").len(), 0);
    }

    #[test]
    fn apply_imports_read_only_sessions() {
        let dir = tempfile::tempdir().expect("tmp");
        let source = dir.path().join("opencode.db");
        build_source(&source);
        let store = Store::open_memory().expect("store");
        let report = apply(&store, &source, &ImportOptions::default()).expect("apply");
        assert_eq!(report.messages, 2);
        assert_eq!(report.parts, 2);
        let sessions = store.list_sessions(None, 10).expect("sessions");
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].read_only);
        let parts = store.list_parts(&MessageId("msg_a".into())).expect("parts");
        assert_eq!(parts[0].data.as_text(), Some("hello"));
        let assistant = store.list_parts(&MessageId("msg_b".into())).expect("parts");
        assert_eq!(assistant[0].data.as_text(), Some("world"));
        assert_eq!(report.credentials_detected, 1);
    }
}
