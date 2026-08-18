use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub type DbResult<T> = Result<T, rusqlite::Error>;

/// Matches the timestamp convention already used by the desktop app's own
/// SQLite schema (src-tauri/src/storage.rs), so a plain string comparison
/// sorts chronologically and both projects stay consistent if data is ever
/// compared side by side.
pub fn current_timestamp(connection: &Connection) -> DbResult<String> {
    connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
        row.get(0)
    })
}

pub fn open(path: &Path) -> DbResult<Connection> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let connection = Connection::open(path)?;
    connection.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;

        CREATE TABLE IF NOT EXISTS projects (
          id TEXT PRIMARY KEY,
          name TEXT NOT NULL,
          created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS access_tokens (
          token_hash TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          label TEXT NOT NULL,
          created_at TEXT NOT NULL,
          FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS invitations (
          code_hash TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          label TEXT NOT NULL,
          created_at TEXT NOT NULL,
          redeemed_at TEXT,
          FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        -- `seq` (not `received_at`) is the pagination cursor: events pushed
        -- in the same batch share one `received_at` timestamp (see
        -- current_timestamp, called once per request), so a timestamp-based
        -- cursor cannot distinguish their order. AUTOINCREMENT guarantees a
        -- strictly monotonic sequence regardless of timestamp precision.
        CREATE TABLE IF NOT EXISTS relayed_events (
          seq INTEGER PRIMARY KEY AUTOINCREMENT,
          id TEXT NOT NULL UNIQUE,
          project_id TEXT NOT NULL,
          event_type TEXT NOT NULL,
          season_id TEXT,
          actor_id TEXT NOT NULL,
          installation_id TEXT NOT NULL,
          occurred_at TEXT NOT NULL,
          payload_json TEXT NOT NULL,
          received_at TEXT NOT NULL,
          FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS relayed_events_project_idx
          ON relayed_events(project_id, seq);

        -- One row per project: the latest published public view snapshot,
        -- overwritten on each publish rather than appended (a cache, not
        -- an event log). payload_json is opaque here on purpose, same as
        -- relayed_events -- the desktop app is the only thing that knows
        -- what shape it is (an allow-listed leaderboard, see
        -- docs/roadmap.md Stage D), this server just stores and serves it.
        CREATE TABLE IF NOT EXISTS public_snapshots (
          project_id TEXT PRIMARY KEY,
          payload_json TEXT NOT NULL,
          updated_at TEXT NOT NULL,
          FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );
        ",
    )?;

    add_access_tokens_last_seen_column(&connection)?;

    Ok(connection)
}

/// `access_tokens` already existed in the wild before presence tracking
/// was added, so this is a separate `ALTER TABLE` rather than part of the
/// `CREATE TABLE IF NOT EXISTS` above (which only runs for a brand-new
/// database). SQLite's `ALTER TABLE ADD COLUMN` has no `IF NOT EXISTS`
/// form that the bundled SQLite version here accepts, so idempotency is
/// done by hand: attempt the ALTER, and treat "duplicate column name" as
/// success (the column is already there) while still propagating any
/// other error.
fn add_access_tokens_last_seen_column(connection: &Connection) -> DbResult<()> {
    match connection.execute("ALTER TABLE access_tokens ADD COLUMN last_seen_at TEXT", []) {
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(_, Some(message)))
            if message.contains("duplicate column name") =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

pub fn create_project(connection: &Connection, id: &str, name: &str, now: &str) -> DbResult<()> {
    connection.execute(
        "INSERT INTO projects (id, name, created_at) VALUES (?1, ?2, ?3)",
        params![id, name, now],
    )?;
    Ok(())
}

pub fn project_exists(connection: &Connection, project_id: &str) -> DbResult<bool> {
    connection
        .query_row(
            "SELECT 1 FROM projects WHERE id = ?1",
            params![project_id],
            |_row| Ok(()),
        )
        .optional()
        .map(|found| found.is_some())
}

pub fn create_invitation(
    connection: &Connection,
    code_hash: &str,
    project_id: &str,
    label: &str,
    now: &str,
) -> DbResult<()> {
    connection.execute(
        "INSERT INTO invitations (code_hash, project_id, label, created_at, redeemed_at)
         VALUES (?1, ?2, ?3, ?4, NULL)",
        params![code_hash, project_id, label, now],
    )?;
    Ok(())
}

pub struct InvitationRecord {
    pub project_id: String,
    pub redeemed_at: Option<String>,
}

pub fn find_invitation(
    connection: &Connection,
    code_hash: &str,
) -> DbResult<Option<InvitationRecord>> {
    connection
        .query_row(
            "SELECT project_id, redeemed_at FROM invitations WHERE code_hash = ?1",
            params![code_hash],
            |row| {
                Ok(InvitationRecord {
                    project_id: row.get(0)?,
                    redeemed_at: row.get(1)?,
                })
            },
        )
        .optional()
}

pub fn mark_invitation_redeemed(
    connection: &Connection,
    code_hash: &str,
    now: &str,
) -> DbResult<()> {
    connection.execute(
        "UPDATE invitations SET redeemed_at = ?2 WHERE code_hash = ?1",
        params![code_hash, now],
    )?;
    Ok(())
}

pub fn create_access_token(
    connection: &Connection,
    token_hash: &str,
    project_id: &str,
    label: &str,
    now: &str,
) -> DbResult<()> {
    connection.execute(
        "INSERT INTO access_tokens (token_hash, project_id, label, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![token_hash, project_id, label, now],
    )?;
    Ok(())
}

/// Returns the project id an access token is scoped to, if the token is valid.
pub fn project_for_access_token(
    connection: &Connection,
    token_hash: &str,
) -> DbResult<Option<String>> {
    connection
        .query_row(
            "SELECT project_id FROM access_tokens WHERE token_hash = ?1",
            params![token_hash],
            |row| row.get(0),
        )
        .optional()
}

pub fn touch_access_token_last_seen(
    connection: &Connection,
    token_hash: &str,
    now: &str,
) -> DbResult<()> {
    connection.execute(
        "UPDATE access_tokens SET last_seen_at = ?1 WHERE token_hash = ?2",
        params![now, token_hash],
    )?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceEntry {
    pub label: String,
    pub last_seen_at: Option<String>,
}

/// Ordered most-recently-seen first. SQLite treats NULL as smaller than
/// any other value, so `ORDER BY last_seen_at DESC` already puts
/// installations that have never sent a heartbeat at the end without
/// needing an explicit `NULLS LAST`.
pub fn list_presence(connection: &Connection, project_id: &str) -> DbResult<Vec<PresenceEntry>> {
    let mut statement = connection.prepare(
        "SELECT label, last_seen_at FROM access_tokens
         WHERE project_id = ?1
         ORDER BY last_seen_at DESC, created_at ASC",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(PresenceEntry {
            label: row.get(0)?,
            last_seen_at: row.get(1)?,
        })
    })?;

    let mut entries = Vec::new();
    for row in rows {
        entries.push(row?);
    }
    Ok(entries)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayedEvent {
    pub id: String,
    pub project_id: String,
    pub event_type: String,
    pub season_id: Option<String>,
    pub actor_id: String,
    pub installation_id: String,
    pub occurred_at: String,
    pub payload_json: serde_json::Value,
}

pub fn insert_event_if_new(
    connection: &Connection,
    event: &RelayedEvent,
    now: &str,
) -> DbResult<bool> {
    let changed = connection.execute(
        "INSERT OR IGNORE INTO relayed_events
          (id, project_id, event_type, season_id, actor_id, installation_id, occurred_at, payload_json, received_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            event.id,
            event.project_id,
            event.event_type,
            event.season_id,
            event.actor_id,
            event.installation_id,
            event.occurred_at,
            event.payload_json.to_string(),
            now
        ],
    )?;
    Ok(changed > 0)
}

pub fn events_since(
    connection: &Connection,
    project_id: &str,
    since_id: Option<&str>,
    limit: u32,
) -> DbResult<Vec<RelayedEvent>> {
    let cursor_seq: Option<i64> = match since_id {
        Some(id) => connection
            .query_row(
                "SELECT seq FROM relayed_events WHERE id = ?1 AND project_id = ?2",
                params![id, project_id],
                |row| row.get(0),
            )
            .optional()?,
        None => None,
    };

    let mut statement = connection.prepare(
        "SELECT id, project_id, event_type, season_id, actor_id, installation_id, occurred_at, payload_json
         FROM relayed_events
         WHERE project_id = ?1 AND (?2 IS NULL OR seq > ?2)
         ORDER BY seq ASC
         LIMIT ?3",
    )?;

    let rows = statement.query_map(params![project_id, cursor_seq, limit], |row| {
        let payload_text: String = row.get(7)?;
        Ok(RelayedEvent {
            id: row.get(0)?,
            project_id: row.get(1)?,
            event_type: row.get(2)?,
            season_id: row.get(3)?,
            actor_id: row.get(4)?,
            installation_id: row.get(5)?,
            occurred_at: row.get(6)?,
            payload_json: serde_json::from_str(&payload_text).unwrap_or(serde_json::Value::Null),
        })
    })?;

    let mut events = Vec::new();
    for row in rows {
        events.push(row?);
    }
    Ok(events)
}

pub fn upsert_public_snapshot(
    connection: &Connection,
    project_id: &str,
    payload_json: &str,
    now: &str,
) -> DbResult<()> {
    connection.execute(
        "INSERT INTO public_snapshots (project_id, payload_json, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(project_id) DO UPDATE SET
           payload_json = excluded.payload_json,
           updated_at = excluded.updated_at",
        params![project_id, payload_json, now],
    )?;
    Ok(())
}

pub struct PublicSnapshotRecord {
    pub payload_json: serde_json::Value,
    pub updated_at: String,
}

pub fn find_public_snapshot(
    connection: &Connection,
    project_id: &str,
) -> DbResult<Option<PublicSnapshotRecord>> {
    connection
        .query_row(
            "SELECT payload_json, updated_at FROM public_snapshots WHERE project_id = ?1",
            params![project_id],
            |row| {
                let payload_text: String = row.get(0)?;
                Ok(PublicSnapshotRecord {
                    payload_json: serde_json::from_str(&payload_text)
                        .unwrap_or(serde_json::Value::Null),
                    updated_at: row.get(1)?,
                })
            },
        )
        .optional()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "poolaupot-sync-server-db-test-{}.sqlite",
            uuid::Uuid::new_v4()
        ))
    }

    /// Regression test for the `ALTER TABLE ... ADD COLUMN` idempotency
    /// hand-rolled in `add_access_tokens_last_seen_column`: opening the
    /// same database file twice (as happens on every server restart)
    /// must not fail the second time just because the column is already
    /// there.
    #[test]
    fn opening_the_same_database_twice_does_not_fail_on_the_second_alter_table() {
        let path = temp_db_path();

        open(&path).expect("first open should create the schema");
        open(&path).expect("second open should not fail on the already-added column");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn presence_is_updated_by_a_heartbeat_and_listed_most_recent_first() {
        let path = temp_db_path();
        let connection = open(&path).expect("database should open");

        create_project(
            &connection,
            "p1",
            "Test project",
            "2026-08-19T10:00:00.000Z",
        )
        .expect("project should create");
        create_access_token(
            &connection,
            "hash_a",
            "p1",
            "Installation A",
            "2026-08-19T10:00:00.000Z",
        )
        .expect("token A should create");
        create_access_token(
            &connection,
            "hash_b",
            "p1",
            "Installation B",
            "2026-08-19T10:00:01.000Z",
        )
        .expect("token B should create");

        // Before any heartbeat, both installations show up with no
        // last_seen_at rather than being missing entirely.
        let before = list_presence(&connection, "p1").expect("presence should list");
        assert_eq!(before.len(), 2);
        assert!(before.iter().all(|entry| entry.last_seen_at.is_none()));

        touch_access_token_last_seen(&connection, "hash_b", "2026-08-19T10:05:00.000Z")
            .expect("heartbeat should update");

        let after = list_presence(&connection, "p1").expect("presence should list");
        assert_eq!(after.len(), 2);
        // The one with a heartbeat sorts first, even though it was
        // created after the other.
        assert_eq!(after[0].label, "Installation B");
        assert_eq!(
            after[0].last_seen_at,
            Some("2026-08-19T10:05:00.000Z".to_string())
        );
        assert_eq!(after[1].label, "Installation A");
        assert!(after[1].last_seen_at.is_none());

        let _ = std::fs::remove_file(&path);
    }
}
