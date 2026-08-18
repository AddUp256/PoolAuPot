use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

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
    add_access_tokens_id_and_revoked_at_columns(&connection)?;
    add_role_columns(&connection)?;

    Ok(connection)
}

/// The three roles a token (and the invitation that mints it) can carry,
/// ranked so a handler can ask "does this token have at least role X"
/// with one integer comparison. `viewer` can only read (pull, presence,
/// the SSE stream); `organizer` additionally can push events and publish
/// the public snapshot -- this is what every access token was, implicitly,
/// before roles existed; `owner` additionally can mint invitations and
/// list/revoke access tokens for its own project, without needing the
/// server's one global admin token. Unrecognized strings rank as `None`
/// rather than defaulting to something permissive, so a typo or bad data
/// fails closed.
pub const VALID_ROLES: [&str; 3] = ["viewer", "organizer", "owner"];

pub fn role_rank(role: &str) -> Option<u8> {
    match role {
        "viewer" => Some(0),
        "organizer" => Some(1),
        "owner" => Some(2),
        _ => None,
    }
}

/// Adds `role` to both `access_tokens` and `invitations`. Same idempotent-
/// ALTER-TABLE pattern as the other access-token column migrations, for
/// the same reason (no `ADD COLUMN IF NOT EXISTS` in the bundled SQLite
/// version). Backfilled to `'organizer'` for rows that predate roles --
/// that's exactly what every access token implicitly was before this
/// migration (could push/pull/publish, nothing more, nothing less), so
/// this is not a behavior change for anyone already joined.
fn add_role_columns(connection: &Connection) -> DbResult<()> {
    for statement in [
        "ALTER TABLE access_tokens ADD COLUMN role TEXT",
        "ALTER TABLE invitations ADD COLUMN role TEXT",
    ] {
        match connection.execute(statement, []) {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(_, Some(message)))
                if message.contains("duplicate column name") => {}
            Err(error) => return Err(error),
        }
    }

    connection.execute(
        "UPDATE access_tokens SET role = 'organizer' WHERE role IS NULL",
        [],
    )?;
    connection.execute(
        "UPDATE invitations SET role = 'organizer' WHERE role IS NULL",
        [],
    )?;

    Ok(())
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

/// Adds `id` (a stable, non-secret handle an admin can use to list/revoke
/// one specific access token, distinct from `token_hash` -- the internal
/// column stays free of anything ever exposed over the admin API) and
/// `revoked_at` (NULL means active; set once, never cleared -- there is
/// no "un-revoke", matching every other soft-delete-by-timestamp column
/// in this schema). Same idempotent-ALTER-TABLE pattern as
/// `add_access_tokens_last_seen_column`, for the same reason (the bundled
/// SQLite version has no `ADD COLUMN IF NOT EXISTS`).
///
/// Rows that existed before this migration ran have no `id` yet after the
/// `ALTER TABLE` alone (it can only add a column, not populate it) --
/// backfilled with a random 128-bit hex string generated in SQL so a
/// server upgraded in place doesn't end up with un-revokable
/// already-joined installations.
fn add_access_tokens_id_and_revoked_at_columns(connection: &Connection) -> DbResult<()> {
    for statement in [
        "ALTER TABLE access_tokens ADD COLUMN id TEXT",
        "ALTER TABLE access_tokens ADD COLUMN revoked_at TEXT",
    ] {
        match connection.execute(statement, []) {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(_, Some(message)))
                if message.contains("duplicate column name") => {}
            Err(error) => return Err(error),
        }
    }

    connection.execute(
        "UPDATE access_tokens SET id = lower(hex(randomblob(16))) WHERE id IS NULL",
        [],
    )?;

    Ok(())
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
    role: &str,
    now: &str,
) -> DbResult<()> {
    connection.execute(
        "INSERT INTO invitations (code_hash, project_id, label, role, created_at, redeemed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
        params![code_hash, project_id, label, role, now],
    )?;
    Ok(())
}

pub struct InvitationRecord {
    pub project_id: String,
    pub role: String,
    pub redeemed_at: Option<String>,
}

pub fn find_invitation(
    connection: &Connection,
    code_hash: &str,
) -> DbResult<Option<InvitationRecord>> {
    connection
        .query_row(
            "SELECT project_id, role, redeemed_at FROM invitations WHERE code_hash = ?1",
            params![code_hash],
            |row| {
                Ok(InvitationRecord {
                    project_id: row.get(0)?,
                    role: row.get(1)?,
                    redeemed_at: row.get(2)?,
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
    role: &str,
    now: &str,
) -> DbResult<()> {
    let id = Uuid::new_v4().to_string();
    connection.execute(
        "INSERT INTO access_tokens (token_hash, project_id, label, created_at, id, role)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![token_hash, project_id, label, now, id, role],
    )?;
    Ok(())
}

pub struct AuthorizedToken {
    pub project_id: String,
    pub role: String,
}

/// Returns the project id and role an access token is authorized for, if
/// the token is valid *and not revoked* -- this is the one place that
/// decision is made, so `revoke_access_token` takes effect on every
/// authenticated route (push, pull, presence, the SSE stream, publishing
/// a public snapshot, and the owner-only invitation/token-management
/// routes) through this single check, not a list that has to be kept in
/// sync by hand.
pub fn authorize_access_token(
    connection: &Connection,
    token_hash: &str,
) -> DbResult<Option<AuthorizedToken>> {
    connection
        .query_row(
            "SELECT project_id, role FROM access_tokens WHERE token_hash = ?1 AND revoked_at IS NULL",
            params![token_hash],
            |row| {
                Ok(AuthorizedToken {
                    project_id: row.get(0)?,
                    role: row.get(1)?,
                })
            },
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
pub struct AccessTokenSummary {
    pub id: String,
    pub label: String,
    pub role: String,
    pub created_at: String,
    pub last_seen_at: Option<String>,
    pub revoked_at: Option<String>,
}

/// Every access token ever issued for a project, including already-revoked
/// ones (with `revoked_at` populated) -- an admin auditing "who has access"
/// should see the full history, not just the currently-active set, the
/// same never-hard-delete philosophy as every audit event in the desktop
/// app's own schema.
pub fn list_access_tokens(
    connection: &Connection,
    project_id: &str,
) -> DbResult<Vec<AccessTokenSummary>> {
    let mut statement = connection.prepare(
        "SELECT id, label, role, created_at, last_seen_at, revoked_at FROM access_tokens
         WHERE project_id = ?1
         ORDER BY created_at ASC",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(AccessTokenSummary {
            id: row.get(0)?,
            label: row.get(1)?,
            role: row.get(2)?,
            created_at: row.get(3)?,
            last_seen_at: row.get(4)?,
            revoked_at: row.get(5)?,
        })
    })?;

    let mut tokens = Vec::new();
    for row in rows {
        tokens.push(row?);
    }
    Ok(tokens)
}

/// Revokes one access token by its (non-secret) `id`, scoped to a project
/// so an admin can't accidentally revoke a token belonging to a different
/// project by guessing/reusing an id. Returns `true` if a matching row was
/// found (whether or not it was already revoked), `false` if no token
/// with that id exists for this project -- callers use that to decide
/// between `204` and `404`. Idempotent: revoking an already-revoked token
/// again keeps its original `revoked_at` (via `COALESCE`) rather than
/// overwriting it with a newer timestamp.
pub fn revoke_access_token(
    connection: &Connection,
    project_id: &str,
    id: &str,
    now: &str,
) -> DbResult<bool> {
    let changed = connection.execute(
        "UPDATE access_tokens SET revoked_at = COALESCE(revoked_at, ?1)
         WHERE id = ?2 AND project_id = ?3",
        params![now, id, project_id],
    )?;
    Ok(changed > 0)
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
            "organizer",
            "2026-08-19T10:00:00.000Z",
        )
        .expect("token A should create");
        create_access_token(
            &connection,
            "hash_b",
            "p1",
            "Installation B",
            "organizer",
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

    #[test]
    fn revoking_one_access_token_does_not_affect_another_or_require_rotating_it() {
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
            "organizer",
            "2026-08-19T10:00:00.000Z",
        )
        .expect("token A should create");
        create_access_token(
            &connection,
            "hash_b",
            "p1",
            "Installation B",
            "organizer",
            "2026-08-19T10:00:01.000Z",
        )
        .expect("token B should create");

        // Both tokens are valid before either is revoked.
        assert_eq!(
            authorize_access_token(&connection, "hash_a")
                .unwrap()
                .map(|token| token.project_id),
            Some("p1".to_string())
        );
        assert_eq!(
            authorize_access_token(&connection, "hash_b")
                .unwrap()
                .map(|token| token.project_id),
            Some("p1".to_string())
        );

        let tokens = list_access_tokens(&connection, "p1").expect("tokens should list");
        assert_eq!(tokens.len(), 2);
        let id_a = tokens
            .iter()
            .find(|token| token.label == "Installation A")
            .expect("token A should be listed")
            .id
            .clone();

        let found = revoke_access_token(&connection, "p1", &id_a, "2026-08-19T11:00:00.000Z")
            .expect("revoke should succeed");
        assert!(found);

        // Installation A's token no longer authenticates; Installation
        // B's is completely untouched -- the whole point of revoking by
        // id instead of rotating the project's one shared secret.
        assert!(authorize_access_token(&connection, "hash_a")
            .unwrap()
            .is_none());
        assert_eq!(
            authorize_access_token(&connection, "hash_b")
                .unwrap()
                .map(|token| token.project_id),
            Some("p1".to_string())
        );

        let tokens = list_access_tokens(&connection, "p1").expect("tokens should list");
        let revoked = tokens
            .iter()
            .find(|token| token.label == "Installation A")
            .expect("revoked token should still be listed");
        assert_eq!(
            revoked.revoked_at,
            Some("2026-08-19T11:00:00.000Z".to_string())
        );
        let still_active = tokens
            .iter()
            .find(|token| token.label == "Installation B")
            .expect("installation B should still be listed");
        assert!(still_active.revoked_at.is_none());

        // Revoking again is a no-op that keeps the original timestamp,
        // not an error and not a timestamp bump.
        let found_again = revoke_access_token(&connection, "p1", &id_a, "2026-08-19T12:00:00.000Z")
            .expect("re-revoking should not error");
        assert!(found_again);
        let tokens = list_access_tokens(&connection, "p1").expect("tokens should list");
        let revoked_again = tokens
            .iter()
            .find(|token| token.label == "Installation A")
            .unwrap();
        assert_eq!(
            revoked_again.revoked_at,
            Some("2026-08-19T11:00:00.000Z".to_string())
        );

        // An unknown id (or one scoped to a different project) is
        // reported as not found rather than silently succeeding.
        let found_unknown = revoke_access_token(
            &connection,
            "p1",
            "not-a-real-id",
            "2026-08-19T13:00:00.000Z",
        )
        .expect("revoking an unknown id should not error");
        assert!(!found_unknown);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn access_token_ids_are_backfilled_for_rows_that_predate_the_id_column() {
        let path = temp_db_path();
        let connection = open(&path).expect("database should open");

        create_project(
            &connection,
            "p1",
            "Test project",
            "2026-08-19T10:00:00.000Z",
        )
        .expect("project should create");
        connection
            .execute(
                "INSERT INTO access_tokens (token_hash, project_id, label, role, created_at)
                 VALUES ('legacy_hash', 'p1', 'Legacy installation', 'organizer', '2026-08-19T09:00:00.000Z')",
                [],
            )
            .expect("simulating a pre-migration row should succeed");

        // Re-running the id/revoked_at migration (as happens on every
        // server restart) must backfill the legacy row rather than
        // leaving it permanently un-revokable.
        add_access_tokens_id_and_revoked_at_columns(&connection)
            .expect("re-running the migration should not fail");

        let tokens = list_access_tokens(&connection, "p1").expect("tokens should list");
        let legacy = tokens
            .iter()
            .find(|token| token.label == "Legacy installation")
            .expect("legacy token should be listed");
        assert!(!legacy.id.is_empty());

        let found = revoke_access_token(&connection, "p1", &legacy.id, "2026-08-19T14:00:00.000Z")
            .expect("revoking the backfilled id should succeed");
        assert!(found);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn role_rank_orders_viewer_below_organizer_below_owner_and_rejects_unknown_strings() {
        assert!(role_rank("viewer") < role_rank("organizer"));
        assert!(role_rank("organizer") < role_rank("owner"));
        assert_eq!(role_rank("not-a-real-role"), None);
    }

    #[test]
    fn access_token_roles_are_backfilled_to_organizer_for_rows_that_predate_the_role_column() {
        let path = temp_db_path();
        let connection = open(&path).expect("database should open");

        create_project(
            &connection,
            "p1",
            "Test project",
            "2026-08-19T10:00:00.000Z",
        )
        .expect("project should create");
        connection
            .execute(
                "INSERT INTO access_tokens (token_hash, project_id, label, created_at)
                 VALUES ('legacy_hash', 'p1', 'Legacy installation', '2026-08-19T09:00:00.000Z')",
                [],
            )
            .expect("simulating a pre-role row should succeed");

        // Re-running the role migration (as happens on every server
        // restart) must backfill the legacy row to 'organizer' -- exactly
        // what every access token implicitly was before roles existed --
        // rather than leaving it with no role at all.
        add_role_columns(&connection).expect("re-running the role migration should not fail");

        let authorized = authorize_access_token(&connection, "legacy_hash")
            .expect("lookup should succeed")
            .expect("legacy token should still authorize");
        assert_eq!(authorized.role, "organizer");

        let _ = std::fs::remove_file(&path);
    }
}
