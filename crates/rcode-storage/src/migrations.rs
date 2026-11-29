use crate::{Error, Result, Store};

/// Ordered migrations. Adding a migration is append-only: never edit a shipped one.
const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_init",
        r#"
    CREATE TABLE IF NOT EXISTS kv (
      key TEXT PRIMARY KEY,
      value TEXT NOT NULL,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS project (
      id TEXT PRIMARY KEY,
      worktree TEXT NOT NULL,
      vcs TEXT,
      name TEXT,
      icon_color TEXT,
      sandboxes TEXT NOT NULL DEFAULT '[]',
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL,
      time_active INTEGER NOT NULL DEFAULT 0,
      time_archived INTEGER
    );

    CREATE TABLE IF NOT EXISTS project_directory (
      project_id TEXT NOT NULL,
      directory TEXT NOT NULL,
      type TEXT,
      time_created INTEGER NOT NULL,
      PRIMARY KEY (project_id, directory),
      FOREIGN KEY (project_id) REFERENCES project(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS workspace (
      id TEXT PRIMARY KEY,
      provider TEXT NOT NULL,
      binding TEXT,
      created_at INTEGER NOT NULL,
      last_used_at INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS session_v2 (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL,
      workspace_id TEXT,
      parent_id TEXT,
      fork_session_id TEXT,
      fork_boundary TEXT,
      slug TEXT NOT NULL,
      directory TEXT NOT NULL,
      path TEXT,
      title TEXT,
      version TEXT NOT NULL,
      share_url TEXT,
      summary_additions INTEGER,
      summary_deletions INTEGER,
      summary_files INTEGER,
      summary_diffs TEXT,
      metadata TEXT,
      cost REAL NOT NULL DEFAULT 0,
      tokens_input INTEGER NOT NULL DEFAULT 0,
      tokens_output INTEGER NOT NULL DEFAULT 0,
      tokens_reasoning INTEGER NOT NULL DEFAULT 0,
      tokens_cache_read INTEGER NOT NULL DEFAULT 0,
      tokens_cache_write INTEGER NOT NULL DEFAULT 0,
      revert TEXT,
      permission TEXT,
      agent TEXT,
      model TEXT,
      read_only INTEGER NOT NULL DEFAULT 0,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL,
      time_compacting INTEGER,
      time_archived INTEGER,
      time_suspended INTEGER,
      FOREIGN KEY (project_id) REFERENCES project(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS session_message (
      id TEXT PRIMARY KEY,
      session_id TEXT NOT NULL,
      type TEXT NOT NULL,
      seq INTEGER NOT NULL,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL,
      data TEXT NOT NULL,
      FOREIGN KEY (session_id) REFERENCES session_v2(id) ON DELETE CASCADE
    );
    CREATE UNIQUE INDEX IF NOT EXISTS session_message_session_seq_idx
      ON session_message (session_id, seq);

    CREATE TABLE IF NOT EXISTS session_part (
      message_id TEXT NOT NULL,
      session_id TEXT NOT NULL,
      ordinal INTEGER NOT NULL,
      type TEXT NOT NULL,
      call_id TEXT,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL,
      data TEXT NOT NULL,
      PRIMARY KEY (message_id, ordinal),
      FOREIGN KEY (message_id) REFERENCES session_message(id) ON DELETE CASCADE,
      FOREIGN KEY (session_id) REFERENCES session_v2(id) ON DELETE CASCADE
    );
    CREATE INDEX IF NOT EXISTS session_part_session_message_idx
      ON session_part (session_id, message_id, ordinal);

    CREATE TABLE IF NOT EXISTS session_inbox (
      id TEXT PRIMARY KEY,
      session_id TEXT NOT NULL,
      data TEXT NOT NULL,
      time_created INTEGER NOT NULL,
      FOREIGN KEY (session_id) REFERENCES session_v2(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS permission (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL,
      action TEXT NOT NULL,
      resource TEXT NOT NULL,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL,
      FOREIGN KEY (project_id) REFERENCES project(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS credential (
      id TEXT PRIMARY KEY,
      integration_id TEXT,
      label TEXT NOT NULL,
      method_id TEXT,
      active INTEGER,
      metadata TEXT NOT NULL DEFAULT '{}',
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS event_sequence (
      aggregate_id TEXT PRIMARY KEY,
      seq INTEGER NOT NULL,
      owner_id TEXT
    );

    CREATE TABLE IF NOT EXISTS event (
      id TEXT PRIMARY KEY,
      aggregate_id TEXT NOT NULL,
      seq INTEGER NOT NULL,
      created INTEGER NOT NULL DEFAULT 0,
      type TEXT NOT NULL,
      data TEXT NOT NULL,
      FOREIGN KEY (aggregate_id) REFERENCES event_sequence(aggregate_id) ON DELETE CASCADE
    );
    CREATE UNIQUE INDEX IF NOT EXISTS event_aggregate_seq_idx ON event (aggregate_id, seq);

    CREATE TABLE IF NOT EXISTS blob (
      hash TEXT PRIMARY KEY,
      mime TEXT NOT NULL,
      bytes INTEGER NOT NULL,
      data BLOB NOT NULL,
      time_created INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS job (
      notification_id TEXT PRIMARY KEY,
      id TEXT NOT NULL,
      session_id TEXT NOT NULL,
      kind TEXT NOT NULL,
      title TEXT,
      status TEXT NOT NULL,
      data TEXT NOT NULL DEFAULT '{}',
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS schedule (
      id TEXT PRIMARY KEY,
      session_id TEXT NOT NULL,
      cron TEXT NOT NULL,
      prompt TEXT NOT NULL,
      enabled INTEGER NOT NULL DEFAULT 1,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS worktree (
      project_id TEXT NOT NULL,
      directory TEXT NOT NULL,
      strategy TEXT,
      time_created INTEGER NOT NULL,
      PRIMARY KEY (project_id, directory),
      FOREIGN KEY (project_id) REFERENCES project(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS mission (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL,
      session_id TEXT,
      title TEXT NOT NULL,
      status TEXT NOT NULL,
      workspace TEXT NOT NULL,
      diff TEXT,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL
    );

    CREATE INDEX IF NOT EXISTS session_v2_project_idx ON session_v2 (project_id);
    CREATE INDEX IF NOT EXISTS session_v2_parent_idx ON session_v2 (parent_id);
    "#,
    ),
    (
        "0002_session_state",
        r#"
    CREATE TABLE IF NOT EXISTS session_state (
      session_id TEXT PRIMARY KEY,
      state TEXT NOT NULL,
      attention TEXT NOT NULL,
      since INTEGER NOT NULL,
      current_action TEXT,
      last_outcome TEXT,
      unread INTEGER NOT NULL DEFAULT 0,
      reviewed_at INTEGER,
      updated INTEGER NOT NULL,
      FOREIGN KEY (session_id) REFERENCES session_v2(id) ON DELETE CASCADE
    );
    CREATE INDEX IF NOT EXISTS session_state_attention_idx
      ON session_state (attention, since);
    INSERT OR IGNORE INTO session_state
      (session_id, state, attention, since, current_action, last_outcome, unread, reviewed_at, updated)
    SELECT id,
      CASE WHEN read_only = 1 THEN 'read_only' ELSE 'idle' END,
      'none',
      time_updated,
      NULL,
      NULL,
      0,
      NULL,
      time_updated
    FROM session_v2;
    "#,
    ),
    (
        "0003_search_index",
        r#"
    CREATE VIRTUAL TABLE IF NOT EXISTS search_index USING fts5(
      session_id UNINDEXED,
      message_id UNINDEXED,
      title,
      body,
      tokenize = 'unicode61'
    );

    CREATE TRIGGER IF NOT EXISTS search_part_insert AFTER INSERT ON session_part
    WHEN NEW.type IN ('text', 'reasoning')
    BEGIN
      INSERT INTO search_index (rowid, session_id, message_id, title, body)
      VALUES (
        NEW.rowid,
        NEW.session_id,
        NEW.message_id,
        COALESCE((SELECT title FROM session_v2 WHERE id = NEW.session_id), ''),
        COALESCE(json_extract(NEW.data, '$.text'), '')
      );
    END;

    CREATE TRIGGER IF NOT EXISTS search_part_delete AFTER DELETE ON session_part
    BEGIN
      DELETE FROM search_index WHERE rowid = OLD.rowid;
    END;

    CREATE TRIGGER IF NOT EXISTS search_part_update
    AFTER UPDATE OF data, type ON session_part
    BEGIN
      DELETE FROM search_index WHERE rowid = OLD.rowid;
      INSERT INTO search_index (rowid, session_id, message_id, title, body)
      SELECT
        NEW.rowid,
        NEW.session_id,
        NEW.message_id,
        COALESCE((SELECT title FROM session_v2 WHERE id = NEW.session_id), ''),
        COALESCE(json_extract(NEW.data, '$.text'), '')
      WHERE NEW.type IN ('text', 'reasoning');
    END;

    INSERT INTO search_index (rowid, session_id, message_id, title, body)
    SELECT
      p.rowid,
      p.session_id,
      p.message_id,
      COALESCE(s.title, ''),
      json_extract(p.data, '$.text')
    FROM session_part p
    JOIN session_v2 s ON s.id = p.session_id
    WHERE p.type IN ('text', 'reasoning')
      AND json_valid(p.data)
      AND length(COALESCE(json_extract(p.data, '$.text'), '')) > 0;
    "#,
    ),
    (
        "0004_kern_v2_workspace",
        r#"
    ALTER TABLE project ADD COLUMN icon TEXT;
    ALTER TABLE project ADD COLUMN instructions TEXT;
    ALTER TABLE project ADD COLUMN default_model TEXT;
    ALTER TABLE project ADD COLUMN default_agent TEXT;
    ALTER TABLE session_state ADD COLUMN dismissed_at INTEGER;

    CREATE TABLE IF NOT EXISTS sticky_note (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL,
      title TEXT NOT NULL DEFAULT '',
      body TEXT NOT NULL DEFAULT '',
      color TEXT NOT NULL DEFAULT 'amber',
      pinned INTEGER NOT NULL DEFAULT 0,
      time_created INTEGER NOT NULL,
      time_updated INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS sticky_note_project_idx
      ON sticky_note(project_id, pinned DESC, time_updated DESC);
    "#,
    ),
];

pub(crate) fn migrate(store: &Store) -> Result<()> {
    let db = store.db()?;
    db.execute(
        "CREATE TABLE IF NOT EXISTS migration (id TEXT PRIMARY KEY, time_completed INTEGER NOT NULL)",
        [],
    )?;
    for (id, sql) in MIGRATIONS {
        let applied: Option<String> = db
            .query_row("SELECT id FROM migration WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .ok();
        if applied.is_some() {
            continue;
        }
        db.execute_batch(sql)?;
        db.execute(
            "INSERT INTO migration (id, time_completed) VALUES (?1, ?2)",
            rusqlite::params![id, rcode_schema::now_ms()],
        )?;
        tracing::info!(migration = id, "applied database migration");
    }
    if MIGRATIONS.is_empty() {
        return Err(Error::Invalid("no migrations defined".into()));
    }
    Ok(())
}
