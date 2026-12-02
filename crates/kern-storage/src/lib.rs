//! SQLite storage ported from OpenCode v2's schema.
//!
//! Security invariants:
//! * credentials are stored as references + metadata, never as plaintext;
//! * imported sessions are flagged `read_only`;
//! * the import path opens the source database read-only and never writes to it.

pub mod import;
mod migrations;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use kern_schema::{
    Event, EventId, EventPayload, Message, MessageId, ModelRef, Part, PartData, PartId, Project,
    ProjectId, Role, Session, SessionId, SessionState, StickyNote, Tokens,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub use import::{ImportOptions, ImportReport};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsageSummary {
    pub model_id: String,
    pub requests: u64,
    pub cost: f64,
    pub tokens: Tokens,
    pub last_used: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUsageSummary {
    pub provider_id: String,
    pub requests: u64,
    pub sessions: u64,
    pub cost: f64,
    pub tokens: Tokens,
    pub last_used: i64,
    pub models: Vec<ModelUsageSummary>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageAggregate {
    pub total_requests: u64,
    pub total_sessions: u64,
    pub total_cost: f64,
    pub total_tokens: Tokens,
    pub providers: Vec<ProviderUsageSummary>,
}

fn resolve_provider_and_model(msg_data: &str, session_model_raw: Option<&str>) -> (String, String) {
    let session_ref = session_model_raw.and_then(|raw| serde_json::from_str::<ModelRef>(raw).ok());
    let msg_val: Value = serde_json::from_str(msg_data).unwrap_or(Value::Null);
    if let Some(raw_model) = msg_val.get("model").and_then(Value::as_str) {
        let trimmed = raw_model.trim();
        if let Some((prov, model)) = trimmed.split_once('/') {
            if !prov.is_empty() && !model.is_empty() {
                return (prov.to_string(), model.to_string());
            }
        }
        if !trimmed.is_empty() {
            let prov = session_ref
                .as_ref()
                .map(|r| r.provider_id.clone())
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| "unknown".into());
            return (prov, trimmed.to_string());
        }
    }
    if let Some(r) = session_ref {
        return (
            if r.provider_id.is_empty() {
                "unknown".into()
            } else {
                r.provider_id
            },
            if r.model_id.is_empty() {
                "default".into()
            } else {
                r.model_id
            },
        );
    }
    ("unknown".into(), "default".into())
}

#[derive(Default)]
struct ModelBucket {
    requests: u64,
    cost: f64,
    tokens: Tokens,
    last_used: i64,
}

#[derive(Default)]
struct ProviderBucket {
    requests: u64,
    sessions: HashSet<String>,
    cost: f64,
    tokens: Tokens,
    last_used: i64,
    models: BTreeMap<String, ModelBucket>,
}

impl ProviderBucket {
    fn record(&mut self, session_id: &str, model_id: String, tokens: &Tokens, cost: f64, ts: i64) {
        self.requests += 1;
        self.sessions.insert(session_id.to_string());
        self.cost += cost;
        self.tokens.add(tokens);
        if ts > self.last_used {
            self.last_used = ts;
        }
        let m = self.models.entry(model_id).or_default();
        m.requests += 1;
        m.cost += cost;
        m.tokens.add(tokens);
        if ts > m.last_used {
            m.last_used = ts;
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid data: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// A connection to an Kern database. Cheap to clone behind an `Arc`.
pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        migrations::migrate(&store)?;
        Ok(store)
    }

    fn db(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| Error::Invalid("storage mutex poisoned".into()))
    }

    // ---------------------------------------------------------------- projects

    pub fn upsert_project(&self, project: &Project) -> Result<()> {
        let db = self.db()?;
        let default_model = project
            .default_model
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        db.execute(
            "INSERT INTO project (id, worktree, vcs, name, icon_color, icon, instructions, default_model, default_agent, time_created, time_updated, time_active, time_archived, sandboxes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, '[]')
             ON CONFLICT(id) DO UPDATE SET worktree=excluded.worktree, vcs=excluded.vcs,
               name=excluded.name, icon_color=excluded.icon_color, icon=excluded.icon,
               instructions=excluded.instructions, default_model=excluded.default_model,
               default_agent=excluded.default_agent, time_updated=excluded.time_updated,
               time_active=excluded.time_active, time_archived=excluded.time_archived",
            params![
                project.id.as_str(),
                project.worktree,
                project.vcs,
                project.name,
                project.icon_color,
                project.icon,
                project.instructions,
                default_model,
                project.default_agent,
                project.time_created,
                project.time_updated,
                project.time_active,
                project.time_archived,
            ],
        )?;
        db.execute(
            "DELETE FROM project_directory WHERE project_id = ?1",
            params![project.id.as_str()],
        )?;
        for directory in &project.directories {
            db.execute(
                "INSERT OR IGNORE INTO project_directory (project_id, directory, type, time_created)
                 VALUES (?1, ?2, 'worktree', ?3)",
                params![project.id.as_str(), directory, project.time_created],
            )?;
        }
        Ok(())
    }

    pub fn get_project(&self, id: &ProjectId) -> Result<Option<Project>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, worktree, vcs, name, icon_color, icon, instructions, default_model, default_agent,
                    time_created, time_updated, time_active, time_archived
             FROM project WHERE id = ?1",
        )?;
        let mut project = stmt
            .query_row(params![id.as_str()], row_to_project)
            .optional()?;
        if let Some(project) = &mut project {
            project.directories = directories(&db, id)?;
        }
        Ok(project)
    }

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, worktree, vcs, name, icon_color, icon, instructions, default_model, default_agent,
                    time_created, time_updated, time_active, time_archived
             FROM project ORDER BY time_active DESC, time_updated DESC",
        )?;
        let projects = stmt
            .query_map([], row_to_project)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        let mut out = Vec::with_capacity(projects.len());
        for mut project in projects {
            project.directories = directories(&db, &project.id)?;
            out.push(project);
        }
        Ok(out)
    }

    /// Finds a project by worktree path, creating it when absent.
    pub fn project_for_directory(&self, directory: &Path) -> Result<Project> {
        let canonical = directory
            .canonicalize()
            .unwrap_or_else(|_| directory.to_path_buf());
        let worktree = canonical.to_string_lossy().to_string();
        if let Some(existing) = self
            .list_projects()?
            .into_iter()
            .find(|project| project.worktree == worktree)
        {
            return Ok(existing);
        }
        let now = kern_schema::now_ms();
        let project = Project {
            id: ProjectId::new(),
            worktree: worktree.clone(),
            name: canonical
                .file_name()
                .map(|name| name.to_string_lossy().to_string()),
            vcs: canonical.join(".git").exists().then(|| "git".to_string()),
            icon_color: None,
            icon: None,
            instructions: None,
            default_model: None,
            default_agent: None,
            directories: vec![worktree],
            time_created: now,
            time_updated: now,
            time_active: now,
            time_archived: None,
        };
        self.upsert_project(&project)?;
        Ok(project)
    }

    // ---------------------------------------------------------------- sessions

    pub fn create_session(&self, session: &Session) -> Result<()> {
        let db = self.db()?;
        let model = session
            .model
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let revert = session.revert.as_ref().map(Value::to_string);
        db.execute(
            "INSERT INTO session_v2 (id, project_id, parent_id, slug, directory, title, version,
                share_url, cost, tokens_input, tokens_output, tokens_reasoning, tokens_cache_read,
                tokens_cache_write, revert, agent, model, read_only, time_created, time_updated, time_archived)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
            params![
                session.id.as_str(),
                session.project_id.as_str(),
                session.parent_id.as_ref().map(|id| id.as_str()),
                session.slug,
                session.directory,
                session.title,
                session.version,
                session.share_url,
                session.cost,
                session.tokens.input as i64,
                session.tokens.output as i64,
                session.tokens.reasoning as i64,
                session.tokens.cache_read as i64,
                session.tokens.cache_write as i64,
                revert,
                session.agent,
                model,
                session.read_only as i64,
                session.time_created,
                session.time_updated,
                session.time_archived,
            ],
        )?;
        Ok(())
    }

    pub fn get_session(&self, id: &SessionId) -> Result<Option<Session>> {
        let db = self.db()?;
        let mut stmt = db.prepare(&format!(
            "SELECT {SESSION_COLUMNS} FROM session_v2 WHERE id = ?1"
        ))?;
        Ok(stmt
            .query_row(params![id.as_str()], row_to_session)
            .optional()?)
    }

    pub fn list_sessions(&self, project: Option<&ProjectId>, limit: u32) -> Result<Vec<Session>> {
        self.list_sessions_filtered(project, limit, false)
    }

    /// Lists active sessions, or archived sessions when `archived` is true.
    pub fn list_sessions_filtered(
        &self,
        project: Option<&ProjectId>,
        limit: u32,
        archived: bool,
    ) -> Result<Vec<Session>> {
        let db = self.db()?;
        let mut stmt = db.prepare(&format!(
            "SELECT {SESSION_COLUMNS} FROM session_v2
             WHERE (?1 IS NULL OR project_id = ?1)
               AND ((?3 = 1 AND time_archived IS NOT NULL) OR (?3 = 0 AND time_archived IS NULL))
             ORDER BY time_updated DESC LIMIT ?2"
        ))?;
        let rows = stmt.query_map(
            params![project.map(|p| p.as_str()), limit, archived as i64],
            row_to_session,
        )?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Full-text search over user and assistant text parts. The caller builds a
    /// safe FTS expression from user input.
    pub fn search_parts(&self, expression: &str, limit: u32) -> Result<Vec<(String, String)>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT session_id, snippet(search_index, 3, '[', ']', '…', 14)
             FROM search_index
             WHERE search_index MATCH ?1
             ORDER BY bm25(search_index)
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![expression, limit], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Titles are indexed through `LIKE` so sessions without text parts remain
    /// searchable (for example a session created but not yet prompted).
    pub fn search_titles(&self, query: &str, limit: u32) -> Result<Vec<Session>> {
        let db = self.db()?;
        let pattern = format!(
            "%{}%",
            query
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let mut stmt = db.prepare(&format!(
            "SELECT {SESSION_COLUMNS} FROM session_v2
             WHERE title LIKE ?1 ESCAPE '\\'
             ORDER BY time_updated DESC LIMIT ?2"
        ))?;
        let rows = stmt.query_map(params![pattern, limit], row_to_session)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn update_session(&self, session: &Session) -> Result<()> {
        let db = self.db()?;
        let model = session
            .model
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let revert = session.revert.as_ref().map(Value::to_string);
        let changed = db.execute(
            "UPDATE session_v2 SET title=?2, agent=?3, model=?4, cost=?5, tokens_input=?6,
               tokens_output=?7, tokens_reasoning=?8, tokens_cache_read=?9, tokens_cache_write=?10,
               revert=?11, read_only=?12, time_updated=?13, time_archived=?14, share_url=?15
             WHERE id=?1",
            params![
                session.id.as_str(),
                session.title,
                session.agent,
                model,
                session.cost,
                session.tokens.input as i64,
                session.tokens.output as i64,
                session.tokens.reasoning as i64,
                session.tokens.cache_read as i64,
                session.tokens.cache_write as i64,
                revert,
                session.read_only as i64,
                session.time_updated,
                session.time_archived,
                session.share_url,
            ],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(session.id.to_string()));
        }
        Ok(())
    }

    /// Updates presentation metadata without touching counters that an active
    /// run owns. Used by rename/archive so streaming token updates are never
    /// overwritten by a stale full-row write.
    pub fn update_session_title(
        &self,
        id: &SessionId,
        title: Option<&str>,
        now: i64,
    ) -> Result<()> {
        let db = self.db()?;
        let changed = db.execute(
            "UPDATE session_v2 SET title=?2, time_updated=?3 WHERE id=?1",
            params![id.as_str(), title, now],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn update_session_archive(
        &self,
        id: &SessionId,
        time_archived: Option<i64>,
        now: i64,
    ) -> Result<()> {
        let db = self.db()?;
        let changed = db.execute(
            "UPDATE session_v2 SET time_archived=?2, time_updated=?3 WHERE id=?1",
            params![id.as_str(), time_archived, now],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(id.to_string()));
        }
        Ok(())
    }

    // ---------------------------------------------------------- session state

    pub fn get_session_state(&self, id: &SessionId) -> Result<Option<SessionState>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT session_id, state, attention, since, current_action, last_outcome,
                    unread, reviewed_at, dismissed_at, updated
             FROM session_state WHERE session_id = ?1",
        )?;
        Ok(stmt
            .query_row(params![id.as_str()], row_to_session_state)
            .optional()?)
    }

    /// Loads every session state in one query. Callers that render a list of
    /// sessions (the inbox) must not issue one query per session.
    pub fn list_session_states(&self) -> Result<HashMap<String, SessionState>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT session_id, state, attention, since, current_action, last_outcome,
                    unread, reviewed_at, dismissed_at, updated
             FROM session_state",
        )?;
        let rows = stmt.query_map([], row_to_session_state)?;
        let mut states = HashMap::new();
        for row in rows {
            let state = row?;
            states.insert(state.session_id.to_string(), state);
        }
        Ok(states)
    }

    pub fn upsert_session_state(&self, state: &SessionState) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "INSERT INTO session_state
               (session_id, state, attention, since, current_action, last_outcome, unread, reviewed_at, dismissed_at, updated)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(session_id) DO UPDATE SET
               state=excluded.state, attention=excluded.attention, since=excluded.since,
               current_action=excluded.current_action, last_outcome=excluded.last_outcome,
               unread=excluded.unread, reviewed_at=excluded.reviewed_at, dismissed_at=excluded.dismissed_at,
               updated=excluded.updated",
            params![
                state.session_id.as_str(),
                state.state,
                state.attention,
                state.since,
                state.current_action,
                state.last_outcome,
                state.unread as i64,
                state.reviewed_at,
                state.dismissed_at,
                state.updated,
            ],
        )?;
        Ok(())
    }

    /// Applies the presentation fields of a state without requiring a full row
    /// read; used by the run coordinator and permission path.
    #[allow(clippy::too_many_arguments)]
    pub fn set_session_state(
        &self,
        id: &SessionId,
        state: &str,
        attention: &str,
        since: i64,
        current_action: Option<&str>,
        last_outcome: Option<&str>,
        unread: bool,
        reviewed_at: Option<i64>,
        now: i64,
    ) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "INSERT INTO session_state
               (session_id, state, attention, since, current_action, last_outcome, unread, reviewed_at, dismissed_at, updated)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,NULL,?9)
             ON CONFLICT(session_id) DO UPDATE SET
               state=excluded.state, attention=excluded.attention, since=excluded.since,
               current_action=excluded.current_action, last_outcome=excluded.last_outcome,
               unread=excluded.unread, reviewed_at=excluded.reviewed_at,
               dismissed_at=CASE
                 WHEN excluded.state IN ('working', 'needs_approval', 'needs_answer') THEN NULL
                 ELSE session_state.dismissed_at
               END,
               updated=excluded.updated",
            params![
                id.as_str(),
                state,
                attention,
                since,
                current_action,
                last_outcome,
                unread as i64,
                reviewed_at,
                now,
            ],
        )?;
        Ok(())
    }

    /// Marks one session's inbox notification as dismissed and read without losing history.
    pub fn dismiss_session(&self, id: &SessionId, now: i64) -> Result<SessionState> {
        let mut row = self
            .get_session_state(id)?
            .unwrap_or_else(|| SessionState::idle(id.clone(), now));
        row.unread = false;
        if row.attention != "needs_you" {
            row.attention = "none".into();
        }
        if matches!(row.state.as_str(), "done" | "idle") {
            row.state = "reviewed".into();
        }
        row.reviewed_at = row.reviewed_at.or(Some(now));
        row.dismissed_at = Some(now);
        row.updated = now;
        self.upsert_session_state(&row)?;
        Ok(row)
    }

    /// Quick-dismisses all non-blocking inbox notifications in one transaction.
    pub fn dismiss_all_inbox(&self, now: i64) -> Result<usize> {
        let db = self.db()?;
        let changed = db.execute(
            "UPDATE session_state
             SET unread = 0,
                 attention = 'none',
                 state = CASE WHEN state IN ('done', 'idle') THEN 'reviewed' ELSE state END,
                 reviewed_at = COALESCE(reviewed_at, ?1),
                 dismissed_at = ?1,
                 updated = ?1
             WHERE state NOT IN ('working', 'needs_approval', 'needs_answer', 'read_only', 'archived')
               AND (unread = 1 OR state IN ('done', 'failed') OR dismissed_at IS NULL)",
            params![now],
        )?;
        Ok(changed)
    }

    // --------------------------------------------------------------- run queue

    pub fn put_queue_entry(
        &self,
        id: &str,
        session: &SessionId,
        data: &Value,
        now: i64,
    ) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "INSERT OR REPLACE INTO session_inbox (id, session_id, data, time_created)
             VALUES (?1,?2,?3,?4)",
            params![id, session.as_str(), data.to_string(), now],
        )?;
        Ok(())
    }

    pub fn list_queue_entries(&self, session: &SessionId) -> Result<Vec<(String, Value, i64)>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, data, time_created FROM session_inbox
             WHERE session_id = ?1 ORDER BY time_created ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![session.as_str()], |row| {
            let data: String = row.get(1)?;
            let value: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
            Ok((row.get(0)?, value, row.get(2)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn get_queue_entry(&self, id: &str) -> Result<Option<(String, Value, i64)>> {
        let db = self.db()?;
        let mut stmt =
            db.prepare("SELECT session_id, data, time_created FROM session_inbox WHERE id = ?1")?;
        Ok(stmt
            .query_row(params![id], |row| {
                let data: String = row.get(1)?;
                let value: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
                Ok((row.get(0)?, value, row.get(2)?))
            })
            .optional()?)
    }

    pub fn delete_queue_entry(&self, id: &str) -> Result<()> {
        let db = self.db()?;
        db.execute("DELETE FROM session_inbox WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn count_queue_entries(&self, session: &SessionId) -> Result<u32> {
        let db = self.db()?;
        let count: i64 = db.query_row(
            "SELECT COUNT(*) FROM session_inbox WHERE session_id = ?1",
            params![session.as_str()],
            |row| row.get(0),
        )?;
        Ok(count as u32)
    }

    /// Persisted queue depth for every session, in one grouped query.
    pub fn queue_counts(&self) -> Result<HashMap<String, u32>> {
        let db = self.db()?;
        let mut stmt =
            db.prepare("SELECT session_id, COUNT(*) FROM session_inbox GROUP BY session_id")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u32))
        })?;
        let mut counts = HashMap::new();
        for row in rows {
            let (session_id, count) = row?;
            counts.insert(session_id, count);
        }
        Ok(counts)
    }

    /// Updates the model/agent selection without touching streaming counters.
    pub fn update_session_selection(
        &self,
        id: &SessionId,
        model: Option<&str>,
        agent: Option<&str>,
        now: i64,
    ) -> Result<()> {
        let db = self.db()?;
        let changed = db.execute(
            "UPDATE session_v2 SET model=?2, agent=?3, time_updated=?4 WHERE id=?1",
            params![id.as_str(), model, agent, now],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(id.to_string()));
        }
        Ok(())
    }

    /// Commits counters and the selection used by a run. Presentation fields
    /// (title, archive state) are intentionally left untouched so a rename or
    /// archive performed during a run is not reverted.
    pub fn finish_session_run(
        &self,
        id: &SessionId,
        tokens: &Tokens,
        cost: f64,
        model: Option<&str>,
        agent: Option<&str>,
        now: i64,
    ) -> Result<()> {
        let db = self.db()?;
        let changed = db.execute(
            "UPDATE session_v2 SET cost=?2, tokens_input=?3, tokens_output=?4,
               tokens_reasoning=?5, tokens_cache_read=?6, tokens_cache_write=?7,
               model=?8, agent=?9, time_updated=?10
             WHERE id=?1",
            params![
                id.as_str(),
                cost,
                tokens.input as i64,
                tokens.output as i64,
                tokens.reasoning as i64,
                tokens.cache_read as i64,
                tokens.cache_write as i64,
                model,
                agent,
                now,
            ],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(id.to_string()));
        }
        Ok(())
    }

    /// Aggregates per-provider and per-model token, request, and cost usage
    /// from recorded `step-finish` parts, falling back to `session_v2` totals
    /// for imported or pre-part sessions without double-counting.
    pub fn provider_usage(&self, since_ms: Option<i64>) -> Result<UsageAggregate> {
        let db = self.db()?;
        let mut buckets: BTreeMap<String, ProviderBucket> = BTreeMap::new();
        let mut sessions_with_parts: HashSet<String> = HashSet::new();
        let mut all_sessions: HashSet<String> = HashSet::new();

        {
            let mut stmt = db.prepare(
                "SELECT p.session_id, p.time_created, p.data, m.data, s.model
                 FROM session_part p
                 JOIN session_message m ON m.id = p.message_id
                 LEFT JOIN session_v2 s ON s.id = p.session_id
                 WHERE p.type = 'step-finish'",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })?;
            for row in rows {
                let (session_id, ts, part_raw, msg_raw, session_model) = row?;
                sessions_with_parts.insert(session_id.clone());
                if let Some(min_ts) = since_ms {
                    if ts < min_ts {
                        continue;
                    }
                }
                let Ok(PartData::StepFinish { cost, tokens, .. }) =
                    serde_json::from_str::<PartData>(&part_raw)
                else {
                    continue;
                };
                let (provider_id, model_id) =
                    resolve_provider_and_model(&msg_raw, session_model.as_deref());
                all_sessions.insert(session_id.clone());
                buckets.entry(provider_id).or_default().record(
                    &session_id,
                    model_id,
                    &tokens,
                    cost,
                    ts,
                );
            }
        }

        {
            let mut stmt = db.prepare(
                "SELECT id, model, cost, tokens_input, tokens_output, tokens_reasoning,
                        tokens_cache_read, tokens_cache_write, time_updated
                 FROM session_v2
                 WHERE cost > 0 OR tokens_input > 0 OR tokens_output > 0
                    OR tokens_reasoning > 0 OR tokens_cache_read > 0 OR tokens_cache_write > 0",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, f64>(2)?,
                    Tokens {
                        input: row.get::<_, i64>(3)? as u64,
                        output: row.get::<_, i64>(4)? as u64,
                        reasoning: row.get::<_, i64>(5)? as u64,
                        cache_read: row.get::<_, i64>(6)? as u64,
                        cache_write: row.get::<_, i64>(7)? as u64,
                    },
                    row.get::<_, i64>(8)?,
                ))
            })?;
            for row in rows {
                let (session_id, session_model, cost, tokens, ts) = row?;
                if sessions_with_parts.contains(&session_id) {
                    continue;
                }
                if let Some(min_ts) = since_ms {
                    if ts < min_ts {
                        continue;
                    }
                }
                let (provider_id, model_id) =
                    resolve_provider_and_model("{}", session_model.as_deref());
                all_sessions.insert(session_id.clone());
                buckets.entry(provider_id).or_default().record(
                    &session_id,
                    model_id,
                    &tokens,
                    cost,
                    ts,
                );
            }
        }

        let mut aggregate = UsageAggregate {
            total_sessions: all_sessions.len() as u64,
            ..Default::default()
        };

        let mut providers: Vec<ProviderUsageSummary> = buckets
            .into_iter()
            .map(|(provider_id, bucket)| {
                aggregate.total_requests += bucket.requests;
                aggregate.total_cost += bucket.cost;
                aggregate.total_tokens.add(&bucket.tokens);

                let mut models: Vec<ModelUsageSummary> = bucket
                    .models
                    .into_iter()
                    .map(|(model_id, m)| ModelUsageSummary {
                        model_id,
                        requests: m.requests,
                        cost: m.cost,
                        tokens: m.tokens,
                        last_used: m.last_used,
                    })
                    .collect();
                models.sort_by(|a, b| {
                    b.tokens
                        .total()
                        .cmp(&a.tokens.total())
                        .then_with(|| b.requests.cmp(&a.requests))
                        .then_with(|| a.model_id.cmp(&b.model_id))
                });

                ProviderUsageSummary {
                    provider_id,
                    requests: bucket.requests,
                    sessions: bucket.sessions.len() as u64,
                    cost: bucket.cost,
                    tokens: bucket.tokens,
                    last_used: bucket.last_used,
                    models,
                }
            })
            .collect();

        providers.sort_by(|a, b| {
            b.tokens
                .total()
                .cmp(&a.tokens.total())
                .then_with(|| b.requests.cmp(&a.requests))
                .then_with(|| a.provider_id.cmp(&b.provider_id))
        });
        aggregate.providers = providers;
        Ok(aggregate)
    }

    pub fn delete_session(&self, id: &SessionId) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "DELETE FROM event WHERE aggregate_id = ?1",
            params![id.as_str()],
        )?;
        db.execute(
            "DELETE FROM event_sequence WHERE aggregate_id = ?1",
            params![id.as_str()],
        )?;
        db.execute("DELETE FROM session_v2 WHERE id = ?1", params![id.as_str()])?;
        Ok(())
    }

    // ---------------------------------------------------------------- messages

    pub fn next_seq(&self, session: &SessionId) -> Result<u64> {
        let db = self.db()?;
        let seq: i64 = db.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM session_message WHERE session_id = ?1",
            params![session.as_str()],
            |row| row.get(0),
        )?;
        Ok(seq as u64)
    }

    pub fn add_message(&self, message: &Message) -> Result<()> {
        let db = self.db()?;
        let data = serde_json::json!({
            "role": message.role,
            "model": message.model,
            "agent": message.agent,
        });
        db.execute(
            "INSERT INTO session_message (id, session_id, type, seq, time_created, time_updated, data)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                message.id.as_str(),
                message.session_id.as_str(),
                message.role.as_str(),
                message.seq as i64,
                message.time_created,
                message.time_updated,
                data.to_string(),
            ],
        )?;
        Ok(())
    }

    pub fn list_messages(&self, session: &SessionId) -> Result<Vec<Message>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, session_id, type, seq, time_created, time_updated, data
             FROM session_message WHERE session_id = ?1 ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map(params![session.as_str()], |row| {
            let data: String = row.get(6)?;
            let value: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
            Ok(Message {
                id: MessageId(row.get::<_, String>(0)?),
                session_id: SessionId(row.get::<_, String>(1)?),
                role: match row.get::<_, String>(2)?.as_str() {
                    "assistant" => Role::Assistant,
                    "system" => Role::System,
                    _ => Role::User,
                },
                seq: row.get::<_, i64>(3)? as u64,
                time_created: row.get(4)?,
                time_updated: row.get(5)?,
                model: value
                    .get("model")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                agent: value
                    .get("agent")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn put_part(&self, part: &Part) -> Result<()> {
        let db = self.db()?;
        let data = serde_json::to_string(&part.data)?;
        let call_id = match &part.data {
            PartData::Tool { call_id, .. } => Some(call_id.clone()),
            _ => None,
        };
        db.execute(
            "INSERT INTO session_part (message_id, session_id, ordinal, type, call_id, time_created, time_updated, data)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(message_id, ordinal) DO UPDATE SET type=excluded.type, call_id=excluded.call_id,
               time_updated=excluded.time_updated, data=excluded.data",
            params![
                part.message_id.as_str(),
                part.session_id.as_str(),
                part.ordinal as i64,
                part_kind(&part.data),
                call_id,
                part.time_created,
                part.time_updated,
                data,
            ],
        )?;
        Ok(())
    }

    /// Deletes every message after `seq` in a session. Parts cascade with the
    /// message foreign key, so this is the safe primitive for edit/retry.
    pub fn delete_messages_after(&self, session: &SessionId, seq: u64) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "DELETE FROM session_message WHERE session_id = ?1 AND seq > ?2",
            params![session.as_str(), seq as i64],
        )?;
        Ok(())
    }

    /// Replaces the user-visible text parts of a message while preserving file
    /// attachments and other parts. Returns the updated part for event fan-out.
    pub fn replace_message_text(&self, message: &MessageId, text: &str) -> Result<Option<Part>> {
        let parts = self.list_parts(message)?;
        let Some(mut part) = parts
            .into_iter()
            .find(|part| matches!(part.data, PartData::Text { .. }))
        else {
            return Ok(None);
        };
        {
            let db = self.db()?;
            db.execute(
                "DELETE FROM session_part WHERE message_id = ?1 AND type = 'text'",
                params![message.as_str()],
            )?;
        }
        part.data = PartData::Text {
            text: text.to_string(),
        };
        part.time_updated = kern_schema::now_ms();
        self.put_part(&part)?;
        Ok(Some(part))
    }

    pub fn list_parts(&self, message: &MessageId) -> Result<Vec<Part>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT message_id, session_id, ordinal, data, time_created, time_updated
             FROM session_part WHERE message_id = ?1 ORDER BY ordinal ASC",
        )?;
        let rows = stmt.query_map(params![message.as_str()], |row| {
            let data: String = row.get(3)?;
            let data: PartData = serde_json::from_str(&data).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            Ok(Part {
                id: part_id(message, row.get::<_, i64>(2)? as u32),
                message_id: MessageId(row.get(0)?),
                session_id: SessionId(row.get(1)?),
                ordinal: row.get::<_, i64>(2)? as u32,
                data,
                time_created: row.get(4)?,
                time_updated: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn list_session_parts(&self, session: &SessionId) -> Result<Vec<Part>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT message_id, session_id, ordinal, data, time_created, time_updated
             FROM session_part WHERE session_id = ?1 ORDER BY message_id, ordinal",
        )?;
        let rows = stmt.query_map(params![session.as_str()], |row| {
            let message_id = MessageId(row.get(0)?);
            let data: String = row.get(3)?;
            let data: PartData = serde_json::from_str(&data).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            Ok(Part {
                id: part_id(&message_id, row.get::<_, i64>(2)? as u32),
                message_id,
                session_id: SessionId(row.get(1)?),
                ordinal: row.get::<_, i64>(2)? as u32,
                data,
                time_created: row.get(4)?,
                time_updated: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ------------------------------------------------------------------ events

    /// Appends an event to the durable log and returns it with its assigned sequence.
    pub fn append_event(&self, aggregate: &str, payload: EventPayload) -> Result<Event> {
        let mut db = self.db()?;
        let tx = db.transaction()?;
        let seq: i64 = tx.query_row(
            "INSERT INTO event_sequence (aggregate_id, seq) VALUES (?1, 1)
             ON CONFLICT(aggregate_id) DO UPDATE SET seq = seq + 1
             RETURNING seq",
            params![aggregate],
            |row| row.get(0),
        )?;
        let event = Event {
            id: EventId::new(),
            aggregate_id: aggregate.to_string(),
            seq: seq as u64,
            created: kern_schema::now_ms(),
            payload,
        };
        tx.execute(
            "INSERT INTO event (id, aggregate_id, seq, created, type, data) VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                event.id.as_str(),
                event.aggregate_id,
                event.seq as i64,
                event.created,
                event.payload.kind(),
                serde_json::to_string(&event.payload)?,
            ],
        )?;
        tx.commit()?;
        Ok(event)
    }

    pub fn list_events(&self, aggregate: &str, after_seq: u64, limit: u32) -> Result<Vec<Event>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, aggregate_id, seq, created, data FROM event
             WHERE aggregate_id = ?1 AND seq > ?2 ORDER BY seq ASC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![aggregate, after_seq as i64, limit], |row| {
            let data: String = row.get(4)?;
            let payload: EventPayload = serde_json::from_str(&data).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    4,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            Ok(Event {
                id: EventId(row.get(0)?),
                aggregate_id: row.get(1)?,
                seq: row.get::<_, i64>(2)? as u64,
                created: row.get(3)?,
                payload,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Latest durable sequence for an aggregate, used by clients that only
    /// want future events (no historical replay) when opening a session.
    pub fn last_event_seq(&self, aggregate: &str) -> Result<u64> {
        let db = self.db()?;
        let seq: i64 = db.query_row(
            "SELECT COALESCE(MAX(seq), 0) FROM event WHERE aggregate_id = ?1",
            params![aggregate],
            |row| row.get(0),
        )?;
        Ok(seq as u64)
    }

    // ---------------------------------------------------------------------- kv

    pub fn kv_get(&self, key: &str) -> Result<Option<Value>> {
        let db = self.db()?;
        let value: Option<String> = db
            .query_row("SELECT value FROM kv WHERE key = ?1", params![key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(value.and_then(|value| serde_json::from_str(&value).ok()))
    }

    pub fn kv_set(&self, key: &str, value: &Value) -> Result<()> {
        let db = self.db()?;
        let now = kern_schema::now_ms();
        db.execute(
            "INSERT INTO kv (key, value, time_created, time_updated) VALUES (?1,?2,?3,?3)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value, time_updated=excluded.time_updated",
            params![key, serde_json::to_string(value)?, now],
        )?;
        Ok(())
    }

    // -------------------------------------------------------------- credentials

    /// Metadata about a credential. The secret itself lives in the OS keyring or
    /// the encrypted vault; this table only holds a reference.
    pub fn put_credential_meta(&self, meta: &CredentialMeta) -> Result<()> {
        let db = self.db()?;
        let now = kern_schema::now_ms();
        db.execute(
            "INSERT INTO credential (id, integration_id, label, method_id, active, metadata, time_created, time_updated)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?7)
             ON CONFLICT(id) DO UPDATE SET integration_id=excluded.integration_id, label=excluded.label,
               method_id=excluded.method_id, active=excluded.active, metadata=excluded.metadata,
               time_updated=excluded.time_updated",
            params![
                meta.id,
                meta.integration_id,
                meta.label,
                meta.method_id,
                meta.active as i64,
                serde_json::to_string(&meta.metadata)?,
                now
            ],
        )?;
        Ok(())
    }

    pub fn list_credential_meta(&self) -> Result<Vec<CredentialMeta>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, integration_id, label, method_id, active, metadata FROM credential ORDER BY time_created",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(CredentialMeta {
                id: row.get(0)?,
                integration_id: row.get(1)?,
                label: row.get(2)?,
                method_id: row.get(3)?,
                active: row.get::<_, i64>(4)? != 0,
                metadata: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or(Value::Null),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn delete_credential_meta(&self, id: &str) -> Result<()> {
        let db = self.db()?;
        db.execute("DELETE FROM credential WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ------------------------------------------------------------------- blobs

    pub fn put_blob(&self, mime: &str, bytes: &[u8]) -> Result<String> {
        let hash = hex::encode(Sha256::digest(bytes));
        let db = self.db()?;
        db.execute(
            "INSERT OR IGNORE INTO blob (hash, mime, bytes, data, time_created) VALUES (?1,?2,?3,?4,?5)",
            params![hash, mime, bytes.len() as i64, bytes, kern_schema::now_ms()],
        )?;
        Ok(hash)
    }

    pub fn get_blob(&self, hash: &str) -> Result<Option<(String, Vec<u8>)>> {
        let db = self.db()?;
        Ok(db
            .query_row(
                "SELECT mime, data FROM blob WHERE hash = ?1",
                params![hash],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    // ---------------------------------------------------------------- missions

    pub fn create_mission(&self, mission: &StudioMission) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "INSERT INTO mission (id, project_id, session_id, title, status, workspace, diff, time_created, time_updated)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
            params![
                mission.id,
                mission.project_id,
                mission.session_id,
                mission.title,
                mission.status,
                mission.workspace,
                mission.diff,
                kern_schema::now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn get_mission(&self, id: &str) -> Result<Option<StudioMission>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, project_id, session_id, title, status, workspace, diff
             FROM mission WHERE id = ?1",
        )?;
        Ok(stmt
            .query_row(params![id], |row| {
                Ok(StudioMission {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    session_id: row.get(2)?,
                    title: row.get(3)?,
                    status: row.get(4)?,
                    workspace: row.get(5)?,
                    diff: row.get(6)?,
                })
            })
            .optional()?)
    }

    pub fn update_mission(&self, mission: &StudioMission) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "UPDATE mission SET title=?2, status=?3, session_id=?4, workspace=?5, diff=?6, time_updated=?7
             WHERE id=?1",
            params![
                mission.id,
                mission.title,
                mission.status,
                mission.session_id,
                mission.workspace,
                mission.diff,
                kern_schema::now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn delete_mission(&self, id: &str) -> Result<()> {
        let db = self.db()?;
        db.execute("DELETE FROM mission WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn update_mission_status(&self, id: &str, status: &str) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "UPDATE mission SET status=?2, time_updated=?3 WHERE id=?1",
            params![id, status, kern_schema::now_ms()],
        )?;
        Ok(())
    }

    pub fn list_missions(&self, project: Option<&ProjectId>) -> Result<Vec<StudioMission>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, project_id, session_id, title, status, workspace, diff FROM mission
             WHERE (?1 IS NULL OR project_id = ?1) ORDER BY time_updated DESC",
        )?;
        let rows = stmt.query_map(params![project.map(|p| p.as_str())], |row| {
            Ok(StudioMission {
                id: row.get(0)?,
                project_id: row.get(1)?,
                session_id: row.get(2)?,
                title: row.get(3)?,
                status: row.get(4)?,
                workspace: row.get(5)?,
                diff: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ------------------------------------------------------------- sticky notes

    pub fn list_stickies(&self, project: Option<&ProjectId>) -> Result<Vec<StickyNote>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, project_id, title, body, color, pinned, time_created, time_updated
             FROM sticky_note
             WHERE (?1 IS NULL OR project_id = ?1)
             ORDER BY pinned DESC, time_updated DESC",
        )?;
        let rows = stmt.query_map(params![project.map(|p| p.as_str())], row_to_sticky)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn get_sticky(&self, id: &str) -> Result<Option<StickyNote>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, project_id, title, body, color, pinned, time_created, time_updated
             FROM sticky_note WHERE id = ?1",
        )?;
        Ok(stmt.query_row(params![id], row_to_sticky).optional()?)
    }

    pub fn upsert_sticky(&self, note: &StickyNote) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "INSERT INTO sticky_note (id, project_id, title, body, color, pinned, time_created, time_updated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
               title=excluded.title, body=excluded.body, color=excluded.color,
               pinned=excluded.pinned, time_updated=excluded.time_updated",
            params![
                note.id,
                note.project_id.as_str(),
                note.title,
                note.body,
                note.color,
                note.pinned as i64,
                note.time_created,
                note.time_updated,
            ],
        )?;
        Ok(())
    }

    pub fn delete_sticky(&self, id: &str) -> Result<bool> {
        let db = self.db()?;
        let deleted = db.execute("DELETE FROM sticky_note WHERE id = ?1", params![id])?;
        Ok(deleted > 0)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialMeta {
    pub id: String,
    pub integration_id: String,
    pub label: String,
    pub method_id: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioMission {
    pub id: String,
    pub project_id: String,
    pub session_id: Option<String>,
    pub title: String,
    pub status: String,
    pub workspace: String,
    #[serde(default)]
    pub diff: Option<String>,
}

const SESSION_COLUMNS: &str =
    "id, project_id, parent_id, slug, directory, title, version, share_url, cost,
    tokens_input, tokens_output, tokens_reasoning, tokens_cache_read, tokens_cache_write,
    revert, agent, model, read_only, time_created, time_updated, time_archived";

fn row_to_session_state(row: &Row<'_>) -> rusqlite::Result<SessionState> {
    Ok(SessionState {
        session_id: SessionId(row.get(0)?),
        state: row.get(1)?,
        attention: row.get(2)?,
        since: row.get(3)?,
        current_action: row.get(4)?,
        last_outcome: row.get(5)?,
        unread: row.get::<_, i64>(6)? != 0,
        reviewed_at: row.get(7)?,
        dismissed_at: row.get(8)?,
        updated: row.get(9)?,
    })
}

fn row_to_session(row: &Row<'_>) -> rusqlite::Result<Session> {
    let model: Option<String> = row.get(16)?;
    Ok(Session {
        id: SessionId(row.get(0)?),
        project_id: ProjectId(row.get(1)?),
        parent_id: row.get::<_, Option<String>>(2)?.map(SessionId),
        slug: row.get(3)?,
        directory: row.get(4)?,
        title: row.get(5)?,
        version: row.get(6)?,
        share_url: row.get(7)?,
        cost: row.get(8)?,
        tokens: Tokens {
            input: row.get::<_, i64>(9)? as u64,
            output: row.get::<_, i64>(10)? as u64,
            reasoning: row.get::<_, i64>(11)? as u64,
            cache_read: row.get::<_, i64>(12)? as u64,
            cache_write: row.get::<_, i64>(13)? as u64,
        },
        revert: row
            .get::<_, Option<String>>(14)?
            .and_then(|raw| serde_json::from_str(&raw).ok()),
        agent: row.get(15)?,
        model: model.and_then(|model| serde_json::from_str(&model).ok()),
        read_only: row.get::<_, i64>(17)? != 0,
        time_created: row.get(18)?,
        time_updated: row.get(19)?,
        time_archived: row.get(20)?,
    })
}

fn row_to_project(row: &Row<'_>) -> rusqlite::Result<Project> {
    let model_raw: Option<String> = row.get(7)?;
    Ok(Project {
        id: ProjectId(row.get(0)?),
        worktree: row.get(1)?,
        vcs: row.get(2)?,
        name: row.get(3)?,
        icon_color: row.get(4)?,
        icon: row.get(5)?,
        instructions: row.get(6)?,
        default_model: model_raw.and_then(|raw| serde_json::from_str::<ModelRef>(&raw).ok()),
        default_agent: row.get(8)?,
        directories: Vec::new(),
        time_created: row.get(9)?,
        time_updated: row.get(10)?,
        time_active: row.get(11)?,
        time_archived: row.get(12)?,
    })
}

fn row_to_sticky(row: &Row<'_>) -> rusqlite::Result<StickyNote> {
    Ok(StickyNote {
        id: row.get(0)?,
        project_id: ProjectId(row.get(1)?),
        title: row.get(2)?,
        body: row.get(3)?,
        color: row.get(4)?,
        pinned: row.get::<_, i64>(5)? != 0,
        time_created: row.get(6)?,
        time_updated: row.get(7)?,
    })
}

fn directories(db: &Connection, project: &ProjectId) -> Result<Vec<String>> {
    let mut stmt = db.prepare(
        "SELECT directory FROM project_directory WHERE project_id = ?1 ORDER BY directory",
    )?;
    let rows = stmt.query_map(params![project.as_str()], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn part_id(message: &MessageId, ordinal: u32) -> PartId {
    PartId(format!(
        "prt_{}_{}",
        message.as_str().trim_start_matches("msg_"),
        ordinal
    ))
}

fn part_kind(data: &PartData) -> &'static str {
    match data {
        PartData::Text { .. } => "text",
        PartData::Reasoning { .. } => "reasoning",
        PartData::Tool { .. } => "tool",
        PartData::File { .. } => "file",
        PartData::StepStart => "step-start",
        PartData::StepFinish { .. } => "step-finish",
        PartData::Snapshot { .. } => "snapshot",
        PartData::Patch { .. } => "patch",
        PartData::Error { .. } => "error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_session() -> (Store, Session) {
        let store = Store::open_memory().expect("store");
        let dir = tempfile::tempdir().expect("tempdir");
        let project = store.project_for_directory(dir.path()).expect("project");
        let session = Session::new(project.id.clone(), dir.path().to_string_lossy());
        store.create_session(&session).expect("session");
        (store, session)
    }

    #[test]
    fn sessions_messages_and_parts_round_trip() {
        let (store, mut session) = store_with_session();
        session.title = Some("Test session".into());
        session.time_updated += 1;
        store.update_session(&session).expect("update");

        let loaded = store.get_session(&session.id).expect("get").expect("some");
        assert_eq!(loaded.title.as_deref(), Some("Test session"));

        let message = Message {
            id: MessageId::new(),
            session_id: session.id.clone(),
            role: Role::User,
            seq: store.next_seq(&session.id).expect("seq"),
            time_created: kern_schema::now_ms(),
            time_updated: kern_schema::now_ms(),
            model: None,
            agent: None,
        };
        store.add_message(&message).expect("message");
        let part = Part {
            id: PartId::new(),
            message_id: message.id.clone(),
            session_id: session.id.clone(),
            ordinal: 0,
            data: PartData::Text {
                text: "hello".into(),
            },
            time_created: kern_schema::now_ms(),
            time_updated: kern_schema::now_ms(),
        };
        store.put_part(&part).expect("part");
        let parts = store.list_parts(&message.id).expect("parts");
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].data.as_text(), Some("hello"));
        assert_eq!(store.list_messages(&session.id).expect("messages").len(), 1);
    }

    #[test]
    fn full_text_search_indexes_parts_and_titles() {
        let (store, mut session) = store_with_session();
        session.title = Some("Needle session".into());
        store.update_session(&session).expect("title");

        let message = Message {
            id: MessageId::new(),
            session_id: session.id.clone(),
            role: Role::User,
            seq: store.next_seq(&session.id).expect("seq"),
            time_created: kern_schema::now_ms(),
            time_updated: kern_schema::now_ms(),
            model: None,
            agent: None,
        };
        store.add_message(&message).expect("message");
        let part = Part {
            id: PartId::new(),
            message_id: message.id.clone(),
            session_id: session.id.clone(),
            ordinal: 0,
            data: PartData::Text {
                text: "the auth token is refreshed here".into(),
            },
            time_created: kern_schema::now_ms(),
            time_updated: kern_schema::now_ms(),
        };
        store.put_part(&part).expect("part");

        let hits = store.search_parts("\"auth token\"", 10).expect("search");
        assert!(hits
            .iter()
            .any(|(id, snippet)| id == session.id.as_str()
                && snippet.to_lowercase().contains("auth")));

        let titles = store.search_titles("needle", 10).expect("titles");
        assert!(titles.iter().any(|item| item.id == session.id));
    }

    #[test]
    fn events_are_sequenced_and_replayable() {
        let (store, session) = store_with_session();
        for _ in 0..3 {
            store
                .append_event(
                    session.id.as_str(),
                    EventPayload::SessionStatus {
                        session_id: session.id.clone(),
                        status: "idle".into(),
                    },
                )
                .expect("event");
        }
        let events = store
            .list_events(session.id.as_str(), 0, 10)
            .expect("events");
        assert_eq!(events.len(), 3);
        assert_eq!(events[2].seq, 3);
        let later = store
            .list_events(session.id.as_str(), 2, 10)
            .expect("events");
        assert_eq!(later.len(), 1);
    }

    #[test]
    fn delete_session_cascades_messages() {
        let (store, session) = store_with_session();
        store.delete_session(&session.id).expect("delete");
        assert!(store.get_session(&session.id).expect("get").is_none());
        assert_eq!(store.list_messages(&session.id).expect("messages").len(), 0);
    }

    #[test]
    fn batch_inbox_queries_cover_states_and_queues() {
        let (store, first) = store_with_session();
        let second_dir = tempfile::tempdir().expect("tempdir");
        let second = Session::new(
            first.project_id.clone(),
            second_dir.path().to_string_lossy(),
        );
        store.create_session(&second).expect("second session");
        store
            .set_session_state(
                &first.id, "working", "working", 1, None, None, true, None, 2,
            )
            .expect("state");
        store
            .set_session_state(&second.id, "idle", "none", 3, None, None, false, None, 3)
            .expect("state");
        store
            .put_queue_entry("que_1", &first.id, &serde_json::json!({}), 1)
            .expect("queue");
        store
            .put_queue_entry("que_2", &first.id, &serde_json::json!({}), 2)
            .expect("queue");
        store
            .put_queue_entry("que_3", &second.id, &serde_json::json!({}), 3)
            .expect("queue");

        let states = store.list_session_states().expect("states");
        assert_eq!(states.len(), 2);
        assert_eq!(states[first.id.as_str()].state, "working");
        assert!(states[first.id.as_str()].unread);

        let counts = store.queue_counts().expect("queue counts");
        assert_eq!(counts.get(first.id.as_str()), Some(&2));
        assert_eq!(counts.get(second.id.as_str()), Some(&1));
    }

    #[test]
    fn kv_and_blob_round_trip() {
        let store = Store::open_memory().expect("store");
        store
            .kv_set("theme", &serde_json::json!("dark"))
            .expect("kv");
        assert_eq!(
            store.kv_get("theme").expect("kv"),
            Some(serde_json::json!("dark"))
        );
        let hash = store.put_blob("text/plain", b"hello").expect("blob");
        let (mime, bytes) = store.get_blob(&hash).expect("blob").expect("some");
        assert_eq!(mime, "text/plain");
        assert_eq!(bytes, b"hello");
    }

    #[test]
    fn provider_usage_aggregates_parts_and_legacy_sessions_without_double_counting() {
        let (store, mut session) = store_with_session();
        session.model = Some(ModelRef {
            provider_id: "anthropic".into(),
            model_id: "claude-sonnet-4".into(),
            variant: None,
        });
        session.tokens = Tokens {
            input: 999,
            output: 999,
            ..Default::default()
        };
        session.cost = 9.99;
        store.update_session(&session).expect("update");

        let msg1 = Message {
            id: MessageId::new(),
            session_id: session.id.clone(),
            role: Role::Assistant,
            seq: 1,
            time_created: 1_000,
            time_updated: 1_000,
            model: Some("anthropic/claude-sonnet-4".into()),
            agent: Some("build".into()),
        };
        store.add_message(&msg1).expect("msg1");
        store
            .put_part(&Part {
                id: PartId::new(),
                message_id: msg1.id.clone(),
                session_id: session.id.clone(),
                ordinal: 0,
                data: PartData::StepFinish {
                    reason: "stop".into(),
                    cost: 0.25,
                    tokens: Tokens {
                        input: 100,
                        output: 50,
                        cache_read: 20,
                        ..Default::default()
                    },
                },
                time_created: 1_500,
                time_updated: 1_500,
            })
            .expect("part1");

        let msg2 = Message {
            id: MessageId::new(),
            session_id: session.id.clone(),
            role: Role::Assistant,
            seq: 2,
            time_created: 3_000,
            time_updated: 3_000,
            model: Some("antigravity/gemini-3.5-pro".into()),
            agent: Some("build".into()),
        };
        store.add_message(&msg2).expect("msg2");
        store
            .put_part(&Part {
                id: PartId::new(),
                message_id: msg2.id.clone(),
                session_id: session.id.clone(),
                ordinal: 0,
                data: PartData::StepFinish {
                    reason: "stop".into(),
                    cost: 0.0,
                    tokens: Tokens {
                        input: 200,
                        output: 80,
                        reasoning: 40,
                        ..Default::default()
                    },
                },
                time_created: 3_500,
                time_updated: 3_500,
            })
            .expect("part2");

        // Legacy session without parts should contribute from session_v2.
        let mut legacy = Session::new(session.project_id.clone(), &session.directory);
        legacy.model = Some(ModelRef {
            provider_id: "openai".into(),
            model_id: "gpt-4o".into(),
            variant: None,
        });
        legacy.tokens = Tokens {
            input: 40,
            output: 10,
            ..Default::default()
        };
        legacy.cost = 0.05;
        legacy.time_updated = 4_000;
        store.create_session(&legacy).expect("legacy");

        let all = store.provider_usage(None).expect("all usage");
        assert_eq!(all.total_requests, 3);
        assert_eq!(all.total_sessions, 2);
        assert_eq!(all.providers.len(), 3);
        assert_eq!(all.total_tokens.input, 340);
        assert_eq!(all.total_tokens.output, 140);

        let recent = store.provider_usage(Some(2_000)).expect("windowed usage");
        assert_eq!(recent.total_requests, 2);
        assert_eq!(recent.providers.len(), 2);
        assert!(recent
            .providers
            .iter()
            .all(|p| p.provider_id != "anthropic"));
    }
}
