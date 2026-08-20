use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use unicode_normalization::UnicodeNormalization;

const DATABASE_FILE_NAME: &str = "poolaupot.sqlite3";
const LATEST_SCHEMA_VERSION: i64 = 12;

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "local_project_core",
        sql: r#"
CREATE TABLE IF NOT EXISTS installations (
  id TEXT PRIMARY KEY,
  label TEXT NOT NULL,
  created_at TEXT NOT NULL,
  last_seen_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  local_state TEXT NOT NULL DEFAULT 'active',
  sync_mode TEXT NOT NULL DEFAULT 'manual',
  configuration_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS seasons (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  name TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'active',
  starts_at TEXT,
  ends_at TEXT,
  configuration_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS participants (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  normalized_game_name TEXT NOT NULL,
  status TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS participants_project_game_name_idx
  ON participants(project_id, normalized_game_name);

CREATE TABLE IF NOT EXISTS platform_identities (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  platform TEXT NOT NULL,
  stable_platform_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  linked_at TEXT NOT NULL,
  revoked_at TEXT,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (participant_id) REFERENCES participants(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS platform_identities_unique_idx
  ON platform_identities(project_id, platform, stable_platform_id);

CREATE TABLE IF NOT EXISTS participation_queues (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  season_id TEXT NOT NULL,
  label TEXT NOT NULL,
  state TEXT NOT NULL,
  snapshot_json TEXT,
  opened_at TEXT,
  closed_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (season_id) REFERENCES seasons(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS queue_entries (
  id TEXT PRIMARY KEY,
  queue_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  state TEXT NOT NULL,
  joined_at TEXT NOT NULL,
  left_at TEXT,
  source TEXT NOT NULL,
  FOREIGN KEY (queue_id) REFERENCES participation_queues(id) ON DELETE CASCADE,
  FOREIGN KEY (participant_id) REFERENCES participants(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS queue_entries_active_unique_idx
  ON queue_entries(queue_id, participant_id)
  WHERE left_at IS NULL;

CREATE TABLE IF NOT EXISTS domain_events (
  id TEXT PRIMARY KEY,
  event_type TEXT NOT NULL,
  project_id TEXT NOT NULL,
  season_id TEXT,
  actor_id TEXT NOT NULL,
  installation_id TEXT NOT NULL,
  occurred_at TEXT NOT NULL,
  payload_json TEXT NOT NULL,
  sync_state TEXT NOT NULL DEFAULT 'local',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (season_id) REFERENCES seasons(id) ON DELETE SET NULL,
  FOREIGN KEY (installation_id) REFERENCES installations(id)
);

CREATE INDEX IF NOT EXISTS domain_events_project_time_idx
  ON domain_events(project_id, occurred_at);

CREATE INDEX IF NOT EXISTS domain_events_sync_state_idx
  ON domain_events(sync_state, occurred_at);

CREATE TABLE IF NOT EXISTS snapshots (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  season_id TEXT,
  reason TEXT NOT NULL,
  payload_json TEXT NOT NULL,
  created_at TEXT NOT NULL,
  actor_id TEXT NOT NULL,
  installation_id TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (season_id) REFERENCES seasons(id) ON DELETE SET NULL,
  FOREIGN KEY (installation_id) REFERENCES installations(id)
);
"#,
    },
    Migration {
        version: 2,
        name: "identity_link_requests",
        sql: r#"
CREATE TABLE IF NOT EXISTS identity_link_requests (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  platform TEXT NOT NULL,
  stable_platform_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  normalized_game_name TEXT NOT NULL,
  status TEXT NOT NULL,
  requested_at TEXT NOT NULL,
  resolved_at TEXT,
  actor_id TEXT NOT NULL,
  installation_id TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (participant_id) REFERENCES participants(id) ON DELETE CASCADE,
  FOREIGN KEY (installation_id) REFERENCES installations(id)
);

CREATE UNIQUE INDEX IF NOT EXISTS identity_link_requests_pending_unique_idx
  ON identity_link_requests(project_id, platform, stable_platform_id)
  WHERE status = 'pending';

CREATE INDEX IF NOT EXISTS identity_link_requests_project_status_idx
  ON identity_link_requests(project_id, status, requested_at);
"#,
    },
    Migration {
        version: 3,
        name: "matches_and_results",
        sql: r#"
CREATE TABLE IF NOT EXISTS matches (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  season_id TEXT,
  participant_a_id TEXT NOT NULL,
  participant_b_id TEXT NOT NULL,
  winner_id TEXT,
  status TEXT NOT NULL DEFAULT 'pending',
  source TEXT NOT NULL DEFAULT 'manual',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (season_id) REFERENCES seasons(id) ON DELETE SET NULL,
  FOREIGN KEY (participant_a_id) REFERENCES participants(id) ON DELETE RESTRICT,
  FOREIGN KEY (participant_b_id) REFERENCES participants(id) ON DELETE RESTRICT,
  FOREIGN KEY (winner_id) REFERENCES participants(id) ON DELETE SET NULL,
  CHECK (participant_a_id <> participant_b_id),
  CHECK (winner_id IS NULL OR winner_id = participant_a_id OR winner_id = participant_b_id),
  CHECK (status IN ('pending', 'completed', 'voided'))
);

CREATE INDEX IF NOT EXISTS matches_project_idx
  ON matches(project_id, created_at);

CREATE INDEX IF NOT EXISTS matches_season_idx
  ON matches(season_id, created_at);
"#,
    },
    Migration {
        version: 4,
        name: "match_result_kinds",
        sql: r#"
ALTER TABLE matches ADD COLUMN result_type TEXT NOT NULL DEFAULT 'pending';
ALTER TABLE matches ADD COLUMN forfeit_participant_id TEXT;

UPDATE matches
SET result_type = CASE
  WHEN status = 'completed' AND winner_id IS NOT NULL THEN 'win'
  WHEN status = 'completed' AND winner_id IS NULL THEN 'draw'
  WHEN status = 'voided' THEN 'voided'
  ELSE 'pending'
END
WHERE result_type = 'pending';
"#,
    },
    Migration {
        version: 5,
        name: "automation_rules",
        sql: r#"
CREATE TABLE IF NOT EXISTS automation_rules (
  id TEXT NOT NULL,
  project_id TEXT NOT NULL,
  label TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  trigger TEXT NOT NULL,
  actions_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (project_id, id),
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  CHECK (enabled IN (0, 1)),
  CHECK (trigger IN ('manual', 'participation.joined', 'draw.completed', 'match.result.recorded'))
);

CREATE INDEX IF NOT EXISTS automation_rules_project_trigger_idx
  ON automation_rules(project_id, trigger, enabled);
"#,
    },
    Migration {
        version: 6,
        name: "asset_links",
        sql: r#"
CREATE TABLE IF NOT EXISTS asset_links (
  project_id TEXT NOT NULL,
  slot_id TEXT NOT NULL,
  file_path TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (project_id, slot_id),
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
"#,
    },
    Migration {
        version: 7,
        name: "sync_cursors",
        sql: r#"
CREATE TABLE IF NOT EXISTS sync_cursors (
  project_id TEXT PRIMARY KEY,
  last_pulled_event_id TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
"#,
    },
    Migration {
        version: 8,
        name: "sync_conflicts",
        sql: r#"
CREATE TABLE IF NOT EXISTS sync_conflicts (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  entity_key TEXT NOT NULL,
  local_event_id TEXT NOT NULL,
  local_event_type TEXT NOT NULL,
  local_payload_json TEXT NOT NULL,
  remote_event_id TEXT NOT NULL,
  remote_event_type TEXT NOT NULL,
  remote_payload_json TEXT NOT NULL,
  remote_installation_id TEXT NOT NULL,
  detected_at TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending',
  resolution TEXT,
  resolved_at TEXT,
  resolution_event_id TEXT,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS sync_conflicts_project_status_idx
  ON sync_conflicts(project_id, status);
"#,
    },
    Migration {
        version: 9,
        name: "participant_ban_events",
        sql: r#"
CREATE TABLE IF NOT EXISTS participant_ban_events (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  season_id TEXT,
  scope TEXT NOT NULL,
  reason TEXT,
  created_at TEXT NOT NULL,
  actor_id TEXT NOT NULL,
  installation_id TEXT NOT NULL,
  lifted_at TEXT,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (participant_id) REFERENCES participants(id) ON DELETE CASCADE,
  FOREIGN KEY (season_id) REFERENCES seasons(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS participant_ban_events_participant_idx
  ON participant_ban_events(project_id, participant_id, lifted_at);
"#,
    },
    Migration {
        version: 10,
        name: "installation_acquisition_mode",
        sql: r#"
ALTER TABLE installations ADD COLUMN acquisition_mode TEXT NOT NULL DEFAULT 'direct';
"#,
    },
    Migration {
        version: 11,
        name: "participant_suspensions",
        sql: r#"
CREATE TABLE IF NOT EXISTS participant_suspensions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  penalty_points INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  actor_id TEXT NOT NULL,
  installation_id TEXT NOT NULL,
  lifted_at TEXT,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
  FOREIGN KEY (participant_id) REFERENCES participants(id) ON DELETE CASCADE,
  FOREIGN KEY (installation_id) REFERENCES installations(id)
);

CREATE INDEX IF NOT EXISTS participant_suspensions_participant_idx
  ON participant_suspensions(project_id, participant_id, lifted_at);
"#,
    },
    Migration {
        version: 12,
        name: "duel_rules",
        sql: r#"
CREATE TABLE IF NOT EXISTS duel_rules (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  name TEXT NOT NULL,
  description TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS duel_rules_project_idx
  ON duel_rules(project_id, created_at);
"#,
    },
];

#[derive(Debug)]
pub enum StorageError {
    Io(std::io::Error),
    Sql(rusqlite::Error),
    Path(String),
    Json(serde_json::Error),
    NotFound(String),
    InvalidExport(String),
    InvalidInput(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "filesystem error: {error}"),
            Self::Sql(error) => write!(formatter, "sqlite error: {error}"),
            Self::Path(error) => write!(formatter, "path error: {error}"),
            Self::Json(error) => write!(formatter, "json error: {error}"),
            Self::NotFound(error) => write!(formatter, "not found: {error}"),
            Self::InvalidExport(error) => write!(formatter, "invalid export: {error}"),
            Self::InvalidInput(error) => write!(formatter, "invalid input: {error}"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sql(error)
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

type StorageResult<T> = Result<T, StorageError>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseHealth {
    pub path: String,
    pub schema_version: i64,
    pub latest_schema_version: i64,
    pub journal_mode: String,
    pub project_count: i64,
    pub season_count: i64,
    pub participant_count: i64,
    pub event_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedSummary {
    pub project_id: String,
    pub season_id: String,
    pub participant_count: i64,
    pub event_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub local_state: String,
    pub sync_mode: String,
    pub updated_at: String,
    pub season_count: i64,
    pub participant_count: i64,
    pub event_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub project_id: String,
    pub project_name: String,
    pub path: String,
    pub bytes: u64,
    pub participant_count: usize,
    pub event_count: usize,
    pub exported_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOfficialDrawAuditSummary {
    pub project_id: String,
    pub snapshot_id: String,
    pub event_id: Option<String>,
    pub path: String,
    pub bytes: u64,
    pub selected_count: usize,
    pub exported_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadOfficialDrawAuditExportSummary {
    pub file_name: String,
    pub path: String,
    pub exported_at: String,
    pub format_version: i64,
    pub project_id: String,
    pub season_id: Option<String>,
    pub snapshot_id: String,
    pub event_id: Option<String>,
    pub created_at: String,
    pub actor_id: String,
    pub installation_id: String,
    pub seed: Option<String>,
    pub selected_count: usize,
    pub selected_participant_ids: Vec<String>,
    pub audit: serde_json::Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalExportSummary {
    pub file_name: String,
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub project_id: String,
    pub project_name: String,
    pub status: String,
    pub participant_count: usize,
    pub event_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParticipantSummary {
    pub id: String,
    pub project_id: String,
    pub display_name: String,
    pub normalized_game_name: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub identity_count: i64,
    /// Sum of `participant_suspensions.penalty_points` ever recorded for
    /// this participant (negative values), regardless of whether the
    /// suspension itself has since been lifted -- a penalty is a
    /// permanent leaderboard deduction, distinct from the temporary
    /// draw-eligibility exclusion a suspension also causes.
    pub penalty_points: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntrySummary {
    pub id: String,
    pub queue_id: String,
    pub project_id: String,
    pub season_id: String,
    pub participant_id: String,
    pub participant_display_name: String,
    pub state: String,
    pub joined_at: String,
    pub left_at: Option<String>,
    pub source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateParticipantSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub event_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateParticipantStatusSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub previous_status: String,
    pub event_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameParticipantSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub previous_display_name: Option<String>,
    pub previous_normalized_game_name: Option<String>,
    pub event_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteParticipantSummary {
    pub status: String,
    pub participant: Option<ParticipantSummary>,
    pub event_id: Option<String>,
    pub related_activity_count: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonSummary {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub status: String,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateSeasonSummary {
    pub status: String,
    pub season_id: String,
    pub season_name: String,
    pub event_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchSummary {
    pub id: String,
    pub project_id: String,
    pub season_id: Option<String>,
    pub participant_a_id: String,
    pub participant_a_display_name: String,
    pub participant_b_id: String,
    pub participant_b_display_name: String,
    pub winner_id: Option<String>,
    pub winner_display_name: Option<String>,
    pub result_type: String,
    pub forfeit_participant_id: Option<String>,
    pub forfeit_participant_display_name: Option<String>,
    pub status: String,
    pub source: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceMatchParticipantSummary {
    pub match_summary: MatchSummary,
    pub absent_participant_id: String,
    pub replacement_participant_id: String,
    pub event_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordMatchResultSummary {
    pub status: String,
    pub match_summary: MatchSummary,
    pub previous_winner_id: Option<String>,
    pub previous_status: String,
    pub previous_result_type: String,
    pub previous_forfeit_participant_id: Option<String>,
    pub undo_of_event_id: Option<String>,
    pub event_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvParticipantPreviewRow {
    pub row_number: usize,
    pub display_name: String,
    pub normalized_game_name: Option<String>,
    pub status: String,
    pub reason: Option<String>,
    pub existing_participant: Option<ParticipantSummary>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvParticipantPreviewSummary {
    pub total_rows: usize,
    pub creatable_count: usize,
    pub duplicate_count: usize,
    pub invalid_count: usize,
    pub rows: Vec<CsvParticipantPreviewRow>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportParticipantCsvSummary {
    pub status: String,
    pub import_batch_id: Option<String>,
    pub created_count: usize,
    pub skipped_count: usize,
    pub event_ids: Vec<String>,
    pub participants: Vec<ParticipantSummary>,
    pub preview: CsvParticipantPreviewSummary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackParticipantCsvImportSummary {
    pub status: String,
    pub import_batch_id: String,
    pub removed_count: usize,
    pub blocked_participants: Vec<ParticipantSummary>,
    pub event_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordOfficialDrawSummary {
    pub status: String,
    pub event_id: String,
    pub snapshot_id: String,
    pub selected_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialDrawAuditSummary {
    pub snapshot_id: String,
    pub event_id: Option<String>,
    pub project_id: String,
    pub season_id: Option<String>,
    pub created_at: String,
    pub actor_id: String,
    pub installation_id: String,
    pub seed: Option<String>,
    pub selected_count: usize,
    pub selected_participant_ids: Vec<String>,
    pub audit: serde_json::Value,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityLinkRequestSummary {
    pub id: String,
    pub project_id: String,
    pub participant_id: String,
    pub participant_display_name: String,
    pub platform: String,
    pub stable_platform_id: String,
    pub display_name: String,
    pub normalized_game_name: String,
    pub status: String,
    pub requested_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestIdentityLinkSummary {
    pub status: String,
    pub participant: Option<ParticipantSummary>,
    pub request: Option<IdentityLinkRequestSummary>,
    pub identity_id: Option<String>,
    pub event_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolveIdentityLinkRequestSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub request: IdentityLinkRequestSummary,
    pub identity_id: Option<String>,
    pub event_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyChatCommandSummary {
    pub status: String,
    pub command_kind: String,
    pub participant: Option<ParticipantSummary>,
    pub queue_entry: Option<QueueEntrySummary>,
    pub request: Option<IdentityLinkRequestSummary>,
    pub event_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameNameNormalizationSettings {
    pub case_sensitive: bool,
    pub trim_whitespace: bool,
    pub unicode: String,
    pub ignored_separators: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizationConflictSummary {
    pub normalized_game_name: String,
    pub participants: Vec<ParticipantSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNormalizationSettingsSummary {
    pub status: String,
    pub settings: GameNameNormalizationSettings,
    pub conflicts: Vec<NormalizationConflictSummary>,
    pub event_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardSettings {
    pub tie_breakers: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateLeaderboardSettingsSummary {
    pub status: String,
    pub settings: LeaderboardSettings,
    pub event_id: Option<String>,
}

/// Which optional draw systems a project has declared intent to use.
/// `weighted`/`weighted_structured` are the only two backed by a real
/// engine (`src/domain/drawEngine.ts`) as of this writing -- the rest
/// exist here purely so the creation wizard can record intent for a
/// system not built yet without silently dropping the requirement or
/// faking a working UI for an engine that doesn't exist. See
/// `docs/ux-corrective-roadmap.md` §2 for the full reasoning.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawFeatures {
    pub weighted: bool,
    pub weighted_structured: bool,
    pub bracket: bool,
    pub swiss: bool,
    pub round_robin: bool,
    pub double_round_robin: bool,
    pub single_elimination: bool,
    pub double_elimination: bool,
    pub pools: bool,
    pub seeding: bool,
    pub teams: bool,
    pub draft: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationFeatures {
    pub manual: bool,
    pub csv: bool,
    pub twitch: bool,
    pub youtube: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalAutomationFeatures {
    pub streamer_bot: bool,
    pub mix_it_up: bool,
}

/// Persisted per-project record of which optional capabilities are
/// enabled -- the single source of truth the frontend uses to decide
/// what to mount (see `docs/ux-corrective-roadmap.md` §3). Disabling a
/// capability here only ever changes what's rendered; it never touches
/// the underlying tables or the data already recorded through it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFeatureManifest {
    pub schema_version: u32,
    /// `None` until the creation wizard (or a one-time migration prompt
    /// for pre-existing projects) has actually run -- distinguishes "the
    /// wizard was never completed" from "everything was deliberately
    /// turned off."
    pub configured_at: Option<String>,
    pub seasons: bool,
    pub public_leaderboard: bool,
    pub registration: RegistrationFeatures,
    pub queue: bool,
    pub draw: DrawFeatures,
    pub allow_draw_system_switch: bool,
    pub secondary_draws: bool,
    pub chained_draws: bool,
    pub dice: bool,
    pub obs: bool,
    pub chat_automation: bool,
    pub external_automation: ExternalAutomationFeatures,
    pub synchronization: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFeatureManifestSummary {
    pub status: String,
    pub manifest: ProjectFeatureManifest,
    pub event_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRuleConfig {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub trigger: String,
    pub actions: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAutomationRulesSummary {
    pub project_id: String,
    pub rule_count: usize,
    pub enabled_count: usize,
    pub updated_at: Option<String>,
    pub rules: Vec<AutomationRuleConfig>,
}

/// Named UI surfaces the opt-in Local Asset Library can fill with a local
/// file. See docs/assets-inventory.md — this list is the initial set and is
/// expected to grow as more feedback/waiting surfaces adopt it.
pub const ASSET_LIBRARY_SLOTS: &[&str] = &[
    "queue.waiting",
    "draw.result",
    "leaderboard.win",
    "leaderboard.loss",
    "chat.join",
    "chat.leave",
    "automation.placeholder",
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetLinkConfig {
    pub slot_id: String,
    pub file_path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetLinkSummary {
    pub slot_id: String,
    pub file_path: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAssetLinksSummary {
    pub project_id: String,
    pub links: Vec<AssetLinkSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAssetLinksSummary {
    pub status: String,
    pub links: Vec<AssetLinkSummary>,
    pub event_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedAssetMatch {
    pub slot_id: String,
    pub file_path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAutomationRulesSummary {
    pub status: String,
    pub rule_count: usize,
    pub enabled_count: usize,
    pub event_id: Option<String>,
    pub rules: Vec<AutomationRuleConfig>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectExport {
    format: String,
    format_version: i64,
    exported_at: String,
    app: String,
    schema_version: i64,
    contains_secrets: bool,
    redactions: Vec<String>,
    project: ProjectRecord,
    seasons: Vec<SeasonRecord>,
    participants: Vec<ParticipantRecord>,
    platform_identities: Vec<PlatformIdentityRecord>,
    #[serde(default)]
    identity_link_requests: Vec<IdentityLinkRequestRecord>,
    participation_queues: Vec<ParticipationQueueRecord>,
    queue_entries: Vec<QueueEntryRecord>,
    #[serde(default)]
    matches: Vec<MatchRecord>,
    #[serde(default)]
    automation_rules: Vec<AutomationRuleRecord>,
    domain_events: Vec<DomainEventRecord>,
    snapshots: Vec<SnapshotRecord>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct OfficialDrawAuditExport {
    format: String,
    format_version: i64,
    exported_at: String,
    app: String,
    schema_version: i64,
    contains_secrets: bool,
    redactions: Vec<String>,
    project_id: String,
    season_id: Option<String>,
    snapshot_id: String,
    event_id: Option<String>,
    created_at: String,
    actor_id: String,
    installation_id: String,
    seed: Option<String>,
    selected_count: usize,
    selected_participant_ids: Vec<String>,
    audit: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectRecord {
    id: String,
    name: String,
    local_state: String,
    sync_mode: String,
    configuration: serde_json::Value,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeasonRecord {
    id: String,
    project_id: String,
    name: String,
    status: String,
    starts_at: Option<String>,
    ends_at: Option<String>,
    configuration: serde_json::Value,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParticipantRecord {
    id: String,
    project_id: String,
    display_name: String,
    normalized_game_name: String,
    status: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlatformIdentityRecord {
    id: String,
    project_id: String,
    participant_id: String,
    platform: String,
    stable_platform_id: String,
    display_name: String,
    linked_at: String,
    revoked_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IdentityLinkRequestRecord {
    id: String,
    project_id: String,
    participant_id: String,
    platform: String,
    stable_platform_id: String,
    display_name: String,
    normalized_game_name: String,
    status: String,
    requested_at: String,
    resolved_at: Option<String>,
    actor_id: String,
    installation_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParticipationQueueRecord {
    id: String,
    project_id: String,
    season_id: String,
    label: String,
    state: String,
    snapshot: Option<serde_json::Value>,
    opened_at: Option<String>,
    closed_at: Option<String>,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QueueEntryRecord {
    id: String,
    queue_id: String,
    participant_id: String,
    state: String,
    joined_at: String,
    left_at: Option<String>,
    source: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MatchRecord {
    id: String,
    project_id: String,
    season_id: Option<String>,
    participant_a_id: String,
    participant_b_id: String,
    winner_id: Option<String>,
    #[serde(default = "default_match_result_type")]
    result_type: String,
    #[serde(default)]
    forfeit_participant_id: Option<String>,
    status: String,
    source: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AutomationRuleRecord {
    id: String,
    project_id: String,
    label: String,
    enabled: bool,
    trigger: String,
    actions: Vec<serde_json::Value>,
    created_at: String,
    updated_at: String,
}

struct NormalizedMatchOutcome {
    result_type: String,
    status: String,
    winner_id: Option<String>,
    forfeit_participant_id: Option<String>,
}

struct MatchResultEventRecord {
    id: String,
    previous_winner_id: Option<String>,
    previous_result_type: String,
    previous_forfeit_participant_id: Option<String>,
}

struct ChatParticipantResolution {
    status: String,
    participant: Option<ParticipantSummary>,
    request: Option<IdentityLinkRequestSummary>,
    event_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainEventRecord {
    pub id: String,
    pub event_type: String,
    pub project_id: String,
    pub season_id: Option<String>,
    pub actor_id: String,
    pub installation_id: String,
    pub occurred_at: String,
    pub payload: serde_json::Value,
    pub sync_state: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotRecord {
    id: String,
    project_id: String,
    season_id: Option<String>,
    reason: String,
    payload: serde_json::Value,
    created_at: String,
    actor_id: String,
    installation_id: String,
}

pub fn app_database_path(app: &AppHandle) -> StorageResult<PathBuf> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| StorageError::Path(error.to_string()))?;

    fs::create_dir_all(&app_data_dir)?;
    Ok(app_data_dir.join(DATABASE_FILE_NAME))
}

pub fn database_health(path: &Path) -> StorageResult<DatabaseHealth> {
    let connection = open_initialized_connection(path)?;
    collect_health(path, &connection)
}

/// Same clock as every other timestamp in this database (SQLite's
/// `strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`), exposed standalone for
/// callers (like the diagnostics bundle) that need "now" but have no
/// other reason to open a transaction.
pub fn current_timestamp_utc(path: &Path) -> StorageResult<String> {
    let connection = open_initialized_connection(path)?;
    current_timestamp(&connection)
}

pub fn list_projects(path: &Path) -> StorageResult<Vec<ProjectSummary>> {
    let connection = open_initialized_connection(path)?;
    let mut statement = connection.prepare(
        "
        SELECT
          p.id,
          p.name,
          p.local_state,
          p.sync_mode,
          p.updated_at,
          (SELECT COUNT(*) FROM seasons s WHERE s.project_id = p.id) AS season_count,
          (SELECT COUNT(*) FROM participants pp WHERE pp.project_id = p.id) AS participant_count,
          (SELECT COUNT(*) FROM domain_events e WHERE e.project_id = p.id) AS event_count
        FROM projects p
        ORDER BY p.updated_at DESC, p.name ASC
        ",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(ProjectSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            local_state: row.get(2)?,
            sync_mode: row.get(3)?,
            updated_at: row.get(4)?,
            season_count: row.get(5)?,
            participant_count: row.get(6)?,
            event_count: row.get(7)?,
        })
    })?;

    let mut projects = Vec::new();
    for row in rows {
        projects.push(row?);
    }

    Ok(projects)
}

const VALID_SYNC_MODES: &[&str] = &["manual", "automatic", "realtime"];

/// `sync_mode` is a per-project column, but its *effect* is purely local:
/// each installation reads its own copy of this value and decides for
/// itself whether to run push/pull on a timer — see
/// `src/App.tsx`'s `SyncPanel`, which is where that timer actually lives
/// (this module only stores the preference). It is deliberately not
/// synced between installations the way `configuration.changed` is: two
/// organizers co-running a project may reasonably want different sync
/// cadences on their own machines, and there is no projector for
/// `sync_mode.changed` in `apply_event_projection` for exactly that
/// reason.
pub fn get_project_sync_mode(path: &Path, project_id: &str) -> StorageResult<String> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    Ok(connection.query_row(
        "SELECT sync_mode FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSyncModeSummary {
    pub status: String,
    pub sync_mode: String,
    pub event_id: Option<String>,
}

/// `"manual"` (the default): sync only happens when the organizer clicks
/// Pousser/Récupérer. `"automatic"`: a periodic background push+pull
/// while the app is open (see `SyncPanel`'s interval, roughly once a
/// minute). `"realtime"`: the same push+pull loop on a much shorter
/// interval (roughly every few seconds) — an honest name for "poll
/// frequently," not a claim of server-pushed notifications; true
/// push-based real-time would need the sync server to support a
/// persistent connection (SSE/WebSocket), which it doesn't yet — see
/// `docs/roadmap.md` Stage C.
pub fn update_project_sync_mode(
    path: &Path,
    project_id: &str,
    sync_mode: &str,
) -> StorageResult<UpdateSyncModeSummary> {
    if !VALID_SYNC_MODES.contains(&sync_mode) {
        return Err(StorageError::InvalidInput(format!(
            "unknown sync mode '{sync_mode}', expected one of {VALID_SYNC_MODES:?}"
        )));
    }

    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let current_mode: String = connection.query_row(
        "SELECT sync_mode FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;

    if current_mode == sync_mode {
        return Ok(UpdateSyncModeSummary {
            status: "unchanged".to_string(),
            sync_mode: current_mode,
            event_id: None,
        });
    }

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;

    transaction.execute(
        "UPDATE projects SET sync_mode = ?1, updated_at = ?2 WHERE id = ?3",
        params![sync_mode, now, project_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'sync_mode.changed', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "previousMode": current_mode,
                "nextMode": sync_mode
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(UpdateSyncModeSummary {
        status: "updated".to_string(),
        sync_mode: sync_mode.to_string(),
        event_id: Some(event_id),
    })
}

pub fn list_project_participants(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<ParticipantSummary>> {
    let connection = open_initialized_connection(path)?;
    query_participant_summaries(&connection, project_id)
}

pub fn list_project_queue_entries(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<QueueEntrySummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    query_queue_entry_summaries(&connection, project_id)
}

pub fn list_project_matches(path: &Path, project_id: &str) -> StorageResult<Vec<MatchSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    query_match_summaries(&connection, project_id)
}

pub fn list_project_seasons(path: &Path, project_id: &str) -> StorageResult<Vec<SeasonSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    Ok(query_seasons(&connection, project_id)?
        .into_iter()
        .map(|season| SeasonSummary {
            id: season.id,
            project_id: season.project_id,
            name: season.name,
            status: season.status,
            starts_at: season.starts_at,
            ends_at: season.ends_at,
            created_at: season.created_at,
            updated_at: season.updated_at,
        })
        .collect())
}

/// The template mechanism Stage D's season duplication is built on: a new
/// season copies only the source season's own reusable configuration
/// (registration rules, chat join/leave commands, ...) — never its
/// matches, queue entries, or draw history, which is exactly what makes a
/// season distinct from the one it's duplicated from. Project-level
/// settings (leaderboard tie-breakers, game-name normalization,
/// automation rules) already live in `projects.configuration_json` and
/// `automation_rules`, shared across every season of a project, so there
/// is nothing season-specific to copy there.
pub fn duplicate_season(
    path: &Path,
    project_id: &str,
    source_season_id: &str,
    new_season_name: &str,
) -> StorageResult<DuplicateSeasonSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let source = query_seasons(&connection, project_id)?
        .into_iter()
        .find(|season| season.id == source_season_id)
        .ok_or_else(|| StorageError::NotFound(format!("season {source_season_id}")))?;

    let trimmed_name = new_season_name.trim();
    if trimmed_name.is_empty() {
        return Err(StorageError::InvalidInput(
            "season name cannot be empty".to_string(),
        ));
    }

    let new_season_id = format!("season_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;

    transaction.execute(
        "INSERT INTO seasons
          (id, project_id, name, status, starts_at, ends_at, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'active', NULL, NULL, ?4, ?5, ?5)",
        params![
            new_season_id,
            project_id,
            trimmed_name,
            json_string(source.configuration)?,
            now
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'season.duplicated', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            project_id,
            new_season_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "sourceSeasonId": source_season_id,
                "sourceSeasonName": source.name,
                "newSeasonId": new_season_id,
                "newSeasonName": trimmed_name
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    Ok(DuplicateSeasonSummary {
        status: "duplicated".to_string(),
        season_id: new_season_id,
        season_name: trimmed_name.to_string(),
        event_id,
    })
}

/// Creates a new `pending` match between two participants. Nothing in
/// this codebase previously turned "these two people were drawn against
/// each other" into a real `matches` row -- `record_official_draw` only
/// records the draw itself as an audit event/snapshot, with no
/// draw-to-match linkage (see docs/ux-corrective-roadmap.md's Control
/// Room state-machine notes). The duel workflow needs a real match row to
/// call the existing `record_match_result`/`undo_match_result`/
/// `replace_match_participant` against, so this is that missing link --
/// deliberately minimal (no draw-audit metadata attached), since nothing
/// today asks for one beyond "two people, pending, right now".
pub fn create_match(
    path: &Path,
    project_id: &str,
    participant_a_id: &str,
    participant_b_id: &str,
) -> StorageResult<MatchSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if participant_a_id == participant_b_id {
        return Err(StorageError::InvalidInput(
            "a match needs two distinct participants".to_string(),
        ));
    }

    let participant_a = find_participant_by_id(&connection, participant_a_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_a_id}")))?;
    let participant_b = find_participant_by_id(&connection, participant_b_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_b_id}")))?;

    if participant_a.project_id != project_id || participant_b.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "both participants must belong to the project".to_string(),
        ));
    }

    let season_id = find_primary_season_id(&connection, project_id)?;
    let match_id = format!("match_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "INSERT INTO matches
          (id, project_id, season_id, participant_a_id, participant_b_id, winner_id, status, result_type, source, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL, 'pending', 'pending', 'duel_workflow', ?6, ?6)",
        params![
            match_id,
            project_id,
            season_id,
            participant_a_id,
            participant_b_id,
            now
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'match.created', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            project_id,
            season_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "matchId": match_id,
                "participantAId": participant_a_id,
                "participantBId": participant_b_id,
                "source": "duel_workflow"
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    find_match_summary_by_id(&connection, &match_id)?
        .ok_or_else(|| StorageError::NotFound(format!("match {match_id} after creation")))
}

pub fn record_match_result(
    path: &Path,
    project_id: &str,
    match_id: &str,
    result_type: Option<String>,
    winner_id: Option<String>,
    forfeit_participant_id: Option<String>,
) -> StorageResult<RecordMatchResultSummary> {
    let mut connection = open_initialized_connection(path)?;
    let match_summary = find_match_summary_by_id(&connection, match_id)?
        .ok_or_else(|| StorageError::NotFound(format!("match {match_id}")))?;

    if match_summary.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "match does not belong to project".to_string(),
        ));
    }

    let next_outcome = normalize_match_outcome(
        &match_summary,
        result_type,
        winner_id,
        forfeit_participant_id,
    )?;

    if match_summary.winner_id == next_outcome.winner_id
        && match_summary.status == next_outcome.status
        && match_summary.result_type == next_outcome.result_type
        && match_summary.forfeit_participant_id == next_outcome.forfeit_participant_id
    {
        return Ok(RecordMatchResultSummary {
            status: "unchanged".to_string(),
            previous_winner_id: match_summary.winner_id.clone(),
            previous_status: match_summary.status.clone(),
            previous_result_type: match_summary.result_type.clone(),
            previous_forfeit_participant_id: match_summary.forfeit_participant_id.clone(),
            undo_of_event_id: None,
            match_summary,
            event_id: None,
        });
    }

    apply_match_result_change(
        &mut connection,
        project_id,
        match_id,
        match_summary,
        next_outcome,
        "recorded",
        None,
    )
}

pub fn undo_match_result(
    path: &Path,
    project_id: &str,
    match_id: &str,
) -> StorageResult<RecordMatchResultSummary> {
    let mut connection = open_initialized_connection(path)?;
    let match_summary = find_match_summary_by_id(&connection, match_id)?
        .ok_or_else(|| StorageError::NotFound(format!("match {match_id}")))?;

    if match_summary.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "match does not belong to project".to_string(),
        ));
    }

    let latest_event = find_latest_match_result_event(&connection, project_id, match_id)?
        .ok_or_else(|| {
            StorageError::NotFound(format!("match result event for match {match_id}"))
        })?;
    let next_outcome = normalize_match_outcome(
        &match_summary,
        Some(latest_event.previous_result_type.clone()),
        latest_event.previous_winner_id.clone(),
        latest_event.previous_forfeit_participant_id.clone(),
    )?;

    apply_match_result_change(
        &mut connection,
        project_id,
        match_id,
        match_summary,
        next_outcome,
        "undone",
        Some(latest_event.id),
    )
}

fn apply_match_result_change(
    connection: &mut Connection,
    project_id: &str,
    match_id: &str,
    match_summary: MatchSummary,
    next_outcome: NormalizedMatchOutcome,
    summary_status: &str,
    undo_of_event_id: Option<String>,
) -> StorageResult<RecordMatchResultSummary> {
    let now = current_timestamp(connection)?;
    let previous_winner_id = match_summary.winner_id.clone();
    let previous_status = match_summary.status.clone();
    let previous_result_type = match_summary.result_type.clone();
    let previous_forfeit_participant_id = match_summary.forfeit_participant_id.clone();
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let undo_of_event_id_for_payload = undo_of_event_id.clone();
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE matches
         SET winner_id = ?1, status = ?2, result_type = ?3, forfeit_participant_id = ?4, updated_at = ?5
         WHERE id = ?6 AND project_id = ?7",
        params![
            next_outcome.winner_id,
            next_outcome.status,
            next_outcome.result_type,
            next_outcome.forfeit_participant_id,
            now,
            match_id,
            project_id
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'match.result.recorded', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            project_id,
            match_summary.season_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "matchId": match_id,
                "participantAId": match_summary.participant_a_id,
                "participantBId": match_summary.participant_b_id,
                "previousWinnerId": previous_winner_id,
                "winnerId": next_outcome.winner_id,
                "previousStatus": previous_status,
                "status": next_outcome.status,
                "previousResultType": previous_result_type,
                "resultType": next_outcome.result_type,
                "previousForfeitParticipantId": previous_forfeit_participant_id,
                "forfeitParticipantId": next_outcome.forfeit_participant_id,
                "undoOfEventId": undo_of_event_id_for_payload
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    let updated = find_match_summary_by_id(connection, match_id)?
        .ok_or_else(|| StorageError::NotFound(format!("match {match_id} after result update")))?;

    Ok(RecordMatchResultSummary {
        status: summary_status.to_string(),
        match_summary: updated,
        previous_winner_id,
        previous_status,
        previous_result_type,
        previous_forfeit_participant_id,
        undo_of_event_id,
        event_id: Some(event_id),
    })
}

/// UX-R13: swaps a no-show out of a still-pending match for a substitute
/// without touching the other participant or re-running the draw that
/// produced this match. Restricted to matches still "pending" -- once a
/// result exists there's a result to correct (record_match_result /
/// undo_match_result), not a participant slot to swap.
pub fn replace_match_participant(
    path: &Path,
    project_id: &str,
    match_id: &str,
    absent_participant_id: &str,
    replacement_participant_id: &str,
) -> StorageResult<ReplaceMatchParticipantSummary> {
    let mut connection = open_initialized_connection(path)?;
    let match_summary = find_match_summary_by_id(&connection, match_id)?
        .ok_or_else(|| StorageError::NotFound(format!("match {match_id}")))?;

    if match_summary.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "match does not belong to project".to_string(),
        ));
    }

    if match_summary.status != "pending" {
        return Err(StorageError::InvalidInput(
            "only a pending match's participant can be replaced".to_string(),
        ));
    }

    let replaces_participant_a = if match_summary.participant_a_id == absent_participant_id {
        true
    } else if match_summary.participant_b_id == absent_participant_id {
        false
    } else {
        return Err(StorageError::InvalidInput(
            "absent participant is not part of this match".to_string(),
        ));
    };
    let remaining_participant_id = if replaces_participant_a {
        match_summary.participant_b_id.clone()
    } else {
        match_summary.participant_a_id.clone()
    };

    if replacement_participant_id == remaining_participant_id {
        return Err(StorageError::InvalidInput(
            "replacement participant is already the other side of this match".to_string(),
        ));
    }

    if replacement_participant_id == absent_participant_id {
        return Err(StorageError::InvalidInput(
            "replacement participant must be different from the absent participant".to_string(),
        ));
    }

    let replacement =
        find_participant_by_id(&connection, replacement_participant_id)?.ok_or_else(|| {
            StorageError::NotFound(format!("participant {replacement_participant_id}"))
        })?;

    if replacement.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "replacement participant does not belong to project".to_string(),
        ));
    }

    if replacement.status != "active" {
        return Err(StorageError::InvalidInput(
            "replacement participant must be active".to_string(),
        ));
    }

    let now = current_timestamp(&connection)?;
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;

    if replaces_participant_a {
        transaction.execute(
            "UPDATE matches SET participant_a_id = ?1, updated_at = ?2 WHERE id = ?3 AND project_id = ?4",
            params![replacement_participant_id, now, match_id, project_id],
        )?;
    } else {
        transaction.execute(
            "UPDATE matches SET participant_b_id = ?1, updated_at = ?2 WHERE id = ?3 AND project_id = ?4",
            params![replacement_participant_id, now, match_id, project_id],
        )?;
    }

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'match.participant_replaced', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            project_id,
            match_summary.season_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "matchId": match_id,
                "absentParticipantId": absent_participant_id,
                "replacementParticipantId": replacement_participant_id,
                "remainingParticipantId": remaining_participant_id
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    let updated = find_match_summary_by_id(&connection, match_id)?.ok_or_else(|| {
        StorageError::NotFound(format!("match {match_id} after participant replacement"))
    })?;

    Ok(ReplaceMatchParticipantSummary {
        match_summary: updated,
        absent_participant_id: absent_participant_id.to_string(),
        replacement_participant_id: replacement_participant_id.to_string(),
        event_id,
    })
}

pub fn record_official_draw(
    path: &Path,
    project_id: &str,
    audit: serde_json::Value,
) -> StorageResult<RecordOfficialDrawSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let selected_participant_ids = audit
        .get("selectedParticipantIds")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            StorageError::InvalidInput("draw audit must include selectedParticipantIds".to_string())
        })?;

    if selected_participant_ids.is_empty() {
        return Err(StorageError::InvalidInput(
            "official draw must select at least one participant".to_string(),
        ));
    }

    if audit
        .get("seed")
        .and_then(serde_json::Value::as_str)
        .is_none()
    {
        return Err(StorageError::InvalidInput(
            "draw audit must include a seed".to_string(),
        ));
    }

    let selected_count = selected_participant_ids.len();
    let season_id = find_primary_season_id(&connection, project_id)?;
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let snapshot_id = format!("snapshot_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'draw.completed', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            project_id,
            season_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "snapshotId": snapshot_id.as_str(),
                "audit": audit.clone()
            }))?
        ],
    )?;

    transaction.execute(
        "INSERT INTO snapshots
          (id, project_id, season_id, reason, payload_json, created_at, actor_id, installation_id)
         VALUES (?1, ?2, ?3, 'draw.official', ?4, ?5, ?6, ?7)",
        params![
            snapshot_id,
            project_id,
            season_id,
            json_string(json!({
                "eventId": event_id.as_str(),
                "audit": audit
            }))?,
            now,
            actor_id,
            installation_id
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    Ok(RecordOfficialDrawSummary {
        status: "recorded".to_string(),
        event_id,
        snapshot_id,
        selected_count,
    })
}

pub fn list_official_draw_audits(
    path: &Path,
    project_id: &str,
    limit: u32,
) -> StorageResult<Vec<OfficialDrawAuditSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let limit = i64::from(limit.clamp(1, 50));
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, season_id, payload_json, created_at, actor_id, installation_id
        FROM snapshots
        WHERE project_id = ?1
          AND reason = 'draw.official'
        ORDER BY created_at DESC, id DESC
        LIMIT ?2
        ",
    )?;
    let rows = statement.query_map(params![project_id, limit], |row| {
        let payload_json: String = row.get(3)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            payload_json,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
        ))
    })?;

    let mut summaries = Vec::new();
    for row in rows {
        let (
            snapshot_id,
            project_id,
            season_id,
            payload_json,
            created_at,
            actor_id,
            installation_id,
        ) = row?;
        summaries.push(official_draw_audit_summary_from_parts(
            snapshot_id,
            project_id,
            season_id,
            payload_json,
            created_at,
            actor_id,
            installation_id,
        )?);
    }

    Ok(summaries)
}

pub fn export_official_draw_audit_to_directory(
    path: &Path,
    export_dir: &Path,
    project_id: &str,
    snapshot_id: &str,
) -> StorageResult<ExportOfficialDrawAuditSummary> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let audit =
        query_official_draw_audit(&connection, project_id, snapshot_id)?.ok_or_else(|| {
            StorageError::NotFound(format!("official draw audit snapshot {snapshot_id}"))
        })?;
    let exported_at = current_timestamp(&connection)?;
    let schema_version = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    let export = OfficialDrawAuditExport {
        format: "poolaupot.official-draw-audit.export".to_string(),
        format_version: 1,
        exported_at,
        app: "PoolAuPot".to_string(),
        schema_version,
        contains_secrets: false,
        redactions: vec![
            "oauth_tokens".to_string(),
            "obs_credentials".to_string(),
            "streamerbot_credentials".to_string(),
            "mixitup_credentials".to_string(),
            "local_logs".to_string(),
        ],
        project_id: audit.project_id,
        season_id: audit.season_id,
        snapshot_id: audit.snapshot_id,
        event_id: audit.event_id,
        created_at: audit.created_at,
        actor_id: audit.actor_id,
        installation_id: audit.installation_id,
        seed: audit.seed,
        selected_count: audit.selected_count,
        selected_participant_ids: audit.selected_participant_ids,
        audit: audit.audit,
    };

    fs::create_dir_all(export_dir)?;
    let file_name = format!(
        "poolaupot-draw-{}-{}-{}.poolaupot.draw-audit.json",
        sanitize_file_name(project_id),
        sanitize_file_name(&export.snapshot_id),
        sanitize_file_name(&export.exported_at)
    );
    let export_path = export_dir.join(file_name);
    let payload = serde_json::to_vec_pretty(&export)?;
    fs::write(&export_path, &payload)?;

    Ok(ExportOfficialDrawAuditSummary {
        project_id: export.project_id,
        snapshot_id: export.snapshot_id,
        event_id: export.event_id,
        path: export_path.display().to_string(),
        bytes: payload.len() as u64,
        selected_count: export.selected_count,
        exported_at: export.exported_at,
    })
}

pub fn list_official_draw_audit_exports(
    export_dir: &Path,
) -> StorageResult<Vec<LocalExportSummary>> {
    list_exports_with_suffix(export_dir, ".poolaupot.draw-audit.json")
}

pub fn read_official_draw_audit_export_from_directory(
    export_dir: &Path,
    file_name: &str,
) -> StorageResult<ReadOfficialDrawAuditExportSummary> {
    let export_path =
        safe_export_path_with_suffix(export_dir, file_name, ".poolaupot.draw-audit.json")?;
    let payload = fs::read_to_string(&export_path)?;
    let export: OfficialDrawAuditExport = serde_json::from_str(&payload)?;
    validate_official_draw_audit_export(&export)?;

    Ok(ReadOfficialDrawAuditExportSummary {
        file_name: file_name.to_string(),
        path: export_path.display().to_string(),
        exported_at: export.exported_at,
        format_version: export.format_version,
        project_id: export.project_id,
        season_id: export.season_id,
        snapshot_id: export.snapshot_id,
        event_id: export.event_id,
        created_at: export.created_at,
        actor_id: export.actor_id,
        installation_id: export.installation_id,
        seed: export.seed,
        selected_count: export.selected_count,
        selected_participant_ids: export.selected_participant_ids,
        audit: export.audit,
    })
}

pub fn get_project_normalization_settings(
    path: &Path,
    project_id: &str,
) -> StorageResult<GameNameNormalizationSettings> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    project_normalization_settings(&connection, project_id)
}

pub fn update_project_normalization_settings(
    path: &Path,
    project_id: &str,
    settings: GameNameNormalizationSettings,
) -> StorageResult<UpdateNormalizationSettingsSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let next_settings = validate_game_name_normalization_settings(settings)?;
    let current_settings = project_normalization_settings(&connection, project_id)?;
    let participants = query_participant_summaries(&connection, project_id)?;
    let normalized_names =
        participant_normalized_names_for_settings(&participants, &next_settings)?;
    let conflicts = normalization_conflicts(&participants, &normalized_names);

    if !conflicts.is_empty() {
        return Ok(UpdateNormalizationSettingsSummary {
            status: "conflict".to_string(),
            settings: next_settings,
            conflicts,
            event_id: None,
        });
    }

    if current_settings == next_settings {
        return Ok(UpdateNormalizationSettingsSummary {
            status: "unchanged".to_string(),
            settings: next_settings,
            conflicts: Vec::new(),
            event_id: None,
        });
    }

    let configuration_json: String = connection.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let mut configuration = json_value(&configuration_json)?;
    if !configuration.is_object() {
        configuration = json!({});
    }
    let configuration_object = configuration.as_object_mut().ok_or_else(|| {
        StorageError::InvalidInput("project configuration must be an object".to_string())
    })?;
    configuration_object.insert(
        "gameNameNormalization".to_string(),
        serde_json::to_value(&next_settings)?,
    );

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    for participant in &participants {
        transaction.execute(
            "UPDATE participants SET normalized_game_name = ?1 WHERE id = ?2 AND project_id = ?3",
            params![
                format!("__poolaupot_reindex_{}", participant.id),
                participant.id,
                project_id
            ],
        )?;
    }

    for participant in &participants {
        let next_normalized_name = normalized_names.get(&participant.id).ok_or_else(|| {
            StorageError::NotFound(format!("normalized name for {}", participant.id))
        })?;
        transaction.execute(
            "UPDATE participants SET normalized_game_name = ?1, updated_at = ?2 WHERE id = ?3 AND project_id = ?4",
            params![next_normalized_name, now, participant.id, project_id],
        )?;
    }

    transaction.execute(
        "UPDATE projects SET configuration_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![json_string(configuration)?, now, project_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'configuration.changed', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "scope": "gameNameNormalization",
                "previous": current_settings,
                "next": next_settings.clone(),
                "renormalizedParticipantCount": participants.len()
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(UpdateNormalizationSettingsSummary {
        status: "updated".to_string(),
        settings: next_settings,
        conflicts: Vec::new(),
        event_id: Some(event_id),
    })
}

pub fn get_project_leaderboard_settings(
    path: &Path,
    project_id: &str,
) -> StorageResult<LeaderboardSettings> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    project_leaderboard_settings(&connection, project_id)
}

pub fn update_project_leaderboard_settings(
    path: &Path,
    project_id: &str,
    settings: LeaderboardSettings,
) -> StorageResult<UpdateLeaderboardSettingsSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let next_settings = validate_leaderboard_settings(settings)?;
    let current_settings = project_leaderboard_settings(&connection, project_id)?;

    if current_settings == next_settings {
        return Ok(UpdateLeaderboardSettingsSummary {
            status: "unchanged".to_string(),
            settings: next_settings,
            event_id: None,
        });
    }

    let configuration_json: String = connection.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let mut configuration = json_value(&configuration_json)?;
    if !configuration.is_object() {
        configuration = json!({});
    }
    let configuration_object = configuration.as_object_mut().ok_or_else(|| {
        StorageError::InvalidInput("project configuration must be an object".to_string())
    })?;
    configuration_object.insert(
        "leaderboard".to_string(),
        serde_json::to_value(&next_settings)?,
    );

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE projects SET configuration_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![json_string(configuration)?, now, project_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'configuration.changed', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "scope": "leaderboard",
                "previous": current_settings,
                "next": next_settings.clone()
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(UpdateLeaderboardSettingsSummary {
        status: "updated".to_string(),
        settings: next_settings,
        event_id: Some(event_id),
    })
}

pub fn get_project_feature_manifest(
    path: &Path,
    project_id: &str,
) -> StorageResult<ProjectFeatureManifest> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    project_feature_manifest(&connection, project_id)
}

/// Sets `configuredAt` to `now` whenever the incoming manifest doesn't
/// already carry one -- the creation wizard (UX-R3) is expected to send
/// its own timestamp, but any other caller (including a manual
/// Administration edit) marks the project as configured simply by
/// successfully writing a manifest.
pub fn update_project_feature_manifest(
    path: &Path,
    project_id: &str,
    manifest: ProjectFeatureManifest,
) -> StorageResult<UpdateFeatureManifestSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let mut next_manifest = validate_feature_manifest(manifest)?;
    if next_manifest.configured_at.is_none() {
        next_manifest.configured_at = Some(now.clone());
    }
    let current_manifest = project_feature_manifest(&connection, project_id)?;

    if current_manifest == next_manifest {
        return Ok(UpdateFeatureManifestSummary {
            status: "unchanged".to_string(),
            manifest: next_manifest,
            event_id: None,
        });
    }

    let configuration_json: String = connection.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let mut configuration = json_value(&configuration_json)?;
    if !configuration.is_object() {
        configuration = json!({});
    }
    let configuration_object = configuration.as_object_mut().ok_or_else(|| {
        StorageError::InvalidInput("project configuration must be an object".to_string())
    })?;
    configuration_object.insert(
        "featureManifest".to_string(),
        serde_json::to_value(&next_manifest)?,
    );

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE projects SET configuration_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![json_string(configuration)?, now, project_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'configuration.changed', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "scope": "featureManifest",
                "previous": current_manifest,
                "next": next_manifest.clone()
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(UpdateFeatureManifestSummary {
        status: "updated".to_string(),
        manifest: next_manifest,
        event_id: Some(event_id),
    })
}

pub fn get_project_automation_rules(
    path: &Path,
    project_id: &str,
) -> StorageResult<ProjectAutomationRulesSummary> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let records = query_automation_rule_records(&connection, project_id)?;
    Ok(project_automation_rules_summary(
        project_id,
        automation_configs_from_records(&records),
        latest_automation_rule_update(&records),
    ))
}

pub fn update_project_automation_rules(
    path: &Path,
    project_id: &str,
    rules: Vec<AutomationRuleConfig>,
) -> StorageResult<UpdateAutomationRulesSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let next_rules = validate_automation_rule_configs(rules)?;
    let current_records = query_automation_rule_records(&connection, project_id)?;
    let current_rules = automation_configs_from_records(&current_records);

    if current_rules == next_rules {
        return Ok(UpdateAutomationRulesSummary {
            status: "unchanged".to_string(),
            rule_count: next_rules.len(),
            enabled_count: automation_enabled_count(&next_rules),
            event_id: None,
            rules: next_rules,
        });
    }

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;

    transaction.execute(
        "DELETE FROM automation_rules WHERE project_id = ?1",
        params![project_id],
    )?;

    for rule in &next_rules {
        transaction.execute(
            "INSERT INTO automation_rules
              (id, project_id, label, enabled, trigger, actions_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                rule.id,
                project_id,
                rule.label,
                if rule.enabled { 1_i64 } else { 0_i64 },
                rule.trigger,
                json_string(serde_json::Value::Array(rule.actions.clone()))?,
                now
            ],
        )?;
    }

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'automation.rules.changed', ?2, 'user_creator', 'install_local', ?3, ?4)",
        params![
            event_id,
            project_id,
            now,
            json_string(json!({
                "previousRuleCount": current_rules.len(),
                "nextRuleCount": next_rules.len(),
                "enabledRuleCount": automation_enabled_count(&next_rules),
                "ruleIds": next_rules
                    .iter()
                    .map(|rule| rule.id.as_str())
                    .collect::<Vec<_>>()
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(UpdateAutomationRulesSummary {
        status: "updated".to_string(),
        rule_count: next_rules.len(),
        enabled_count: automation_enabled_count(&next_rules),
        event_id: Some(event_id),
        rules: next_rules,
    })
}

pub fn get_project_asset_links(
    path: &Path,
    project_id: &str,
) -> StorageResult<ProjectAssetLinksSummary> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    Ok(ProjectAssetLinksSummary {
        project_id: project_id.to_string(),
        links: query_asset_links(&connection, project_id)?,
    })
}

pub fn update_project_asset_links(
    path: &Path,
    project_id: &str,
    links: Vec<AssetLinkConfig>,
) -> StorageResult<UpdateAssetLinksSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let next_links = validate_asset_link_configs(links)?;
    let current_links = query_asset_links(&connection, project_id)?;
    let current_configs: Vec<AssetLinkConfig> = current_links
        .iter()
        .map(|link| AssetLinkConfig {
            slot_id: link.slot_id.clone(),
            file_path: link.file_path.clone(),
        })
        .collect();

    if current_configs == next_links {
        return Ok(UpdateAssetLinksSummary {
            status: "unchanged".to_string(),
            links: current_links,
            event_id: None,
        });
    }

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;

    transaction.execute(
        "DELETE FROM asset_links WHERE project_id = ?1",
        params![project_id],
    )?;

    for link in &next_links {
        transaction.execute(
            "INSERT INTO asset_links (project_id, slot_id, file_path, updated_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![project_id, link.slot_id, link.file_path, now],
        )?;
    }

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'asset_links.changed', ?2, 'user_creator', 'install_local', ?3, ?4)",
        params![
            event_id,
            project_id,
            now,
            json_string(json!({
                "previousCount": current_links.len(),
                "nextCount": next_links.len(),
                "slotIds": next_links
                    .iter()
                    .map(|link| link.slot_id.as_str())
                    .collect::<Vec<_>>()
            }))?
        ],
    )?;

    transaction.commit()?;

    let updated_links = next_links
        .into_iter()
        .map(|link| AssetLinkSummary {
            slot_id: link.slot_id,
            file_path: link.file_path,
            updated_at: now.clone(),
        })
        .collect();

    Ok(UpdateAssetLinksSummary {
        status: "updated".to_string(),
        links: updated_links,
        event_id: Some(event_id),
    })
}

fn query_asset_links(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<AssetLinkSummary>> {
    let mut statement = connection.prepare(
        "SELECT slot_id, file_path, updated_at FROM asset_links
         WHERE project_id = ?1 ORDER BY slot_id",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(AssetLinkSummary {
            slot_id: row.get(0)?,
            file_path: row.get(1)?,
            updated_at: row.get(2)?,
        })
    })?;
    collect_mapped_rows(rows)
}

fn validate_asset_link_configs(links: Vec<AssetLinkConfig>) -> StorageResult<Vec<AssetLinkConfig>> {
    let mut seen_slots = std::collections::BTreeSet::new();

    for link in &links {
        if !ASSET_LIBRARY_SLOTS.contains(&link.slot_id.as_str()) {
            return Err(StorageError::InvalidInput(format!(
                "unknown asset slot '{}', expected one of {ASSET_LIBRARY_SLOTS:?}",
                link.slot_id
            )));
        }

        if link.file_path.trim().is_empty() {
            return Err(StorageError::InvalidInput(format!(
                "asset link for slot '{}' cannot have an empty file path",
                link.slot_id
            )));
        }

        if !seen_slots.insert(link.slot_id.as_str()) {
            return Err(StorageError::InvalidInput(format!(
                "duplicate asset slot '{}' in update",
                link.slot_id
            )));
        }
    }

    Ok(links)
}

/// Scans a local folder (non-recursive) for image files whose name matches a
/// known asset slot (`<slot-id>.png|gif|webp`). Never copies or reads file
/// contents — this only proposes path matches for the caller to persist via
/// [update_project_asset_links].
pub fn scan_local_asset_folder(root: &Path) -> StorageResult<Vec<ScannedAssetMatch>> {
    let mut matches = Vec::new();

    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let entry_path = entry.path();

        if !entry_path.is_file() {
            continue;
        }

        let Some(stem) = entry_path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        let Some(extension) = entry_path.extension().and_then(|value| value.to_str()) else {
            continue;
        };

        if !matches!(
            extension.to_ascii_lowercase().as_str(),
            "png" | "gif" | "webp"
        ) {
            continue;
        }

        if ASSET_LIBRARY_SLOTS.contains(&stem) {
            matches.push(ScannedAssetMatch {
                slot_id: stem.to_string(),
                file_path: entry_path.display().to_string(),
            });
        }
    }

    matches.sort_by(|a, b| a.slot_id.cmp(&b.slot_id));
    Ok(matches)
}

pub fn create_manual_participant(
    path: &Path,
    project_id: &str,
    display_name: &str,
) -> StorageResult<CreateParticipantSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let display_name = display_name.trim();

    if display_name.is_empty() {
        return Err(StorageError::InvalidInput(
            "display name cannot be empty".to_string(),
        ));
    }

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let normalization_settings = project_normalization_settings(&connection, project_id)?;
    let normalized_game_name = normalize_game_name(display_name, &normalization_settings)?;

    if let Some(participant) =
        find_participant_by_normalized_name(&connection, project_id, &normalized_game_name)?
    {
        return Ok(CreateParticipantSummary {
            status: "duplicate".to_string(),
            participant,
            event_id: None,
        });
    }

    let participant_id = format!("participant_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "INSERT INTO participants
          (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
        params![
            participant_id,
            project_id,
            display_name,
            normalized_game_name,
            now
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.registered', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "displayName": display_name,
                "normalizedGameName": normalized_game_name,
                "source": "manual"
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    let participant = find_participant_by_id(&connection, &participant_id)?.ok_or_else(|| {
        StorageError::NotFound(format!("participant {participant_id} after insert"))
    })?;

    Ok(CreateParticipantSummary {
        status: "created".to_string(),
        participant,
        event_id: Some(event_id),
    })
}

pub fn preview_participant_csv(
    path: &Path,
    project_id: &str,
    csv_text: &str,
) -> StorageResult<CsvParticipantPreviewSummary> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    build_participant_csv_preview(&connection, project_id, csv_text)
}

pub fn import_participant_csv(
    path: &Path,
    project_id: &str,
    csv_text: &str,
) -> StorageResult<ImportParticipantCsvSummary> {
    let mut connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let preview = build_participant_csv_preview(&connection, project_id, csv_text)?;
    let now = current_timestamp(&connection)?;
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let import_batch_id = format!("csv_import_{}", uuid::Uuid::new_v4());
    let mut created_ids = Vec::new();
    let mut event_ids = Vec::new();

    if preview.creatable_count > 0 {
        let transaction = connection.transaction()?;

        transaction.execute(
            "INSERT INTO installations (id, label, created_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
            params![installation_id, "Installation locale", now],
        )?;

        for row in preview.rows.iter().filter(|row| row.status == "create") {
            let participant_id = format!("participant_{}", uuid::Uuid::new_v4());
            let event_id = format!("event_{}", uuid::Uuid::new_v4());
            let normalized_game_name = row.normalized_game_name.as_ref().ok_or_else(|| {
                StorageError::InvalidInput("missing normalized CSV name".to_string())
            })?;

            transaction.execute(
                "INSERT INTO participants
                  (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
                params![
                    participant_id,
                    project_id,
                    row.display_name.as_str(),
                    normalized_game_name.as_str(),
                    now
                ],
            )?;

            transaction.execute(
                "INSERT INTO domain_events
                  (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
                 VALUES (?1, 'participant.registered', ?2, ?3, ?4, ?5, ?6)",
                params![
                    event_id,
                    project_id,
                    actor_id,
                    installation_id,
                    now,
                    json_string(json!({
                        "participantId": participant_id,
                        "displayName": row.display_name.as_str(),
                        "normalizedGameName": normalized_game_name.as_str(),
                        "source": "csv",
                        "importBatchId": import_batch_id.as_str(),
                        "csvRowNumber": row.row_number
                    }))?
                ],
            )?;

            created_ids.push(participant_id);
            event_ids.push(event_id);
        }

        transaction.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![now, project_id],
        )?;
        transaction.commit()?;
    }

    let mut participants = Vec::new();
    for participant_id in &created_ids {
        let participant =
            find_participant_by_id(&connection, participant_id)?.ok_or_else(|| {
                StorageError::NotFound(format!("participant {participant_id} after CSV import"))
            })?;
        participants.push(participant);
    }

    Ok(ImportParticipantCsvSummary {
        status: if participants.is_empty() {
            "noChanges".to_string()
        } else {
            "imported".to_string()
        },
        import_batch_id: if participants.is_empty() {
            None
        } else {
            Some(import_batch_id)
        },
        created_count: participants.len(),
        skipped_count: preview.total_rows.saturating_sub(participants.len()),
        event_ids,
        participants,
        preview,
    })
}

pub fn rollback_participant_csv_import(
    path: &Path,
    project_id: &str,
    import_batch_id: &str,
) -> StorageResult<RollbackParticipantCsvImportSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let import_batch_id = import_batch_id.trim();

    if import_batch_id.is_empty() {
        return Err(StorageError::InvalidInput(
            "CSV import batch id cannot be empty".to_string(),
        ));
    }

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let participants =
        query_csv_import_batch_participants(&connection, project_id, import_batch_id)?;

    if participants.is_empty() {
        return Ok(RollbackParticipantCsvImportSummary {
            status: "alreadyRolledBack".to_string(),
            import_batch_id: import_batch_id.to_string(),
            removed_count: 0,
            blocked_participants: Vec::new(),
            event_id: None,
        });
    }

    let mut blocked_participants = Vec::new();
    for participant in &participants {
        if participant_has_csv_rollback_blockers(&connection, &participant.id, import_batch_id)? {
            blocked_participants.push(participant.clone());
        }
    }

    if !blocked_participants.is_empty() {
        return Ok(RollbackParticipantCsvImportSummary {
            status: "blocked".to_string(),
            import_batch_id: import_batch_id.to_string(),
            removed_count: 0,
            blocked_participants,
            event_id: None,
        });
    }

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let participant_ids: Vec<String> = participants
        .iter()
        .map(|participant| participant.id.clone())
        .collect();
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    for participant_id in &participant_ids {
        transaction.execute(
            "DELETE FROM participants WHERE id = ?1 AND project_id = ?2",
            params![participant_id, project_id],
        )?;
    }

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.csv_import.rolled_back', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "importBatchId": import_batch_id,
                "participantIds": participant_ids,
                "removedCount": participants.len()
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    Ok(RollbackParticipantCsvImportSummary {
        status: "rolledBack".to_string(),
        import_batch_id: import_batch_id.to_string(),
        removed_count: participants.len(),
        blocked_participants: Vec::new(),
        event_id: Some(event_id),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn apply_chat_command(
    path: &Path,
    project_id: &str,
    platform: &str,
    stable_platform_id: &str,
    display_name: &str,
    command_kind: &str,
    game_name: Option<String>,
    raw_text: &str,
    message_id: &str,
    received_at: &str,
) -> StorageResult<ApplyChatCommandSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let occurred_at = if received_at.trim().is_empty() {
        now.clone()
    } else {
        received_at.trim().to_string()
    };
    let platform = validate_chat_platform(platform)?;
    let command_kind = validate_chat_command_kind(command_kind)?;
    let stable_platform_id = stable_platform_id.trim();
    let display_name = display_name.trim();
    let game_name = game_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(display_name);

    if stable_platform_id.is_empty() {
        return Err(StorageError::InvalidInput(
            "stable platform id cannot be empty".to_string(),
        ));
    }

    if display_name.is_empty() {
        return Err(StorageError::InvalidInput(
            "display name cannot be empty".to_string(),
        ));
    }

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    if command_kind == "leave" {
        let Some(participant) =
            find_participant_by_identity(&connection, project_id, &platform, stable_platform_id)?
        else {
            return Ok(ApplyChatCommandSummary {
                status: "notRegistered".to_string(),
                command_kind,
                participant: None,
                queue_entry: None,
                request: None,
                event_ids: Vec::new(),
            });
        };
        let Some((queue_id, season_id)) = find_open_participation_queue(&connection, project_id)?
        else {
            return Ok(ApplyChatCommandSummary {
                status: "notQueued".to_string(),
                command_kind,
                participant: Some(participant),
                queue_entry: None,
                request: None,
                event_ids: Vec::new(),
            });
        };
        let Some(active_entry) =
            find_active_queue_entry_summary(&connection, &queue_id, &participant.id)?
        else {
            return Ok(ApplyChatCommandSummary {
                status: "notQueued".to_string(),
                command_kind,
                participant: Some(participant),
                queue_entry: None,
                request: None,
                event_ids: Vec::new(),
            });
        };

        let event_id = format!("event_{}", uuid::Uuid::new_v4());
        let transaction = connection.transaction()?;

        upsert_local_installation(&transaction, &now)?;
        transaction.execute(
            "UPDATE queue_entries
             SET state = 'left', left_at = ?1
             WHERE id = ?2",
            params![occurred_at, active_entry.id],
        )?;
        transaction.execute(
            "INSERT INTO domain_events
              (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
             VALUES (?1, 'participation.left', ?2, ?3, 'chat_mock', 'install_local', ?4, ?5)",
            params![
                event_id,
                project_id,
                season_id,
                occurred_at,
                json_string(json!({
                    "participantId": participant.id,
                    "queueId": queue_id,
                    "platform": platform,
                    "stablePlatformId": stable_platform_id,
                    "displayName": display_name,
                    "messageId": message_id,
                    "rawText": raw_text,
                    "source": "chat.mock"
                }))?
            ],
        )?;
        transaction.execute(
            "UPDATE participation_queues SET updated_at = ?1 WHERE id = ?2",
            params![occurred_at, queue_id],
        )?;
        transaction.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![occurred_at, project_id],
        )?;
        transaction.commit()?;

        let queue_entry = find_queue_entry_summary_by_id(&connection, &active_entry.id)?;

        return Ok(ApplyChatCommandSummary {
            status: "left".to_string(),
            command_kind,
            participant: Some(participant),
            queue_entry,
            request: None,
            event_ids: vec![event_id],
        });
    }

    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;
    let mut resolution = resolve_chat_participant_for_command(
        &transaction,
        project_id,
        &platform,
        stable_platform_id,
        display_name,
        game_name,
        &occurred_at,
        raw_text,
        message_id,
    )?;

    if command_kind == "register" {
        transaction.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![occurred_at, project_id],
        )?;
        transaction.commit()?;

        let status = if resolution.status == "createdAndLinked" {
            "registered".to_string()
        } else {
            resolution.status
        };

        return Ok(ApplyChatCommandSummary {
            status,
            command_kind,
            participant: resolution.participant,
            queue_entry: None,
            request: resolution.request,
            event_ids: resolution.event_ids,
        });
    }

    if resolution.status == "pendingReview" || resolution.status == "pendingExisting" {
        transaction.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![occurred_at, project_id],
        )?;
        transaction.commit()?;

        return Ok(ApplyChatCommandSummary {
            status: "pendingReview".to_string(),
            command_kind,
            participant: resolution.participant,
            queue_entry: None,
            request: resolution.request,
            event_ids: resolution.event_ids,
        });
    }

    let participant = resolution
        .participant
        .clone()
        .ok_or_else(|| StorageError::NotFound("chat participant".to_string()))?;

    if participant.status != "active" {
        return Ok(ApplyChatCommandSummary {
            status: "participantBlocked".to_string(),
            command_kind,
            participant: Some(participant),
            queue_entry: None,
            request: None,
            event_ids: resolution.event_ids,
        });
    }

    let (queue_id, season_id) =
        find_or_create_open_participation_queue(&transaction, project_id, &occurred_at)?;

    if let Some(queue_entry) =
        find_active_queue_entry_summary(&transaction, &queue_id, &participant.id)?
    {
        transaction.commit()?;

        return Ok(ApplyChatCommandSummary {
            status: "alreadyQueued".to_string(),
            command_kind,
            participant: Some(participant),
            queue_entry: Some(queue_entry),
            request: None,
            event_ids: resolution.event_ids,
        });
    }

    let queue_entry_id = format!("queue_entry_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());

    transaction.execute(
        "INSERT INTO queue_entries
          (id, queue_id, participant_id, state, joined_at, source)
         VALUES (?1, ?2, ?3, 'active', ?4, ?5)",
        params![
            queue_entry_id,
            queue_id,
            participant.id,
            occurred_at,
            format!("chat.{platform}")
        ],
    )?;
    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participation.joined', ?2, ?3, 'chat_mock', 'install_local', ?4, ?5)",
        params![
            event_id,
            project_id,
            season_id,
            occurred_at,
            json_string(json!({
                "participantId": participant.id,
                "queueId": queue_id,
                "platform": platform,
                "stablePlatformId": stable_platform_id,
                "displayName": display_name,
                "messageId": message_id,
                "rawText": raw_text,
                "source": "chat.mock"
            }))?
        ],
    )?;
    transaction.execute(
        "UPDATE participation_queues SET updated_at = ?1 WHERE id = ?2",
        params![occurred_at, queue_id],
    )?;
    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![occurred_at, project_id],
    )?;
    resolution.event_ids.push(event_id);
    transaction.commit()?;

    Ok(ApplyChatCommandSummary {
        status: "joined".to_string(),
        command_kind,
        participant: Some(participant),
        queue_entry: find_queue_entry_summary_by_id(&connection, &queue_entry_id)?,
        request: None,
        event_ids: resolution.event_ids,
    })
}

pub fn request_identity_link(
    path: &Path,
    project_id: &str,
    platform: &str,
    stable_platform_id: &str,
    display_name: &str,
) -> StorageResult<RequestIdentityLinkSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let platform = validate_identity_platform(platform)?;
    let stable_platform_id = stable_platform_id.trim();
    let display_name = display_name.trim();
    let installation_id = "install_local";
    let actor_id = "user_creator";

    if stable_platform_id.is_empty() {
        return Err(StorageError::InvalidInput(
            "stable platform id cannot be empty".to_string(),
        ));
    }

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let normalization_settings = project_normalization_settings(&connection, project_id)?;
    let normalized_game_name = normalize_game_name(display_name, &normalization_settings)?;

    if let Some(participant) =
        find_participant_by_identity(&connection, project_id, &platform, stable_platform_id)?
    {
        return Ok(RequestIdentityLinkSummary {
            status: "alreadyLinked".to_string(),
            participant: Some(participant),
            request: None,
            identity_id: None,
            event_ids: Vec::new(),
        });
    }

    if let Some(request) =
        find_pending_identity_link_request(&connection, project_id, &platform, stable_platform_id)?
    {
        let participant = find_participant_by_id(&connection, &request.participant_id)?
            .ok_or_else(|| {
                StorageError::NotFound(format!("participant {}", request.participant_id))
            })?;

        return Ok(RequestIdentityLinkSummary {
            status: "pendingExisting".to_string(),
            participant: Some(participant),
            request: Some(request),
            identity_id: None,
            event_ids: Vec::new(),
        });
    }

    if let Some(participant) =
        find_participant_by_normalized_name(&connection, project_id, &normalized_game_name)?
    {
        let request_id = format!("identity_request_{}", uuid::Uuid::new_v4());
        let event_id = format!("event_{}", uuid::Uuid::new_v4());
        let transaction = connection.transaction()?;

        transaction.execute(
            "INSERT INTO installations (id, label, created_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
            params![installation_id, "Installation locale", now],
        )?;

        transaction.execute(
            "INSERT INTO identity_link_requests
              (id, project_id, participant_id, platform, stable_platform_id, display_name, normalized_game_name, status, requested_at, actor_id, installation_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', ?8, ?9, ?10)",
            params![
                request_id,
                project_id,
                participant.id,
                platform,
                stable_platform_id,
                display_name,
                normalized_game_name,
                now,
                actor_id,
                installation_id
            ],
        )?;

        transaction.execute(
            "INSERT INTO domain_events
              (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
             VALUES (?1, 'identity.link.requested', ?2, ?3, ?4, ?5, ?6)",
            params![
                event_id,
                project_id,
                actor_id,
                installation_id,
                now,
                json_string(json!({
                    "requestId": request_id,
                    "participantId": participant.id,
                    "platform": platform,
                    "stablePlatformId": stable_platform_id,
                    "displayName": display_name,
                    "normalizedGameName": normalized_game_name
                }))?
            ],
        )?;

        transaction.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![now, project_id],
        )?;
        transaction.commit()?;

        let request =
            find_identity_link_request_by_id(&connection, &request_id)?.ok_or_else(|| {
                StorageError::NotFound(format!("identity link request {request_id} after insert"))
            })?;

        return Ok(RequestIdentityLinkSummary {
            status: "pendingReview".to_string(),
            participant: Some(participant),
            request: Some(request),
            identity_id: None,
            event_ids: vec![event_id],
        });
    }

    let participant_id = format!("participant_{}", uuid::Uuid::new_v4());
    let identity_id = format!("identity_{}", uuid::Uuid::new_v4());
    let participant_event_id = format!("event_{}", uuid::Uuid::new_v4());
    let identity_event_id = format!("event_{}", uuid::Uuid::new_v4());
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "INSERT INTO participants
          (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
        params![
            participant_id,
            project_id,
            display_name,
            normalized_game_name,
            now
        ],
    )?;

    transaction.execute(
        "INSERT INTO platform_identities
          (id, project_id, participant_id, platform, stable_platform_id, display_name, linked_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            identity_id,
            project_id,
            participant_id,
            platform,
            stable_platform_id,
            display_name,
            now
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.registered', ?2, ?3, ?4, ?5, ?6)",
        params![
            participant_event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "displayName": display_name,
                "normalizedGameName": normalized_game_name,
                "source": platform
            }))?
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'identity.linked', ?2, ?3, ?4, ?5, ?6)",
        params![
            identity_event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "identityId": identity_id,
                "platform": platform,
                "stablePlatformId": stable_platform_id,
                "displayName": display_name
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    let participant = find_participant_by_id(&connection, &participant_id)?.ok_or_else(|| {
        StorageError::NotFound(format!(
            "participant {participant_id} after identity insert"
        ))
    })?;

    Ok(RequestIdentityLinkSummary {
        status: "createdAndLinked".to_string(),
        participant: Some(participant),
        request: None,
        identity_id: Some(identity_id),
        event_ids: vec![participant_event_id, identity_event_id],
    })
}

pub fn list_identity_link_requests(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<IdentityLinkRequestSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    query_pending_identity_link_request_summaries(&connection, project_id)
}

pub fn resolve_identity_link_request(
    path: &Path,
    project_id: &str,
    request_id: &str,
    decision: &str,
) -> StorageResult<ResolveIdentityLinkRequestSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let decision = validate_identity_link_decision(decision)?;
    let request = find_identity_link_request_by_id(&connection, request_id)?
        .ok_or_else(|| StorageError::NotFound(format!("identity link request {request_id}")))?;
    let installation_id = "install_local";
    let actor_id = "user_creator";

    if request.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "identity link request does not belong to project".to_string(),
        ));
    }

    let participant = find_participant_by_id(&connection, &request.participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {}", request.participant_id)))?;

    if request.status != "pending" {
        return Ok(ResolveIdentityLinkRequestSummary {
            status: "alreadyResolved".to_string(),
            participant,
            request,
            identity_id: None,
            event_id: None,
        });
    }

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let identity_id = if decision == "approve" {
        Some(format!("identity_{}", uuid::Uuid::new_v4()))
    } else {
        None
    };
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    if let Some(identity_id) = &identity_id {
        transaction.execute(
            "INSERT INTO platform_identities
              (id, project_id, participant_id, platform, stable_platform_id, display_name, linked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                identity_id,
                project_id,
                request.participant_id,
                request.platform,
                request.stable_platform_id,
                request.display_name,
                now
            ],
        )?;
    }

    let next_status = if decision == "approve" {
        "approved"
    } else {
        "rejected"
    };
    transaction.execute(
        "UPDATE identity_link_requests
         SET status = ?1, resolved_at = ?2
         WHERE id = ?3 AND project_id = ?4",
        params![next_status, now, request_id, project_id],
    )?;

    let event_type = if decision == "approve" {
        "identity.link.approved"
    } else {
        "identity.link.rejected"
    };
    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            event_type,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "requestId": request.id,
                "participantId": request.participant_id,
                "identityId": identity_id,
                "platform": request.platform,
                "stablePlatformId": request.stable_platform_id,
                "displayName": request.display_name,
                "decision": decision
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    let resolved_request =
        find_identity_link_request_by_id(&connection, request_id)?.ok_or_else(|| {
            StorageError::NotFound(format!("identity link request {request_id} after resolve"))
        })?;
    let participant =
        find_participant_by_id(&connection, &request.participant_id)?.ok_or_else(|| {
            StorageError::NotFound(format!(
                "participant {} after resolve",
                request.participant_id
            ))
        })?;

    Ok(ResolveIdentityLinkRequestSummary {
        status: next_status.to_string(),
        participant,
        request: resolved_request,
        identity_id,
        event_id: Some(event_id),
    })
}

pub fn update_participant_status(
    path: &Path,
    project_id: &str,
    participant_id: &str,
    next_status: &str,
) -> StorageResult<UpdateParticipantStatusSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let next_status = validate_participant_status(next_status)?;
    let participant = find_participant_by_id(&connection, participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_id}")))?;

    if participant.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "participant does not belong to project".to_string(),
        ));
    }

    if participant.status == next_status {
        return Ok(UpdateParticipantStatusSummary {
            status: "unchanged".to_string(),
            previous_status: participant.status.clone(),
            participant,
            event_id: None,
        });
    }

    let previous_status = participant.status;
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE participants SET status = ?1, updated_at = ?2 WHERE id = ?3 AND project_id = ?4",
        params![next_status, now, participant_id, project_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.status.changed', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "displayName": participant.display_name,
                "previousStatus": previous_status,
                "nextStatus": next_status
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    let updated = find_participant_by_id(&connection, participant_id)?.ok_or_else(|| {
        StorageError::NotFound(format!("participant {participant_id} after status update"))
    })?;

    Ok(UpdateParticipantStatusSummary {
        status: "updated".to_string(),
        participant: updated,
        previous_status,
        event_id: Some(event_id),
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanEventSummary {
    pub id: String,
    pub project_id: String,
    pub participant_id: String,
    pub season_id: Option<String>,
    pub scope: String,
    pub reason: Option<String>,
    pub created_at: String,
    pub actor_id: String,
    pub installation_id: String,
    pub lifted_at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanParticipantSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub ban_event: BanEventSummary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiftParticipantBanSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub ban_event: BanEventSummary,
}

fn validate_ban_scope(scope: &str) -> StorageResult<String> {
    match scope {
        "project" | "season" => Ok(scope.to_string()),
        _ => Err(StorageError::InvalidInput(format!(
            "unknown ban scope {scope}"
        ))),
    }
}

fn ban_event_summary_from_row(row: &rusqlite::Row) -> rusqlite::Result<BanEventSummary> {
    Ok(BanEventSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        participant_id: row.get(2)?,
        season_id: row.get(3)?,
        scope: row.get(4)?,
        reason: row.get(5)?,
        created_at: row.get(6)?,
        actor_id: row.get(7)?,
        installation_id: row.get(8)?,
        lifted_at: row.get(9)?,
    })
}

const BAN_EVENT_COLUMNS: &str = "id, project_id, participant_id, season_id, scope, reason, created_at, actor_id, installation_id, lifted_at";

fn find_ban_event_by_id(
    connection: &Connection,
    ban_event_id: &str,
) -> StorageResult<Option<BanEventSummary>> {
    connection
        .query_row(
            &format!("SELECT {BAN_EVENT_COLUMNS} FROM participant_ban_events WHERE id = ?1"),
            params![ban_event_id],
            ban_event_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

/// Bans a participant at either "project" scope (mirrors the existing
/// global `participants.status = 'banned'`, reusing that same column so
/// every other query that already filters on status keeps working) or
/// "season" scope (records the ban as an event only -- the global
/// status is left untouched). See docs/ux-corrective-roadmap.md UX-R10
/// for why season-scope bans don't yet feed back into draw eligibility:
/// the draw engine has no "current season" concept to check against.
pub fn ban_participant(
    path: &Path,
    project_id: &str,
    participant_id: &str,
    scope: &str,
    season_id: Option<&str>,
    reason: Option<&str>,
) -> StorageResult<BanParticipantSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let scope = validate_ban_scope(scope)?;

    let participant = find_participant_by_id(&connection, participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_id}")))?;

    if participant.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "participant does not belong to project".to_string(),
        ));
    }

    let season_id = match (scope.as_str(), season_id) {
        ("season", Some(season_id)) => {
            let belongs: bool = connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM seasons WHERE id = ?1 AND project_id = ?2)",
                params![season_id, project_id],
                |row| row.get(0),
            )?;
            if !belongs {
                return Err(StorageError::InvalidInput(
                    "season does not belong to project".to_string(),
                ));
            }
            Some(season_id.to_string())
        }
        ("season", None) => {
            return Err(StorageError::InvalidInput(
                "season scope requires a season id".to_string(),
            ));
        }
        ("project", None) => None,
        ("project", Some(_)) => {
            return Err(StorageError::InvalidInput(
                "project scope does not take a season id".to_string(),
            ));
        }
        _ => unreachable!("validate_ban_scope already rejected any other scope"),
    };

    let ban_event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    if scope == "project" && participant.status != "banned" {
        transaction.execute(
            "UPDATE participants SET status = 'banned', updated_at = ?1 WHERE id = ?2 AND project_id = ?3",
            params![now, participant_id, project_id],
        )?;
    }

    transaction.execute(
        "INSERT INTO participant_ban_events
          (id, project_id, participant_id, season_id, scope, reason, created_at, actor_id, installation_id, lifted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL)",
        params![
            ban_event_id,
            project_id,
            participant_id,
            season_id,
            scope,
            reason,
            now,
            actor_id,
            installation_id
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.banned', ?2, ?3, ?4, ?5, ?6)",
        params![
            format!("event_{}", uuid::Uuid::new_v4()),
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "displayName": participant.display_name,
                "scope": scope,
                "seasonId": season_id,
                "reason": reason,
                "banEventId": ban_event_id
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    let updated_participant = find_participant_by_id(&connection, participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_id} after ban")))?;
    let ban_event = find_ban_event_by_id(&connection, &ban_event_id)?.ok_or_else(|| {
        StorageError::NotFound(format!("ban event {ban_event_id} after creation"))
    })?;

    Ok(BanParticipantSummary {
        status: "banned".to_string(),
        participant: updated_participant,
        ban_event,
    })
}

/// Lifts a previously recorded ban event. For a "project" scope event
/// this also restores the participant's global status to "active" --
/// unless another, still-active project-scope ban event exists for the
/// same participant (defensive; the UI never creates more than one).
pub fn lift_participant_ban(
    path: &Path,
    project_id: &str,
    ban_event_id: &str,
) -> StorageResult<LiftParticipantBanSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    let ban_event = find_ban_event_by_id(&connection, ban_event_id)?
        .ok_or_else(|| StorageError::NotFound(format!("ban event {ban_event_id}")))?;

    if ban_event.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "ban event does not belong to project".to_string(),
        ));
    }

    if ban_event.lifted_at.is_some() {
        return Err(StorageError::InvalidInput(
            "ban event already lifted".to_string(),
        ));
    }

    let participant =
        find_participant_by_id(&connection, &ban_event.participant_id)?.ok_or_else(|| {
            StorageError::NotFound(format!("participant {}", ban_event.participant_id))
        })?;

    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE participant_ban_events SET lifted_at = ?1 WHERE id = ?2",
        params![now, ban_event_id],
    )?;

    if ban_event.scope == "project" && participant.status == "banned" {
        let other_active_project_ban: bool = transaction.query_row(
            "SELECT EXISTS(
               SELECT 1 FROM participant_ban_events
               WHERE participant_id = ?1 AND scope = 'project' AND lifted_at IS NULL AND id != ?2
             )",
            params![ban_event.participant_id, ban_event_id],
            |row| row.get(0),
        )?;

        if !other_active_project_ban {
            transaction.execute(
                "UPDATE participants SET status = 'active', updated_at = ?1 WHERE id = ?2 AND project_id = ?3",
                params![now, ban_event.participant_id, project_id],
            )?;
        }
    }

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.ban_lifted', ?2, ?3, ?4, ?5, ?6)",
        params![
            format!("event_{}", uuid::Uuid::new_v4()),
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": ban_event.participant_id,
                "banEventId": ban_event_id,
                "scope": ban_event.scope
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    let updated_participant = find_participant_by_id(&connection, &ban_event.participant_id)?
        .ok_or_else(|| {
            StorageError::NotFound(format!(
                "participant {} after lifting ban",
                ban_event.participant_id
            ))
        })?;
    let updated_ban_event = find_ban_event_by_id(&connection, ban_event_id)?
        .ok_or_else(|| StorageError::NotFound(format!("ban event {ban_event_id} after lifting")))?;

    Ok(LiftParticipantBanSummary {
        status: "lifted".to_string(),
        participant: updated_participant,
        ban_event: updated_ban_event,
    })
}

pub fn list_participant_bans(
    path: &Path,
    project_id: &str,
    participant_id: &str,
) -> StorageResult<Vec<BanEventSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let mut statement = connection.prepare(&format!(
        "SELECT {BAN_EVENT_COLUMNS} FROM participant_ban_events
         WHERE project_id = ?1 AND participant_id = ?2
         ORDER BY created_at DESC"
    ))?;
    let rows = statement.query_map(
        params![project_id, participant_id],
        ban_event_summary_from_row,
    )?;
    collect_mapped_rows(rows)
}

/// All currently-active (not lifted) ban events for the whole project, in
/// one query -- lets the frontend show ban badges across the participant
/// list without an N+1 fetch per participant.
pub fn list_active_project_ban_events(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<BanEventSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let mut statement = connection.prepare(&format!(
        "SELECT {BAN_EVENT_COLUMNS} FROM participant_ban_events
         WHERE project_id = ?1 AND lifted_at IS NULL
         ORDER BY created_at DESC"
    ))?;
    let rows = statement.query_map(params![project_id], ban_event_summary_from_row)?;
    collect_mapped_rows(rows)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinParticipantQueueSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub queue_entry: Option<QueueEntrySummary>,
}

/// One-click "Join" action in the Participants table -- the organizer's
/// manual equivalent of the participant typing `!join` in chat, for
/// participants with no linked chat identity (manual/CSV entries) or
/// when the organizer wants to add someone on their behalf. Reuses the
/// exact same queue/event mechanics as `apply_chat_command`'s join
/// branch, just keyed by participant id instead of a platform identity.
pub fn join_participant_to_queue(
    path: &Path,
    project_id: &str,
    participant_id: &str,
) -> StorageResult<JoinParticipantQueueSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    let participant = find_participant_by_id(&connection, participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_id}")))?;

    if participant.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "participant does not belong to project".to_string(),
        ));
    }

    if participant.status != "active" {
        return Ok(JoinParticipantQueueSummary {
            status: "participantBlocked".to_string(),
            participant,
            queue_entry: None,
        });
    }

    let transaction = connection.transaction()?;
    upsert_local_installation(&transaction, &now)?;

    let (queue_id, season_id) =
        find_or_create_open_participation_queue(&transaction, project_id, &now)?;

    if let Some(queue_entry) =
        find_active_queue_entry_summary(&transaction, &queue_id, &participant.id)?
    {
        transaction.commit()?;
        return Ok(JoinParticipantQueueSummary {
            status: "alreadyQueued".to_string(),
            participant,
            queue_entry: Some(queue_entry),
        });
    }

    let queue_entry_id = format!("queue_entry_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());

    transaction.execute(
        "INSERT INTO queue_entries
          (id, queue_id, participant_id, state, joined_at, source)
         VALUES (?1, ?2, ?3, 'active', ?4, 'manual')",
        params![queue_entry_id, queue_id, participant.id, now],
    )?;
    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participation.joined', ?2, ?3, 'user_creator', 'install_local', ?4, ?5)",
        params![
            event_id,
            project_id,
            season_id,
            now,
            json_string(json!({
                "participantId": participant.id,
                "queueId": queue_id,
                "source": "manual"
            }))?
        ],
    )?;
    transaction.execute(
        "UPDATE participation_queues SET updated_at = ?1 WHERE id = ?2",
        params![now, queue_id],
    )?;
    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    Ok(JoinParticipantQueueSummary {
        status: "joined".to_string(),
        participant,
        queue_entry: find_queue_entry_summary_by_id(&connection, &queue_entry_id)?,
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParticipantSuspensionSummary {
    pub id: String,
    pub project_id: String,
    pub participant_id: String,
    pub penalty_points: i64,
    pub created_at: String,
    pub actor_id: String,
    pub installation_id: String,
    pub lifted_at: Option<String>,
}

const PARTICIPANT_SUSPENSION_COLUMNS: &str = "id, project_id, participant_id, penalty_points, created_at, actor_id, installation_id, lifted_at";

fn participant_suspension_summary_from_row(
    row: &rusqlite::Row,
) -> rusqlite::Result<ParticipantSuspensionSummary> {
    Ok(ParticipantSuspensionSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        participant_id: row.get(2)?,
        penalty_points: row.get(3)?,
        created_at: row.get(4)?,
        actor_id: row.get(5)?,
        installation_id: row.get(6)?,
        lifted_at: row.get(7)?,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspendParticipantSummary {
    pub status: String,
    pub participant: ParticipantSummary,
    pub suspension: ParticipantSuspensionSummary,
}

/// "Suspendu pendant 1 tour" (optionally with a point penalty): sets
/// `participants.status` to `suspended` (excluded from the next player
/// draw, same as `banned`/non-`active` already is in
/// `drawEngine.ts`'s eligibility check) and records a
/// `participant_suspensions` row. The "1 round" duration is deliberately
/// not a stored expiry or a counted clock -- this tournament format only
/// ever has one duel in progress at a time, so "1 round" concretely means
/// "excluded from the next player draw", and is lifted by
/// `lift_all_active_suspensions` at the exact moment that draw happens
/// (see the duel workflow). `penalty_points` (0 or negative) is summed
/// into the participant's leaderboard total regardless of whether the
/// suspension itself has since been lifted -- the eligibility exclusion
/// is temporary, the scoring penalty is not.
pub fn suspend_participant(
    path: &Path,
    project_id: &str,
    participant_id: &str,
    penalty_points: i64,
) -> StorageResult<SuspendParticipantSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if penalty_points > 0 {
        return Err(StorageError::InvalidInput(
            "penalty points must be zero or negative".to_string(),
        ));
    }

    let participant = find_participant_by_id(&connection, participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_id}")))?;

    if participant.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "participant does not belong to project".to_string(),
        ));
    }

    let suspension_id = format!("suspension_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE participants SET status = 'suspended', updated_at = ?1 WHERE id = ?2 AND project_id = ?3",
        params![now, participant_id, project_id],
    )?;

    transaction.execute(
        "INSERT INTO participant_suspensions
          (id, project_id, participant_id, penalty_points, created_at, actor_id, installation_id, lifted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL)",
        params![
            suspension_id,
            project_id,
            participant_id,
            penalty_points,
            now,
            actor_id,
            installation_id
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.suspended', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "displayName": participant.display_name,
                "penaltyPoints": penalty_points,
                "suspensionId": suspension_id
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    let updated_participant =
        find_participant_by_id(&connection, participant_id)?.ok_or_else(|| {
            StorageError::NotFound(format!("participant {participant_id} after suspension"))
        })?;
    let suspension = connection
        .query_row(
            &format!(
                "SELECT {PARTICIPANT_SUSPENSION_COLUMNS} FROM participant_suspensions WHERE id = ?1"
            ),
            params![suspension_id],
            participant_suspension_summary_from_row,
        )
        .map_err(StorageError::from)?;

    Ok(SuspendParticipantSummary {
        status: "suspended".to_string(),
        participant: updated_participant,
        suspension,
    })
}

/// Called by the duel workflow the moment it performs the next player
/// draw: every participant still `suspended` (and not already lifted)
/// becomes eligible again, having served their "1 round" exclusion. Their
/// penalty points (if any) are untouched -- only the draw-eligibility
/// status is restored, per `suspend_participant`'s doc comment.
pub fn lift_all_active_suspensions(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<ParticipantSummary>> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let mut statement = connection.prepare(
        "SELECT participant_id FROM participant_suspensions
         WHERE project_id = ?1 AND lifted_at IS NULL",
    )?;
    let participant_ids: Vec<String> = statement
        .query_map(params![project_id], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    drop(statement);

    if participant_ids.is_empty() {
        return Ok(Vec::new());
    }

    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE participant_suspensions SET lifted_at = ?1 WHERE project_id = ?2 AND lifted_at IS NULL",
        params![now, project_id],
    )?;

    for participant_id in &participant_ids {
        transaction.execute(
            "UPDATE participants SET status = 'active', updated_at = ?1
             WHERE id = ?2 AND project_id = ?3 AND status = 'suspended'",
            params![now, participant_id, project_id],
        )?;
        transaction.execute(
            "INSERT INTO domain_events
              (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
             VALUES (?1, 'participant.suspension_lifted', ?2, ?3, ?4, ?5, ?6)",
            params![
                format!("event_{}", uuid::Uuid::new_v4()),
                project_id,
                actor_id,
                installation_id,
                now,
                json_string(json!({ "participantId": participant_id }))?
            ],
        )?;
    }

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    participant_ids
        .iter()
        .map(|participant_id| {
            find_participant_by_id(&connection, participant_id)?.ok_or_else(|| {
                StorageError::NotFound(format!(
                    "participant {participant_id} after lifting suspension"
                ))
            })
        })
        .collect()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuelRuleSummary {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn duel_rule_summary_from_row(row: &rusqlite::Row) -> rusqlite::Result<DuelRuleSummary> {
    Ok(DuelRuleSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

const DUEL_RULE_COLUMNS: &str = "id, project_id, name, description, created_at, updated_at";

/// The organizer's own catalog of rule variants a duel can be played
/// under (e.g. "Best of 1", "Draft restreint" -- whatever the actual
/// tournament's rules are). Deliberately just a name + optional
/// description the organizer defines themselves: this app has no idea
/// what game-specific rule variants a given tournament uses, so it
/// doesn't invent any.
pub fn create_duel_rule(
    path: &Path,
    project_id: &str,
    name: &str,
    description: Option<&str>,
) -> StorageResult<DuelRuleSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let name = name.trim();

    if name.is_empty() {
        return Err(StorageError::InvalidInput(
            "rule name cannot be empty".to_string(),
        ));
    }

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let description = description.map(str::trim).filter(|value| !value.is_empty());
    let rule_id = format!("duel_rule_{}", uuid::Uuid::new_v4());
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO duel_rules (id, project_id, name, description, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![rule_id, project_id, name, description, now],
    )?;
    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    connection
        .query_row(
            &format!("SELECT {DUEL_RULE_COLUMNS} FROM duel_rules WHERE id = ?1"),
            params![rule_id],
            duel_rule_summary_from_row,
        )
        .map_err(StorageError::from)
}

pub fn list_project_duel_rules(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<DuelRuleSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let mut statement = connection.prepare(&format!(
        "SELECT {DUEL_RULE_COLUMNS} FROM duel_rules WHERE project_id = ?1 ORDER BY created_at ASC"
    ))?;
    let rows = statement.query_map(params![project_id], duel_rule_summary_from_row)?;
    collect_mapped_rows(rows)
}

pub fn delete_duel_rule(path: &Path, project_id: &str, rule_id: &str) -> StorageResult<()> {
    let connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    let deleted = connection.execute(
        "DELETE FROM duel_rules WHERE id = ?1 AND project_id = ?2",
        params![rule_id, project_id],
    )?;

    if deleted == 0 {
        return Err(StorageError::NotFound(format!("duel rule {rule_id}")));
    }

    connection.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    Ok(())
}

pub fn rename_participant(
    path: &Path,
    project_id: &str,
    participant_id: &str,
    display_name: &str,
) -> StorageResult<RenameParticipantSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let next_display_name = display_name.trim();
    let participant = find_participant_by_id(&connection, participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_id}")))?;

    if participant.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "participant does not belong to project".to_string(),
        ));
    }

    let normalization_settings = project_normalization_settings(&connection, project_id)?;
    let next_normalized_game_name = normalize_game_name(display_name, &normalization_settings)?;

    if participant.display_name == next_display_name
        && participant.normalized_game_name == next_normalized_game_name
    {
        return Ok(RenameParticipantSummary {
            status: "unchanged".to_string(),
            participant,
            previous_display_name: None,
            previous_normalized_game_name: None,
            event_id: None,
        });
    }

    if let Some(existing) =
        find_participant_by_normalized_name(&connection, project_id, &next_normalized_game_name)?
    {
        if existing.id != participant_id {
            return Ok(RenameParticipantSummary {
                status: "duplicate".to_string(),
                participant: existing,
                previous_display_name: None,
                previous_normalized_game_name: None,
                event_id: None,
            });
        }
    }

    let previous_display_name = participant.display_name;
    let previous_normalized_game_name = participant.normalized_game_name;
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "UPDATE participants
         SET display_name = ?1, normalized_game_name = ?2, updated_at = ?3
         WHERE id = ?4 AND project_id = ?5",
        params![
            next_display_name,
            next_normalized_game_name,
            now,
            participant_id,
            project_id
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.display_name.changed', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "previousDisplayName": previous_display_name,
                "nextDisplayName": next_display_name,
                "previousNormalizedGameName": previous_normalized_game_name,
                "nextNormalizedGameName": next_normalized_game_name
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;

    transaction.commit()?;

    let updated = find_participant_by_id(&connection, participant_id)?.ok_or_else(|| {
        StorageError::NotFound(format!("participant {participant_id} after rename"))
    })?;

    Ok(RenameParticipantSummary {
        status: "updated".to_string(),
        participant: updated,
        previous_display_name: Some(previous_display_name),
        previous_normalized_game_name: Some(previous_normalized_game_name),
        event_id: Some(event_id),
    })
}

pub fn delete_or_archive_participant(
    path: &Path,
    project_id: &str,
    participant_id: &str,
) -> StorageResult<DeleteParticipantSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let participant = find_participant_by_id(&connection, participant_id)?
        .ok_or_else(|| StorageError::NotFound(format!("participant {participant_id}")))?;

    if participant.project_id != project_id {
        return Err(StorageError::InvalidInput(
            "participant does not belong to project".to_string(),
        ));
    }

    let related_activity_count = participant_related_activity_count(&connection, participant_id)?;
    if related_activity_count > 0 && participant.status == "archived" {
        return Ok(DeleteParticipantSummary {
            status: "alreadyArchived".to_string(),
            participant: Some(participant),
            event_id: None,
            related_activity_count,
        });
    }

    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, "Installation locale", now],
    )?;

    if related_activity_count > 0 {
        transaction.execute(
            "UPDATE participants SET status = 'archived', updated_at = ?1 WHERE id = ?2 AND project_id = ?3",
            params![now, participant_id, project_id],
        )?;

        transaction.execute(
            "INSERT INTO domain_events
              (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
             VALUES (?1, 'participant.archived_for_deletion', ?2, ?3, ?4, ?5, ?6)",
            params![
                event_id,
                project_id,
                actor_id,
                installation_id,
                now,
                json_string(json!({
                    "participantId": participant_id,
                    "displayName": participant.display_name,
                    "previousStatus": participant.status,
                    "nextStatus": "archived",
                    "relatedActivityCount": related_activity_count
                }))?
            ],
        )?;

        transaction.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![now, project_id],
        )?;
        transaction.commit()?;

        let archived = find_participant_by_id(&connection, participant_id)?.ok_or_else(|| {
            StorageError::NotFound(format!("participant {participant_id} after archive"))
        })?;

        return Ok(DeleteParticipantSummary {
            status: "archived".to_string(),
            participant: Some(archived),
            event_id: Some(event_id),
            related_activity_count,
        });
    }

    transaction.execute(
        "DELETE FROM participants WHERE id = ?1 AND project_id = ?2",
        params![participant_id, project_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.deleted', ?2, ?3, ?4, ?5, ?6)",
        params![
            event_id,
            project_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "participantId": participant_id,
                "displayName": participant.display_name,
                "relatedActivityCountBeforeDelete": related_activity_count
            }))?
        ],
    )?;

    transaction.execute(
        "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
        params![now, project_id],
    )?;
    transaction.commit()?;

    Ok(DeleteParticipantSummary {
        status: "deleted".to_string(),
        participant: None,
        event_id: Some(event_id),
        related_activity_count,
    })
}

pub fn export_project_to_directory(
    path: &Path,
    export_dir: &Path,
    project_id: &str,
) -> StorageResult<ExportSummary> {
    let connection = open_initialized_connection(path)?;
    let export = build_project_export(&connection, project_id)?;
    fs::create_dir_all(export_dir)?;

    let file_name = format!(
        "{}-{}-{}.poolaupot.json",
        sanitize_file_name(&export.project.name),
        export.project.id,
        sanitize_file_name(&export.exported_at)
    );
    let export_path = export_dir.join(file_name);
    let payload = serde_json::to_vec_pretty(&export)?;
    fs::write(&export_path, &payload)?;

    Ok(ExportSummary {
        project_id: export.project.id,
        project_name: export.project.name,
        path: export_path.display().to_string(),
        bytes: payload.len() as u64,
        participant_count: export.participants.len(),
        event_count: export.domain_events.len(),
        exported_at: export.exported_at,
    })
}

pub fn list_project_exports(export_dir: &Path) -> StorageResult<Vec<LocalExportSummary>> {
    list_exports_with_suffix(export_dir, ".poolaupot.json")
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectTemplateAutomationRule {
    label: String,
    enabled: bool,
    trigger: String,
    actions: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectTemplateSeason {
    name: String,
    configuration: serde_json::Value,
}

/// A project template is deliberately a different, ID-less shape from
/// `ProjectExport` — it captures reusable *structure/config* to start a
/// brand new project from, not a snapshot of one specific project's
/// state. Everything historical (participants, matches, queue entries,
/// domain events, snapshots) is excluded by construction: there is no
/// field for them here, so there is nothing to accidentally carry over,
/// matching the Phase 8 acceptance criterion that templates do not copy
/// historical results by default. Asset links are excluded too — their
/// payload is a local absolute filesystem path, meaningful only on the
/// installation that set it (the same reasoning already applied to why
/// asset links are never projected during sync — see `docs/roadmap.md`
/// Stage C).
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectTemplate {
    format: String,
    format_version: i64,
    exported_at: String,
    app: String,
    schema_version: i64,
    template_name: String,
    configuration: serde_json::Value,
    automation_rules: Vec<ProjectTemplateAutomationRule>,
    season: ProjectTemplateSeason,
}

fn build_project_template(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<ProjectTemplate> {
    let project = query_project_record(connection, project_id)?;
    let exported_at = current_timestamp(connection)?;
    let schema_version = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    let primary_season_id = find_primary_season_id(connection, project_id)?
        .ok_or_else(|| StorageError::NotFound(format!("season for project {project_id}")))?;
    let source_season = query_seasons(connection, project_id)?
        .into_iter()
        .find(|season| season.id == primary_season_id)
        .ok_or_else(|| StorageError::NotFound(format!("season {primary_season_id}")))?;

    let automation_rules = query_automation_rule_records(connection, project_id)?
        .into_iter()
        .map(|rule| ProjectTemplateAutomationRule {
            label: rule.label,
            enabled: rule.enabled,
            trigger: rule.trigger,
            actions: rule.actions,
        })
        .collect();

    Ok(ProjectTemplate {
        format: "poolaupot.project.template".to_string(),
        format_version: 1,
        exported_at,
        app: "PoolAuPot".to_string(),
        schema_version,
        template_name: project.name,
        configuration: project.configuration,
        automation_rules,
        season: ProjectTemplateSeason {
            name: source_season.name,
            configuration: source_season.configuration,
        },
    })
}

fn validate_project_template(template: &ProjectTemplate) -> StorageResult<()> {
    if template.format != "poolaupot.project.template" {
        return Err(StorageError::InvalidExport(format!(
            "unsupported template format {}",
            template.format
        )));
    }
    if template.format_version != 1 {
        return Err(StorageError::InvalidExport(format!(
            "unsupported template version {}",
            template.format_version
        )));
    }
    if template.schema_version > LATEST_SCHEMA_VERSION {
        return Err(StorageError::InvalidExport(format!(
            "template schema {} is newer than local schema {}",
            template.schema_version, LATEST_SCHEMA_VERSION
        )));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportTemplateSummary {
    pub project_id: String,
    pub template_name: String,
    pub path: String,
    pub bytes: u64,
    pub exported_at: String,
}

pub fn export_project_template_to_directory(
    path: &Path,
    export_dir: &Path,
    project_id: &str,
) -> StorageResult<ExportTemplateSummary> {
    let connection = open_initialized_connection(path)?;
    let template = build_project_template(&connection, project_id)?;
    fs::create_dir_all(export_dir)?;

    let file_name = format!(
        "{}-{}.poolaupot.template.json",
        sanitize_file_name(&template.template_name),
        sanitize_file_name(&template.exported_at)
    );
    let export_path = export_dir.join(file_name);
    let payload = serde_json::to_vec_pretty(&template)?;
    fs::write(&export_path, &payload)?;

    Ok(ExportTemplateSummary {
        project_id: project_id.to_string(),
        template_name: template.template_name,
        path: export_path.display().to_string(),
        bytes: payload.len() as u64,
        exported_at: template.exported_at,
    })
}

pub fn list_project_templates(export_dir: &Path) -> StorageResult<Vec<LocalExportSummary>> {
    list_exports_with_suffix(export_dir, ".poolaupot.template.json")
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectSummary {
    pub project_id: String,
    pub project_name: String,
    pub season_id: String,
    pub event_id: String,
}

/// Creates a brand-new, empty project (name + one active season, no
/// participants/matches/history) -- the primitive the creation wizard
/// (`docs/ux-corrective-roadmap.md` UX-R3) needs and that didn't exist
/// before it: every prior way to get a project either seeded the fixed
/// demo dataset or required an already-existing template/export file.
/// Mirrors `import_project_template_from_directory`'s project/season
/// insertion exactly, minus the template-reading step -- same id
/// generation, same `configuration_json` shape (an empty object; the
/// wizard fills it in afterward via the existing
/// `update_project_feature_manifest`/`update_project_normalization_settings`
/// commands rather than this one trying to do everything at once).
pub fn create_project(
    path: &Path,
    project_name: &str,
    season_name: &str,
) -> StorageResult<CreateProjectSummary> {
    let trimmed_name = project_name.trim();
    if trimmed_name.is_empty() {
        return Err(StorageError::InvalidInput(
            "project name cannot be empty".to_string(),
        ));
    }
    let trimmed_season_name = season_name.trim();
    let season_name = if trimmed_season_name.is_empty() {
        "Saison 1"
    } else {
        trimmed_season_name
    };

    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    let new_project_id = format!("project_{}", uuid::Uuid::new_v4());
    let new_season_id = format!("season_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;

    transaction.execute(
        "INSERT INTO projects (id, name, local_state, sync_mode, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, 'active', 'manual', '{}', ?3, ?3)",
        params![new_project_id, trimmed_name, now],
    )?;

    transaction.execute(
        "INSERT INTO seasons (id, project_id, name, status, starts_at, ends_at, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'active', NULL, NULL, '{}', ?4, ?4)",
        params![new_season_id, new_project_id, season_name, now],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'project.created', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            new_project_id,
            new_season_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "projectId": new_project_id,
                "projectName": trimmed_name,
                "seasonId": new_season_id,
                "seasonName": season_name
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(CreateProjectSummary {
        project_id: new_project_id,
        project_name: trimmed_name.to_string(),
        season_id: new_season_id,
        event_id,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTemplateSummary {
    pub status: String,
    pub project_id: String,
    pub project_name: String,
    pub season_id: String,
    pub automation_rule_count: usize,
    pub event_id: String,
}

/// Creates a brand new project from a template — the first way to create
/// a project in this app that isn't `seed_sample_project`'s hardcoded
/// sample data or importing a full history export. Always mints fresh
/// ids (project, season, every automation rule) rather than reusing
/// anything from the template file, since running the same template
/// twice should produce two independent projects, not a collision.
pub fn import_project_template_from_directory(
    path: &Path,
    export_dir: &Path,
    file_name: &str,
    new_project_name: &str,
) -> StorageResult<ImportTemplateSummary> {
    let export_path =
        safe_export_path_with_suffix(export_dir, file_name, ".poolaupot.template.json")?;
    let payload = fs::read_to_string(export_path)?;
    let template: ProjectTemplate = serde_json::from_str(&payload)?;
    validate_project_template(&template)?;

    let trimmed_name = new_project_name.trim();
    if trimmed_name.is_empty() {
        return Err(StorageError::InvalidInput(
            "project name cannot be empty".to_string(),
        ));
    }

    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    let new_project_id = format!("project_{}", uuid::Uuid::new_v4());
    let new_season_id = format!("season_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());
    let installation_id = "install_local";
    let actor_id = "user_creator";
    let transaction = connection.transaction()?;

    upsert_local_installation(&transaction, &now)?;

    transaction.execute(
        "INSERT INTO projects (id, name, local_state, sync_mode, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, 'active', 'manual', ?3, ?4, ?4)",
        params![
            new_project_id,
            trimmed_name,
            json_string(template.configuration)?,
            now
        ],
    )?;

    transaction.execute(
        "INSERT INTO seasons (id, project_id, name, status, starts_at, ends_at, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'active', NULL, NULL, ?4, ?5, ?5)",
        params![
            new_season_id,
            new_project_id,
            template.season.name,
            json_string(template.season.configuration)?,
            now
        ],
    )?;

    let mut automation_rule_count = 0usize;
    for rule in &template.automation_rules {
        let rule_id = format!("rule_{}", uuid::Uuid::new_v4());
        transaction.execute(
            "INSERT INTO automation_rules (id, project_id, label, enabled, trigger, actions_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                rule_id,
                new_project_id,
                rule.label,
                if rule.enabled { 1_i64 } else { 0_i64 },
                rule.trigger,
                json_string(serde_json::Value::Array(rule.actions.clone()))?,
                now
            ],
        )?;
        automation_rule_count += 1;
    }

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'project.created_from_template', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event_id,
            new_project_id,
            new_season_id,
            actor_id,
            installation_id,
            now,
            json_string(json!({
                "templateName": template.template_name,
                "projectId": new_project_id,
                "projectName": trimmed_name,
                "seasonId": new_season_id,
                "automationRuleCount": automation_rule_count
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(ImportTemplateSummary {
        status: "created".to_string(),
        project_id: new_project_id,
        project_name: trimmed_name.to_string(),
        season_id: new_season_id,
        automation_rule_count,
        event_id,
    })
}

/// Writes any `Serialize` value (in practice, a diagnostics bundle
/// assembled in `lib.rs` from both this module and `secrets.rs`) to its
/// own timestamped file in `export_dir`. Generic rather than tied to a
/// concrete diagnostics type, since this module has no reason to depend
/// on the secrets-namespace concept that shapes what a diagnostics
/// bundle actually contains.
pub fn write_diagnostics_bundle_to_directory<T: Serialize>(
    export_dir: &Path,
    generated_at: &str,
    bundle: &T,
) -> StorageResult<LocalExportSummary> {
    fs::create_dir_all(export_dir)?;
    let file_name = format!("diagnostics-{}.json", sanitize_file_name(generated_at));
    let export_path = export_dir.join(&file_name);
    let payload = serde_json::to_vec_pretty(bundle)?;
    fs::write(&export_path, &payload)?;

    Ok(LocalExportSummary {
        file_name,
        path: export_path.display().to_string(),
        bytes: payload.len() as u64,
    })
}

pub fn list_diagnostics_bundles(export_dir: &Path) -> StorageResult<Vec<LocalExportSummary>> {
    list_exports_with_suffix(export_dir, ".json")
}

fn list_exports_with_suffix(
    export_dir: &Path,
    suffix: &str,
) -> StorageResult<Vec<LocalExportSummary>> {
    fs::create_dir_all(export_dir)?;
    let mut exports = Vec::new();

    for entry in fs::read_dir(export_dir)? {
        let entry = entry?;
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        let Some(file_name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };

        if !file_name.ends_with(suffix) {
            continue;
        }

        exports.push(LocalExportSummary {
            file_name: file_name.to_string(),
            path: path.display().to_string(),
            bytes: entry.metadata()?.len(),
        });
    }

    exports.sort_by(|left, right| right.file_name.cmp(&left.file_name));
    Ok(exports)
}

pub fn import_project_export_from_directory(
    path: &Path,
    export_dir: &Path,
    file_name: &str,
) -> StorageResult<ImportSummary> {
    let export_path = safe_export_path(export_dir, file_name)?;
    let payload = fs::read_to_string(export_path)?;
    let export: ProjectExport = serde_json::from_str(&payload)?;
    validate_project_export(&export)?;

    let mut connection = open_initialized_connection(path)?;

    if project_exists(&connection, &export.project.id)? {
        return Ok(ImportSummary {
            project_id: export.project.id,
            project_name: export.project.name,
            status: "alreadyPresent".to_string(),
            participant_count: export.participants.len(),
            event_count: export.domain_events.len(),
        });
    }

    let participant_count = export.participants.len();
    let event_count = export.domain_events.len();
    let transaction = connection.transaction()?;
    insert_project_export(&transaction, &export)?;
    transaction.commit()?;

    Ok(ImportSummary {
        project_id: export.project.id,
        project_name: export.project.name,
        status: "imported".to_string(),
        participant_count,
        event_count,
    })
}

pub fn seed_sample_project(path: &Path) -> StorageResult<SeedSummary> {
    let mut connection = open_initialized_connection(path)?;
    let transaction = connection.transaction()?;
    let now = "2026-08-15T01:00:00.000Z";
    let project_id = "project_poolaupot";
    let season_id = "season_ygo_2026";
    let installation_id = "install_local";

    transaction.execute(
        "INSERT OR IGNORE INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)",
        params![installation_id, "Installation locale", now],
    )?;

    transaction.execute(
        "INSERT OR IGNORE INTO projects
          (id, name, local_state, sync_mode, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, 'active', 'manual', ?3, ?4, ?4)",
        params![
            project_id,
            "PoolAuPot",
            json_string(json!({
                "projectType": "leaderboard",
                "sources": ["manual", "csv", "twitch", "youtube"],
                "localFirst": true,
                "leaderboard": default_leaderboard_settings()
            }))?,
            now
        ],
    )?;

    transaction.execute(
        "INSERT OR IGNORE INTO seasons
          (id, project_id, name, status, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'active', ?4, ?5, ?5)",
        params![
            season_id,
            project_id,
            "Championnat ouvert Yu-Gi-Oh! 2026",
            json_string(json!({
                "registration": "open",
                "joinCommand": "!join",
                "leaveCommand": "!leave"
            }))?,
            now
        ],
    )?;

    let participants = [
        (
            "participant_dragonygo",
            "DragonYGO",
            "dragonygo",
            "active",
            "twitch",
            "tw_dragon",
        ),
        (
            "participant_mistral",
            "Mistral",
            "mistral",
            "active",
            "youtube",
            "yt_mistral",
        ),
        (
            "participant_nova",
            "Nova",
            "nova",
            "active",
            "twitch",
            "tw_nova",
        ),
        (
            "participant_rook",
            "Rook",
            "rook",
            "active",
            "manual",
            "manual_rook",
        ),
        (
            "participant_iris",
            "Iris",
            "iris",
            "active",
            "csv",
            "csv_iris",
        ),
        (
            "participant_vega",
            "Vega",
            "vega",
            "banned",
            "twitch",
            "tw_vega",
        ),
        (
            "participant_orion",
            "Orion",
            "orion",
            "active",
            "youtube",
            "yt_orion",
        ),
        (
            "participant_lumen",
            "Lumen",
            "lumen",
            "active",
            "manual",
            "manual_lumen",
        ),
    ];

    for (participant_id, display_name, normalized, status, platform, platform_id) in participants {
        transaction.execute(
            "INSERT OR IGNORE INTO participants
              (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                participant_id,
                project_id,
                display_name,
                normalized,
                status,
                now
            ],
        )?;

        transaction.execute(
            "INSERT OR IGNORE INTO platform_identities
              (id, project_id, participant_id, platform, stable_platform_id, display_name, linked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                format!("identity_{platform_id}"),
                project_id,
                participant_id,
                platform,
                platform_id,
                display_name,
                now
            ],
        )?;
    }

    let seeded_matches = [
        (
            "match_001",
            "participant_dragonygo",
            "participant_rook",
            Some("participant_dragonygo"),
            "win",
            None::<&str>,
            "completed",
            "2026-08-15T01:10:00.000Z",
        ),
        (
            "match_002",
            "participant_mistral",
            "participant_iris",
            None,
            "pending",
            None::<&str>,
            "pending",
            "2026-08-15T01:18:00.000Z",
        ),
        (
            "match_003",
            "participant_nova",
            "participant_orion",
            Some("participant_orion"),
            "win",
            None::<&str>,
            "completed",
            "2026-08-15T01:26:00.000Z",
        ),
    ];

    for (
        match_id,
        participant_a_id,
        participant_b_id,
        winner_id,
        result_type,
        forfeit_participant_id,
        status,
        created_at,
    ) in seeded_matches
    {
        transaction.execute(
            "INSERT OR IGNORE INTO matches
              (id, project_id, season_id, participant_a_id, participant_b_id, winner_id, result_type, forfeit_participant_id, status, source, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'seed', ?10, ?10)",
            params![
                match_id,
                project_id,
                season_id,
                participant_a_id,
                participant_b_id,
                winner_id,
                result_type,
                forfeit_participant_id,
                status,
                created_at
            ],
        )?;
    }

    let seeded_automation_rules = [
        (
            "chat-join-overlay",
            "Overlay join chat",
            true,
            "participation.joined",
            json!([
                {
                    "id": "set-last-participant",
                    "kind": "variable.set",
                    "variableName": "lastParticipant",
                    "value": "{{participant.displayName}}"
                },
                {
                    "id": "show-chat",
                    "kind": "obs.source.show",
                    "sceneName": "Stream principal",
                    "sourceName": "Chat"
                },
                {
                    "id": "ding",
                    "kind": "media.play",
                    "mediaId": "ding",
                    "motion": "subtle"
                }
            ]),
        ),
        (
            "draw-reveal",
            "Révélation tirage",
            true,
            "draw.completed",
            json!([
                {
                    "id": "switch-draw-scene",
                    "kind": "obs.scene.switch",
                    "sceneName": "Tirage live"
                },
                {
                    "id": "set-draw-seed",
                    "kind": "variable.set",
                    "variableName": "drawSeed",
                    "value": "{{draw.seed}}"
                }
            ]),
        ),
        (
            "match-result-lower-third",
            "Lower third résultat",
            true,
            "match.result.recorded",
            json!([
                {
                    "id": "set-winner-name",
                    "kind": "variable.set",
                    "variableName": "winnerName",
                    "value": "{{match.winner}}"
                },
                {
                    "id": "wait-short",
                    "kind": "wait",
                    "durationMs": 2500
                }
            ]),
        ),
        (
            "loop-a",
            "Boucle A",
            false,
            "manual",
            json!([
                {
                    "id": "run-loop-b",
                    "kind": "automation.run",
                    "ruleId": "loop-b"
                }
            ]),
        ),
        (
            "loop-b",
            "Boucle B",
            false,
            "manual",
            json!([
                {
                    "id": "run-loop-a",
                    "kind": "automation.run",
                    "ruleId": "loop-a"
                }
            ]),
        ),
    ];

    for (rule_id, label, enabled, trigger, actions) in seeded_automation_rules {
        transaction.execute(
            "INSERT OR IGNORE INTO automation_rules
              (id, project_id, label, enabled, trigger, actions_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                rule_id,
                project_id,
                label,
                if enabled { 1_i64 } else { 0_i64 },
                trigger,
                json_string(actions)?,
                now
            ],
        )?;
    }

    let event_payload = json_string(json!({ "name": "PoolAuPot", "seeded": true }))?;
    transaction.execute(
        "INSERT OR IGNORE INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'project.created', ?2, 'user_creator', ?3, ?4, ?5)",
        params![
            "event_seed_project_created",
            project_id,
            installation_id,
            "2026-08-15T00:55:00.000Z",
            event_payload
        ],
    )?;

    let season_payload = json_string(json!({ "name": "Championnat ouvert Yu-Gi-Oh! 2026" }))?;
    transaction.execute(
        "INSERT OR IGNORE INTO domain_events
          (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'season.created', ?2, ?3, 'user_creator', ?4, ?5, ?6)",
        params![
            "event_seed_season_created",
            project_id,
            season_id,
            installation_id,
            "2026-08-15T00:56:00.000Z",
            season_payload
        ],
    )?;

    transaction.commit()?;

    let connection = open_initialized_connection(path)?;
    Ok(SeedSummary {
        project_id: project_id.to_string(),
        season_id: season_id.to_string(),
        participant_count: count_rows(&connection, "participants")?,
        event_count: count_rows(&connection, "domain_events")?,
    })
}

fn open_initialized_connection(path: &Path) -> StorageResult<Connection> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut connection = Connection::open(path)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        CREATE TABLE IF NOT EXISTS schema_migrations (
          version INTEGER PRIMARY KEY,
          name TEXT NOT NULL,
          applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        );
        ",
    )?;
    apply_migrations(&mut connection)?;
    Ok(connection)
}

fn apply_migrations(connection: &mut Connection) -> StorageResult<()> {
    apply_migration_set(connection, MIGRATIONS)
}

fn apply_migration_set(connection: &mut Connection, migrations: &[Migration]) -> StorageResult<()> {
    let transaction = connection.transaction()?;

    for migration in migrations {
        let already_applied: Option<i64> = transaction
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = ?1",
                params![migration.version],
                |row| row.get(0),
            )
            .optional()?;

        if already_applied.is_some() {
            continue;
        }

        transaction.execute_batch(migration.sql)?;
        transaction.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
            params![migration.version, migration.name],
        )?;
    }

    transaction.commit()?;
    Ok(())
}

fn collect_health(path: &Path, connection: &Connection) -> StorageResult<DatabaseHealth> {
    let schema_version = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    let journal_mode = connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;

    Ok(DatabaseHealth {
        path: path.display().to_string(),
        schema_version,
        latest_schema_version: LATEST_SCHEMA_VERSION,
        journal_mode,
        project_count: count_rows(connection, "projects")?,
        season_count: count_rows(connection, "seasons")?,
        participant_count: count_rows(connection, "participants")?,
        event_count: count_rows(connection, "domain_events")?,
    })
}

fn build_project_export(connection: &Connection, project_id: &str) -> StorageResult<ProjectExport> {
    let project = query_project_record(connection, project_id)?;
    let exported_at = current_timestamp(connection)?;
    let schema_version = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    Ok(ProjectExport {
        format: "poolaupot.project.export".to_string(),
        format_version: 1,
        exported_at,
        app: "PoolAuPot".to_string(),
        schema_version,
        contains_secrets: false,
        redactions: vec![
            "oauth_tokens".to_string(),
            "obs_credentials".to_string(),
            "streamerbot_credentials".to_string(),
            "mixitup_credentials".to_string(),
            "local_logs".to_string(),
        ],
        seasons: query_seasons(connection, project_id)?,
        participants: query_participants(connection, project_id)?,
        platform_identities: query_platform_identities(connection, project_id)?,
        identity_link_requests: query_identity_link_request_records(connection, project_id)?,
        participation_queues: query_participation_queues(connection, project_id)?,
        queue_entries: query_queue_entries(connection, project_id)?,
        matches: query_matches(connection, project_id)?,
        automation_rules: query_automation_rule_records(connection, project_id)?,
        domain_events: query_domain_events(connection, project_id)?,
        snapshots: query_snapshots(connection, project_id)?,
        project,
    })
}

fn validate_project_export(export: &ProjectExport) -> StorageResult<()> {
    if export.format != "poolaupot.project.export" {
        return Err(StorageError::InvalidExport(format!(
            "unsupported format {}",
            export.format
        )));
    }

    if export.format_version != 1 {
        return Err(StorageError::InvalidExport(format!(
            "unsupported format version {}",
            export.format_version
        )));
    }

    if export.schema_version > LATEST_SCHEMA_VERSION {
        return Err(StorageError::InvalidExport(format!(
            "export schema {} is newer than local schema {}",
            export.schema_version, LATEST_SCHEMA_VERSION
        )));
    }

    if export.contains_secrets {
        return Err(StorageError::InvalidExport(
            "exports containing secrets are refused".to_string(),
        ));
    }

    validate_project_references(export)?;
    Ok(())
}

fn validate_official_draw_audit_export(export: &OfficialDrawAuditExport) -> StorageResult<()> {
    if export.format != "poolaupot.official-draw-audit.export" {
        return Err(StorageError::InvalidExport(format!(
            "unsupported draw audit export format {}",
            export.format
        )));
    }

    if export.format_version != 1 {
        return Err(StorageError::InvalidExport(format!(
            "unsupported draw audit export version {}",
            export.format_version
        )));
    }

    if export.contains_secrets {
        return Err(StorageError::InvalidExport(
            "draw audit exports containing secrets are refused".to_string(),
        ));
    }

    if export.selected_count != export.selected_participant_ids.len() {
        return Err(StorageError::InvalidExport(
            "draw audit export selected count does not match selected participant ids".to_string(),
        ));
    }

    let audit_selected_participant_ids = selected_participant_ids_from_audit(&export.audit);
    if audit_selected_participant_ids != export.selected_participant_ids {
        return Err(StorageError::InvalidExport(
            "draw audit export selection does not match audit payload".to_string(),
        ));
    }

    if export.seed.is_none()
        || export
            .audit
            .get("seed")
            .and_then(serde_json::Value::as_str)
            .is_none()
    {
        return Err(StorageError::InvalidExport(
            "draw audit export must include a seed".to_string(),
        ));
    }

    Ok(())
}

fn validate_project_references(export: &ProjectExport) -> StorageResult<()> {
    let project_id = &export.project.id;

    if export
        .seasons
        .iter()
        .any(|season| season.project_id != *project_id)
        || export
            .participants
            .iter()
            .any(|participant| participant.project_id != *project_id)
        || export
            .platform_identities
            .iter()
            .any(|identity| identity.project_id != *project_id)
        || export
            .identity_link_requests
            .iter()
            .any(|request| request.project_id != *project_id)
        || export
            .participation_queues
            .iter()
            .any(|queue| queue.project_id != *project_id)
        || export
            .matches
            .iter()
            .any(|match_record| match_record.project_id != *project_id)
        || export
            .automation_rules
            .iter()
            .any(|rule| rule.project_id != *project_id)
        || export
            .domain_events
            .iter()
            .any(|event| event.project_id != *project_id)
        || export
            .snapshots
            .iter()
            .any(|snapshot| snapshot.project_id != *project_id)
    {
        return Err(StorageError::InvalidExport(
            "one or more records reference another project".to_string(),
        ));
    }

    let season_ids: BTreeSet<&str> = export
        .seasons
        .iter()
        .map(|season| season.id.as_str())
        .collect();
    let participant_ids: BTreeSet<&str> = export
        .participants
        .iter()
        .map(|participant| participant.id.as_str())
        .collect();

    for match_record in &export.matches {
        if let Some(season_id) = &match_record.season_id {
            if !season_ids.contains(season_id.as_str()) {
                return Err(StorageError::InvalidExport(
                    "match references an unknown season".to_string(),
                ));
            }
        }

        if !participant_ids.contains(match_record.participant_a_id.as_str())
            || !participant_ids.contains(match_record.participant_b_id.as_str())
        {
            return Err(StorageError::InvalidExport(
                "match references an unknown participant".to_string(),
            ));
        }

        if match_record.participant_a_id == match_record.participant_b_id {
            return Err(StorageError::InvalidExport(
                "match cannot use the same participant twice".to_string(),
            ));
        }

        if let Some(winner_id) = &match_record.winner_id {
            if winner_id != &match_record.participant_a_id
                && winner_id != &match_record.participant_b_id
            {
                return Err(StorageError::InvalidExport(
                    "match winner must be one of match participants".to_string(),
                ));
            }
        }

        if let Some(forfeit_participant_id) = &match_record.forfeit_participant_id {
            if forfeit_participant_id != &match_record.participant_a_id
                && forfeit_participant_id != &match_record.participant_b_id
            {
                return Err(StorageError::InvalidExport(
                    "match forfeit participant must be one of match participants".to_string(),
                ));
            }
        }

        if !matches!(
            match_record.status.as_str(),
            "pending" | "completed" | "voided"
        ) {
            return Err(StorageError::InvalidExport(format!(
                "unsupported match status {}",
                match_record.status
            )));
        }

        match normalized_match_record_result_type(match_record).as_str() {
            "pending" => {
                if match_record.status != "pending"
                    || match_record.winner_id.is_some()
                    || match_record.forfeit_participant_id.is_some()
                {
                    return Err(StorageError::InvalidExport(
                        "pending matches cannot include result values".to_string(),
                    ));
                }
            }
            "win" => {
                if match_record.status != "completed" || match_record.winner_id.is_none() {
                    return Err(StorageError::InvalidExport(
                        "win matches must be completed with a winner".to_string(),
                    ));
                }
            }
            "draw" => {
                if match_record.status != "completed"
                    || match_record.winner_id.is_some()
                    || match_record.forfeit_participant_id.is_some()
                {
                    return Err(StorageError::InvalidExport(
                        "draw matches must be completed without winner or forfeit participant"
                            .to_string(),
                    ));
                }
            }
            "forfeit" => {
                if match_record.status != "completed"
                    || match_record.winner_id.is_none()
                    || match_record.forfeit_participant_id.is_none()
                    || match_record.winner_id == match_record.forfeit_participant_id
                {
                    return Err(StorageError::InvalidExport(
                        "forfeit matches must be completed with distinct winner and forfeiting participant"
                            .to_string(),
                    ));
                }
            }
            "voided" => {
                if match_record.status != "voided"
                    || match_record.winner_id.is_some()
                    || match_record.forfeit_participant_id.is_some()
                {
                    return Err(StorageError::InvalidExport(
                        "voided matches cannot include result values".to_string(),
                    ));
                }
            }
            other => {
                return Err(StorageError::InvalidExport(format!(
                    "unsupported match result type {other}"
                )));
            }
        }
    }

    validate_automation_rule_configs(
        export
            .automation_rules
            .iter()
            .map(AutomationRuleConfig::from)
            .collect(),
    )?;

    Ok(())
}

fn insert_project_export(
    transaction: &rusqlite::Transaction<'_>,
    export: &ProjectExport,
) -> StorageResult<()> {
    let installation_ids: BTreeSet<&str> = export
        .domain_events
        .iter()
        .map(|event| event.installation_id.as_str())
        .chain(
            export
                .identity_link_requests
                .iter()
                .map(|request| request.installation_id.as_str()),
        )
        .chain(
            export
                .snapshots
                .iter()
                .map(|snapshot| snapshot.installation_id.as_str()),
        )
        .collect();

    for installation_id in installation_ids {
        transaction.execute(
            "INSERT INTO installations (id, label, created_at, last_seen_at)
             VALUES (?1, ?1, ?2, ?2)
             ON CONFLICT(id) DO NOTHING",
            params![installation_id, export.exported_at],
        )?;
    }

    transaction.execute(
        "INSERT INTO projects
          (id, name, local_state, sync_mode, configuration_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            export.project.id,
            export.project.name,
            export.project.local_state,
            export.project.sync_mode,
            json_string(export.project.configuration.clone())?,
            export.project.created_at,
            export.project.updated_at
        ],
    )?;

    for season in &export.seasons {
        transaction.execute(
            "INSERT INTO seasons
              (id, project_id, name, status, starts_at, ends_at, configuration_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                season.id,
                season.project_id,
                season.name,
                season.status,
                season.starts_at,
                season.ends_at,
                json_string(season.configuration.clone())?,
                season.created_at,
                season.updated_at
            ],
        )?;
    }

    for participant in &export.participants {
        transaction.execute(
            "INSERT INTO participants
              (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                participant.id,
                participant.project_id,
                participant.display_name,
                participant.normalized_game_name,
                participant.status,
                participant.created_at,
                participant.updated_at
            ],
        )?;
    }

    for identity in &export.platform_identities {
        transaction.execute(
            "INSERT INTO platform_identities
              (id, project_id, participant_id, platform, stable_platform_id, display_name, linked_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                identity.id,
                identity.project_id,
                identity.participant_id,
                identity.platform,
                identity.stable_platform_id,
                identity.display_name,
                identity.linked_at,
                identity.revoked_at
            ],
        )?;
    }

    for request in &export.identity_link_requests {
        transaction.execute(
            "INSERT INTO identity_link_requests
              (id, project_id, participant_id, platform, stable_platform_id, display_name, normalized_game_name, status, requested_at, resolved_at, actor_id, installation_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                request.id,
                request.project_id,
                request.participant_id,
                request.platform,
                request.stable_platform_id,
                request.display_name,
                request.normalized_game_name,
                request.status,
                request.requested_at,
                request.resolved_at,
                request.actor_id,
                request.installation_id
            ],
        )?;
    }

    for queue in &export.participation_queues {
        transaction.execute(
            "INSERT INTO participation_queues
              (id, project_id, season_id, label, state, snapshot_json, opened_at, closed_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                queue.id,
                queue.project_id,
                queue.season_id,
                queue.label,
                queue.state,
                optional_json_string(&queue.snapshot)?,
                queue.opened_at,
                queue.closed_at,
                queue.created_at,
                queue.updated_at
            ],
        )?;
    }

    for entry in &export.queue_entries {
        transaction.execute(
            "INSERT INTO queue_entries
              (id, queue_id, participant_id, state, joined_at, left_at, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.id,
                entry.queue_id,
                entry.participant_id,
                entry.state,
                entry.joined_at,
                entry.left_at,
                entry.source
            ],
        )?;
    }

    for match_record in &export.matches {
        transaction.execute(
            "INSERT INTO matches
              (id, project_id, season_id, participant_a_id, participant_b_id, winner_id, result_type, forfeit_participant_id, status, source, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                match_record.id,
                match_record.project_id,
                match_record.season_id,
                match_record.participant_a_id,
                match_record.participant_b_id,
                match_record.winner_id,
                normalized_match_record_result_type(match_record),
                match_record.forfeit_participant_id,
                match_record.status,
                match_record.source,
                match_record.created_at,
                match_record.updated_at
            ],
        )?;
    }

    for rule in &export.automation_rules {
        transaction.execute(
            "INSERT INTO automation_rules
              (id, project_id, label, enabled, trigger, actions_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                rule.id,
                rule.project_id,
                rule.label,
                if rule.enabled { 1_i64 } else { 0_i64 },
                rule.trigger,
                json_string(serde_json::Value::Array(rule.actions.clone()))?,
                rule.created_at,
                rule.updated_at
            ],
        )?;
    }

    for event in &export.domain_events {
        transaction.execute(
            "INSERT INTO domain_events
              (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json, sync_state, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                event.id,
                event.event_type,
                event.project_id,
                event.season_id,
                event.actor_id,
                event.installation_id,
                event.occurred_at,
                json_string(event.payload.clone())?,
                event.sync_state,
                event.created_at
            ],
        )?;
    }

    for snapshot in &export.snapshots {
        transaction.execute(
            "INSERT INTO snapshots
              (id, project_id, season_id, reason, payload_json, created_at, actor_id, installation_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                snapshot.id,
                snapshot.project_id,
                snapshot.season_id,
                snapshot.reason,
                json_string(snapshot.payload.clone())?,
                snapshot.created_at,
                snapshot.actor_id,
                snapshot.installation_id
            ],
        )?;
    }

    Ok(())
}

fn project_exists(connection: &Connection, project_id: &str) -> StorageResult<bool> {
    let existing: Option<String> = connection
        .query_row(
            "SELECT id FROM projects WHERE id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(existing.is_some())
}

fn upsert_local_installation(
    transaction: &rusqlite::Transaction<'_>,
    now: &str,
) -> StorageResult<()> {
    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES ('install_local', 'Installation locale', ?1, ?1)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![now],
    )?;
    Ok(())
}

fn find_primary_season_id(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Option<String>> {
    connection
        .query_row(
            "
            SELECT id
            FROM seasons
            WHERE project_id = ?1
            ORDER BY
              CASE status WHEN 'active' THEN 0 ELSE 1 END,
              created_at DESC
            LIMIT 1
            ",
            params![project_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(StorageError::from)
}

const LOCAL_INSTALLATION_ID: &str = "install_local";

fn validate_acquisition_mode(mode: &str) -> StorageResult<String> {
    match mode {
        "direct" | "streamerbot" | "mixitup" => Ok(mode.to_string()),
        _ => Err(StorageError::InvalidInput(format!(
            "unknown acquisition mode {mode}"
        ))),
    }
}

/// Which tool this *installation* (this one machine, never synced to
/// other organizers -- see docs/ux-corrective-roadmap.md UX-R11 and
/// mission §21) expects to receive chat/queue commands from: PoolAuPot's
/// own direct chat reading, or an external automation tool (Streamer.bot,
/// Mix It Up) relaying commands through the new local HTTP API instead.
/// Purely informational today -- it labels the source in the UI, it
/// doesn't yet gate which commands are accepted.
pub fn get_installation_acquisition_mode(path: &Path) -> StorageResult<String> {
    let connection = open_initialized_connection(path)?;

    connection
        .query_row(
            "SELECT acquisition_mode FROM installations WHERE id = ?1",
            params![LOCAL_INSTALLATION_ID],
            |row| row.get(0),
        )
        .optional()
        .map_err(StorageError::from)
        .map(|mode| mode.unwrap_or_else(|| "direct".to_string()))
}

pub fn set_installation_acquisition_mode(path: &Path, mode: &str) -> StorageResult<String> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;
    let mode = validate_acquisition_mode(mode)?;
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at, acquisition_mode)
         VALUES (?1, ?2, ?3, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET acquisition_mode = excluded.acquisition_mode, last_seen_at = excluded.last_seen_at",
        params![LOCAL_INSTALLATION_ID, "Installation locale", now, mode],
    )?;
    transaction.commit()?;

    Ok(mode)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStateSummary {
    pub queue_id: String,
    pub project_id: String,
    pub season_id: String,
    pub state: String,
}

/// Opens (or creates, if none exists yet for the project's primary
/// season) the participation queue -- used by the local HTTP API
/// (UX-R11) so an external tool (Streamer.bot, Mix It Up, a curl
/// script) has a real, persisted way to open registration independent
/// of whatever the desktop window's own session state currently shows.
/// See docs/ux-corrective-roadmap.md UX-R11 for why this is
/// deliberately a separate, additive capability rather than a rewrite
/// of the Control Room's own (still ephemeral, main-window-only)
/// participation toggle.
pub fn open_participation_queue(path: &Path, project_id: &str) -> StorageResult<QueueStateSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let transaction = connection.transaction()?;
    let (queue_id, season_id) = match find_any_participation_queue(&transaction, project_id)? {
        Some(existing) => existing,
        None => find_or_create_open_participation_queue(&transaction, project_id, &now)?,
    };
    transaction.execute(
        "UPDATE participation_queues SET state = 'open', opened_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, queue_id],
    )?;
    transaction.commit()?;

    Ok(QueueStateSummary {
        queue_id,
        project_id: project_id.to_string(),
        season_id,
        state: "open".to_string(),
    })
}

/// Closes the currently-open participation queue, if any. A no-op
/// (returns the already-closed state of the most recent queue) when
/// nothing is open -- there's nothing meaningful to "conflict" with
/// here, closing twice is always safe.
pub fn close_participation_queue(
    path: &Path,
    project_id: &str,
) -> StorageResult<QueueStateSummary> {
    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let transaction = connection.transaction()?;
    let open_queue = find_open_participation_queue(&transaction, project_id)?;

    let (queue_id, season_id) = match open_queue {
        Some((queue_id, season_id)) => {
            transaction.execute(
                "UPDATE participation_queues SET state = 'closed', closed_at = ?1, updated_at = ?1 WHERE id = ?2",
                params![now, queue_id],
            )?;
            (queue_id, season_id)
        }
        None => {
            let season_id = find_primary_season_id(&transaction, project_id)?.ok_or_else(|| {
                StorageError::NotFound(format!("active season for project {project_id}"))
            })?;
            (String::new(), season_id)
        }
    };
    transaction.commit()?;

    Ok(QueueStateSummary {
        queue_id,
        project_id: project_id.to_string(),
        season_id,
        state: "closed".to_string(),
    })
}

fn find_open_participation_queue(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Option<(String, String)>> {
    connection
        .query_row(
            "
            SELECT id, season_id
            FROM participation_queues
            WHERE project_id = ?1 AND state = 'open'
            ORDER BY opened_at DESC, created_at DESC
            LIMIT 1
            ",
            params![project_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(StorageError::from)
}

/// Unlike `find_open_participation_queue`, this doesn't filter by
/// state -- used by `open_participation_queue` (UX-R11) to *reopen* an
/// existing (possibly closed) queue instead of creating a duplicate one
/// every time an external tool calls the local API.
fn find_any_participation_queue(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Option<(String, String)>> {
    connection
        .query_row(
            "
            SELECT id, season_id
            FROM participation_queues
            WHERE project_id = ?1
            ORDER BY created_at DESC
            LIMIT 1
            ",
            params![project_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(StorageError::from)
}

fn find_or_create_open_participation_queue(
    connection: &Connection,
    project_id: &str,
    now: &str,
) -> StorageResult<(String, String)> {
    if let Some(queue) = find_open_participation_queue(connection, project_id)? {
        return Ok(queue);
    }

    let season_id = find_primary_season_id(connection, project_id)?
        .ok_or_else(|| StorageError::NotFound(format!("active season for project {project_id}")))?;
    let queue_id = format!("queue_{}", uuid::Uuid::new_v4());

    connection.execute(
        "INSERT INTO participation_queues
          (id, project_id, season_id, label, state, snapshot_json, opened_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'File chat', 'open', ?4, ?5, ?5, ?5)",
        params![
            queue_id,
            project_id,
            season_id,
            json_string(json!({
                "source": "chat.mock",
                "createdBy": "apply_chat_command"
            }))?,
            now
        ],
    )?;

    Ok((queue_id, season_id))
}

#[allow(clippy::too_many_arguments)]
fn resolve_chat_participant_for_command(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    platform: &str,
    stable_platform_id: &str,
    display_name: &str,
    game_name: &str,
    occurred_at: &str,
    raw_text: &str,
    message_id: &str,
) -> StorageResult<ChatParticipantResolution> {
    if let Some(participant) =
        find_participant_by_identity(transaction, project_id, platform, stable_platform_id)?
    {
        return Ok(ChatParticipantResolution {
            status: "alreadyRegistered".to_string(),
            participant: Some(participant),
            request: None,
            event_ids: Vec::new(),
        });
    }

    if let Some(request) =
        find_pending_identity_link_request(transaction, project_id, platform, stable_platform_id)?
    {
        let participant = find_participant_by_id(transaction, &request.participant_id)?
            .ok_or_else(|| {
                StorageError::NotFound(format!("participant {}", request.participant_id))
            })?;

        return Ok(ChatParticipantResolution {
            status: "pendingExisting".to_string(),
            participant: Some(participant),
            request: Some(request),
            event_ids: Vec::new(),
        });
    }

    let normalization_settings = project_normalization_settings(transaction, project_id)?;
    let normalized_game_name = normalize_game_name(game_name, &normalization_settings)?;

    if let Some(participant) =
        find_participant_by_normalized_name(transaction, project_id, &normalized_game_name)?
    {
        let request_id = format!("identity_request_{}", uuid::Uuid::new_v4());
        let event_id = format!("event_{}", uuid::Uuid::new_v4());

        transaction.execute(
            "INSERT INTO identity_link_requests
              (id, project_id, participant_id, platform, stable_platform_id, display_name, normalized_game_name, status, requested_at, actor_id, installation_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', ?8, 'chat_mock', 'install_local')",
            params![
                request_id,
                project_id,
                participant.id,
                platform,
                stable_platform_id,
                display_name,
                normalized_game_name,
                occurred_at
            ],
        )?;
        transaction.execute(
            "INSERT INTO domain_events
              (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
             VALUES (?1, 'identity.link.requested', ?2, 'chat_mock', 'install_local', ?3, ?4)",
            params![
                event_id,
                project_id,
                occurred_at,
                json_string(json!({
                    "requestId": request_id,
                    "participantId": participant.id.as_str(),
                    "platform": platform,
                    "stablePlatformId": stable_platform_id,
                    "displayName": display_name,
                    "normalizedGameName": normalized_game_name,
                    "messageId": message_id,
                    "rawText": raw_text,
                    "source": "chat.mock"
                }))?
            ],
        )?;

        let request =
            find_identity_link_request_by_id(transaction, &request_id)?.ok_or_else(|| {
                StorageError::NotFound(format!("identity link request {request_id} after insert"))
            })?;

        return Ok(ChatParticipantResolution {
            status: "pendingReview".to_string(),
            participant: Some(participant),
            request: Some(request),
            event_ids: vec![event_id],
        });
    }

    let participant_id = format!("participant_{}", uuid::Uuid::new_v4());
    let identity_id = format!("identity_{}", uuid::Uuid::new_v4());
    let participant_event_id = format!("event_{}", uuid::Uuid::new_v4());
    let identity_event_id = format!("event_{}", uuid::Uuid::new_v4());

    transaction.execute(
        "INSERT INTO participants
          (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
        params![
            participant_id,
            project_id,
            game_name,
            normalized_game_name,
            occurred_at
        ],
    )?;
    transaction.execute(
        "INSERT INTO platform_identities
          (id, project_id, participant_id, platform, stable_platform_id, display_name, linked_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            identity_id,
            project_id,
            participant_id,
            platform,
            stable_platform_id,
            display_name,
            occurred_at
        ],
    )?;
    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'participant.registered', ?2, 'chat_mock', 'install_local', ?3, ?4)",
        params![
            participant_event_id,
            project_id,
            occurred_at,
            json_string(json!({
                "participantId": participant_id,
                "displayName": game_name,
                "normalizedGameName": normalized_game_name,
                "platform": platform,
                "stablePlatformId": stable_platform_id,
                "messageId": message_id,
                "rawText": raw_text,
                "source": "chat.mock"
            }))?
        ],
    )?;
    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'identity.linked', ?2, 'chat_mock', 'install_local', ?3, ?4)",
        params![
            identity_event_id,
            project_id,
            occurred_at,
            json_string(json!({
                "participantId": participant_id,
                "identityId": identity_id,
                "platform": platform,
                "stablePlatformId": stable_platform_id,
                "displayName": display_name,
                "messageId": message_id,
                "source": "chat.mock"
            }))?
        ],
    )?;

    let participant = find_participant_by_id(transaction, &participant_id)?.ok_or_else(|| {
        StorageError::NotFound(format!(
            "participant {participant_id} after chat identity insert"
        ))
    })?;

    Ok(ChatParticipantResolution {
        status: "createdAndLinked".to_string(),
        participant: Some(participant),
        request: None,
        event_ids: vec![participant_event_id, identity_event_id],
    })
}

fn query_pending_identity_link_request_summaries(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<IdentityLinkRequestSummary>> {
    let mut statement = connection.prepare(
        "
        SELECT
          r.id,
          r.project_id,
          r.participant_id,
          p.display_name,
          r.platform,
          r.stable_platform_id,
          r.display_name,
          r.normalized_game_name,
          r.status,
          r.requested_at,
          r.resolved_at
        FROM identity_link_requests r
        JOIN participants p ON p.id = r.participant_id
        WHERE r.project_id = ?1 AND r.status = 'pending'
        ORDER BY r.requested_at ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], identity_link_request_summary_from_row)?;
    collect_mapped_rows(rows)
}

fn find_pending_identity_link_request(
    connection: &Connection,
    project_id: &str,
    platform: &str,
    stable_platform_id: &str,
) -> StorageResult<Option<IdentityLinkRequestSummary>> {
    connection
        .query_row(
            "
            SELECT
              r.id,
              r.project_id,
              r.participant_id,
              p.display_name,
              r.platform,
              r.stable_platform_id,
              r.display_name,
              r.normalized_game_name,
              r.status,
              r.requested_at,
              r.resolved_at
            FROM identity_link_requests r
            JOIN participants p ON p.id = r.participant_id
            WHERE r.project_id = ?1
              AND r.platform = ?2
              AND r.stable_platform_id = ?3
              AND r.status = 'pending'
            ",
            params![project_id, platform, stable_platform_id],
            identity_link_request_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn find_identity_link_request_by_id(
    connection: &Connection,
    request_id: &str,
) -> StorageResult<Option<IdentityLinkRequestSummary>> {
    connection
        .query_row(
            "
            SELECT
              r.id,
              r.project_id,
              r.participant_id,
              p.display_name,
              r.platform,
              r.stable_platform_id,
              r.display_name,
              r.normalized_game_name,
              r.status,
              r.requested_at,
              r.resolved_at
            FROM identity_link_requests r
            JOIN participants p ON p.id = r.participant_id
            WHERE r.id = ?1
            ",
            params![request_id],
            identity_link_request_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn identity_link_request_summary_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<IdentityLinkRequestSummary> {
    Ok(IdentityLinkRequestSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        participant_id: row.get(2)?,
        participant_display_name: row.get(3)?,
        platform: row.get(4)?,
        stable_platform_id: row.get(5)?,
        display_name: row.get(6)?,
        normalized_game_name: row.get(7)?,
        status: row.get(8)?,
        requested_at: row.get(9)?,
        resolved_at: row.get(10)?,
    })
}

struct ParsedCsvParticipantRow {
    row_number: usize,
    display_name: String,
}

fn participant_normalized_names_for_settings(
    participants: &[ParticipantSummary],
    settings: &GameNameNormalizationSettings,
) -> StorageResult<BTreeMap<String, String>> {
    let mut normalized_names = BTreeMap::new();

    for participant in participants {
        normalized_names.insert(
            participant.id.clone(),
            normalize_game_name(&participant.display_name, settings)?,
        );
    }

    Ok(normalized_names)
}

fn normalization_conflicts(
    participants: &[ParticipantSummary],
    normalized_names: &BTreeMap<String, String>,
) -> Vec<NormalizationConflictSummary> {
    let mut grouped_participants: BTreeMap<String, Vec<ParticipantSummary>> = BTreeMap::new();

    for participant in participants {
        if let Some(normalized_name) = normalized_names.get(&participant.id) {
            grouped_participants
                .entry(normalized_name.clone())
                .or_default()
                .push(participant.clone());
        }
    }

    grouped_participants
        .into_iter()
        .filter_map(|(normalized_game_name, participants)| {
            if participants.len() > 1 {
                Some(NormalizationConflictSummary {
                    normalized_game_name,
                    participants,
                })
            } else {
                None
            }
        })
        .collect()
}

fn query_csv_import_batch_participants(
    connection: &Connection,
    project_id: &str,
    import_batch_id: &str,
) -> StorageResult<Vec<ParticipantSummary>> {
    let mut statement = connection.prepare(
        "
        SELECT DISTINCT
          p.id,
          p.project_id,
          p.display_name,
          p.normalized_game_name,
          p.status,
          p.created_at,
          p.updated_at,
          (SELECT COUNT(*) FROM platform_identities i WHERE i.participant_id = p.id AND i.revoked_at IS NULL),
          (SELECT COALESCE(SUM(s.penalty_points), 0) FROM participant_suspensions s WHERE s.participant_id = p.id)
        FROM domain_events e
        JOIN participants p ON p.id = json_extract(e.payload_json, '$.participantId')
        WHERE e.project_id = ?1
          AND e.event_type = 'participant.registered'
          AND json_extract(e.payload_json, '$.source') = 'csv'
          AND json_extract(e.payload_json, '$.importBatchId') = ?2
        ORDER BY p.created_at ASC, p.display_name ASC
        ",
    )?;
    let rows = statement.query_map(
        params![project_id, import_batch_id],
        participant_summary_from_row,
    )?;
    collect_mapped_rows(rows)
}

fn participant_has_csv_rollback_blockers(
    connection: &Connection,
    participant_id: &str,
    import_batch_id: &str,
) -> StorageResult<bool> {
    let identity_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM platform_identities WHERE participant_id = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let queue_entry_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM queue_entries WHERE participant_id = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let identity_request_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM identity_link_requests WHERE participant_id = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let snapshot_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM snapshots WHERE json_extract(payload_json, '$.participantId') = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let event_count: i64 = connection.query_row(
        "
        SELECT COUNT(*)
        FROM domain_events
        WHERE json_extract(payload_json, '$.participantId') = ?1
          AND NOT (
            event_type = 'participant.registered'
            AND json_extract(payload_json, '$.source') = 'csv'
            AND json_extract(payload_json, '$.importBatchId') = ?2
          )
        ",
        params![participant_id, import_batch_id],
        |row| row.get(0),
    )?;

    Ok(
        identity_count + queue_entry_count + identity_request_count + snapshot_count + event_count
            > 0,
    )
}

fn build_participant_csv_preview(
    connection: &Connection,
    project_id: &str,
    csv_text: &str,
) -> StorageResult<CsvParticipantPreviewSummary> {
    let parsed_rows = parse_participant_csv_rows(csv_text)?;
    let normalization_settings = project_normalization_settings(connection, project_id)?;
    let mut seen_in_csv = BTreeMap::new();
    let mut preview_rows = Vec::new();
    let mut creatable_count = 0;
    let mut duplicate_count = 0;
    let mut invalid_count = 0;

    for parsed_row in parsed_rows {
        let display_name = parsed_row.display_name.trim().to_string();
        let row = if display_name.is_empty() {
            CsvParticipantPreviewRow {
                row_number: parsed_row.row_number,
                display_name,
                normalized_game_name: None,
                status: "invalid".to_string(),
                reason: Some("missing display name".to_string()),
                existing_participant: None,
            }
        } else if has_unsafe_csv_prefix(&display_name) {
            CsvParticipantPreviewRow {
                row_number: parsed_row.row_number,
                display_name,
                normalized_game_name: None,
                status: "invalid".to_string(),
                reason: Some(
                    "display name starts with a spreadsheet formula character (=, +, -, @)"
                        .to_string(),
                ),
                existing_participant: None,
            }
        } else {
            match normalize_game_name(&display_name, &normalization_settings) {
                Ok(normalized_game_name) => {
                    if let Some(existing_participant) = find_participant_by_normalized_name(
                        connection,
                        project_id,
                        &normalized_game_name,
                    )? {
                        CsvParticipantPreviewRow {
                            row_number: parsed_row.row_number,
                            display_name,
                            normalized_game_name: Some(normalized_game_name),
                            status: "duplicateExisting".to_string(),
                            reason: Some("already exists in project".to_string()),
                            existing_participant: Some(existing_participant),
                        }
                    } else if let Some(first_row_number) =
                        seen_in_csv.get(&normalized_game_name).copied()
                    {
                        CsvParticipantPreviewRow {
                            row_number: parsed_row.row_number,
                            display_name,
                            normalized_game_name: Some(normalized_game_name),
                            status: "duplicateCsv".to_string(),
                            reason: Some(format!("duplicate of CSV row {first_row_number}")),
                            existing_participant: None,
                        }
                    } else {
                        seen_in_csv.insert(normalized_game_name.clone(), parsed_row.row_number);
                        CsvParticipantPreviewRow {
                            row_number: parsed_row.row_number,
                            display_name,
                            normalized_game_name: Some(normalized_game_name),
                            status: "create".to_string(),
                            reason: None,
                            existing_participant: None,
                        }
                    }
                }
                Err(error) => CsvParticipantPreviewRow {
                    row_number: parsed_row.row_number,
                    display_name,
                    normalized_game_name: None,
                    status: "invalid".to_string(),
                    reason: Some(error.to_string()),
                    existing_participant: None,
                },
            }
        };

        match row.status.as_str() {
            "create" => creatable_count += 1,
            "duplicateExisting" | "duplicateCsv" => duplicate_count += 1,
            "invalid" => invalid_count += 1,
            _ => {}
        }

        preview_rows.push(row);
    }

    Ok(CsvParticipantPreviewSummary {
        total_rows: preview_rows.len(),
        creatable_count,
        duplicate_count,
        invalid_count,
        rows: preview_rows,
    })
}

fn parse_participant_csv_rows(csv_text: &str) -> StorageResult<Vec<ParsedCsvParticipantRow>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(csv_text.as_bytes());
    let mut records = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let record =
            record.map_err(|error| StorageError::InvalidInput(format!("invalid CSV: {error}")))?;
        if !is_blank_csv_record(&record) {
            records.push((index + 1, record));
        }
    }

    let Some((_, first_record)) = records.first() else {
        return Ok(Vec::new());
    };
    let (start_index, name_column_index) =
        if let Some(header_column_index) = participant_csv_name_column_index(first_record) {
            (1, header_column_index)
        } else {
            (0, 0)
        };

    Ok(records
        .into_iter()
        .skip(start_index)
        .map(|(row_number, record)| ParsedCsvParticipantRow {
            row_number,
            display_name: record
                .get(name_column_index)
                .unwrap_or("")
                .trim()
                .to_string(),
        })
        .collect())
}

fn is_blank_csv_record(record: &csv::StringRecord) -> bool {
    record.iter().all(|field| field.trim().is_empty())
}

fn participant_csv_name_column_index(record: &csv::StringRecord) -> Option<usize> {
    record.iter().position(|field| {
        matches!(
            normalize_csv_header(field).as_str(),
            "pseudo"
                | "pseudoingame"
                | "displayname"
                | "gamename"
                | "name"
                | "nom"
                | "participant"
                | "player"
                | "joueur"
        )
    })
}

fn normalize_csv_header(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

fn query_participant_summaries(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<ParticipantSummary>> {
    let mut statement = connection.prepare(
        "
        SELECT
          p.id,
          p.project_id,
          p.display_name,
          p.normalized_game_name,
          p.status,
          p.created_at,
          p.updated_at,
          (SELECT COUNT(*) FROM platform_identities i WHERE i.participant_id = p.id AND i.revoked_at IS NULL),
          (SELECT COALESCE(SUM(s.penalty_points), 0) FROM participant_suspensions s WHERE s.participant_id = p.id)
        FROM participants p
        WHERE p.project_id = ?1
        ORDER BY p.display_name ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], participant_summary_from_row)?;
    collect_mapped_rows(rows)
}

fn find_participant_by_normalized_name(
    connection: &Connection,
    project_id: &str,
    normalized_game_name: &str,
) -> StorageResult<Option<ParticipantSummary>> {
    connection
        .query_row(
            "
            SELECT
              p.id,
              p.project_id,
              p.display_name,
              p.normalized_game_name,
              p.status,
              p.created_at,
              p.updated_at,
              (SELECT COUNT(*) FROM platform_identities i WHERE i.participant_id = p.id AND i.revoked_at IS NULL),
              (SELECT COALESCE(SUM(s.penalty_points), 0) FROM participant_suspensions s WHERE s.participant_id = p.id)
            FROM participants p
            WHERE p.project_id = ?1 AND p.normalized_game_name = ?2
            ",
            params![project_id, normalized_game_name],
            participant_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn find_participant_by_identity(
    connection: &Connection,
    project_id: &str,
    platform: &str,
    stable_platform_id: &str,
) -> StorageResult<Option<ParticipantSummary>> {
    connection
        .query_row(
            "
            SELECT
              p.id,
              p.project_id,
              p.display_name,
              p.normalized_game_name,
              p.status,
              p.created_at,
              p.updated_at,
              (SELECT COUNT(*) FROM platform_identities i WHERE i.participant_id = p.id AND i.revoked_at IS NULL),
              (SELECT COALESCE(SUM(s.penalty_points), 0) FROM participant_suspensions s WHERE s.participant_id = p.id)
            FROM participants p
            JOIN platform_identities identity ON identity.participant_id = p.id
            WHERE identity.project_id = ?1
              AND identity.platform = ?2
              AND identity.stable_platform_id = ?3
              AND identity.revoked_at IS NULL
            ",
            params![project_id, platform, stable_platform_id],
            participant_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn find_participant_by_id(
    connection: &Connection,
    participant_id: &str,
) -> StorageResult<Option<ParticipantSummary>> {
    connection
        .query_row(
            "
            SELECT
              p.id,
              p.project_id,
              p.display_name,
              p.normalized_game_name,
              p.status,
              p.created_at,
              p.updated_at,
              (SELECT COUNT(*) FROM platform_identities i WHERE i.participant_id = p.id AND i.revoked_at IS NULL),
              (SELECT COALESCE(SUM(s.penalty_points), 0) FROM participant_suspensions s WHERE s.participant_id = p.id)
            FROM participants p
            WHERE p.id = ?1
            ",
            params![participant_id],
            participant_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn participant_related_activity_count(
    connection: &Connection,
    participant_id: &str,
) -> StorageResult<i64> {
    let identity_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM platform_identities WHERE participant_id = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let queue_entry_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM queue_entries WHERE participant_id = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let event_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM domain_events WHERE json_extract(payload_json, '$.participantId') = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let snapshot_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM snapshots WHERE json_extract(payload_json, '$.participantId') = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let identity_request_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM identity_link_requests WHERE participant_id = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;
    let match_count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM matches
         WHERE participant_a_id = ?1 OR participant_b_id = ?1 OR winner_id = ?1",
        params![participant_id],
        |row| row.get(0),
    )?;

    Ok(identity_count
        + queue_entry_count
        + event_count
        + snapshot_count
        + identity_request_count
        + match_count)
}

fn participant_summary_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ParticipantSummary> {
    Ok(ParticipantSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        display_name: row.get(2)?,
        normalized_game_name: row.get(3)?,
        status: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        identity_count: row.get(7)?,
        penalty_points: row.get(8)?,
    })
}

fn query_project_record(connection: &Connection, project_id: &str) -> StorageResult<ProjectRecord> {
    let row = connection
        .query_row(
            "
            SELECT id, name, local_state, sync_mode, configuration_json, created_at, updated_at
            FROM projects
            WHERE id = ?1
            ",
            params![project_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| StorageError::NotFound(format!("project {project_id}")))?;

    let (id, name, local_state, sync_mode, configuration_json, created_at, updated_at) = row;

    Ok(ProjectRecord {
        id,
        name,
        local_state,
        sync_mode,
        configuration: json_value(&configuration_json)?,
        created_at,
        updated_at,
    })
}

fn query_seasons(connection: &Connection, project_id: &str) -> StorageResult<Vec<SeasonRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, name, status, starts_at, ends_at, configuration_json, created_at, updated_at
        FROM seasons
        WHERE project_id = ?1
        ORDER BY created_at ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        let configuration_json: String = row.get(6)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
            configuration_json,
            row.get::<_, String>(7)?,
            row.get::<_, String>(8)?,
        ))
    })?;

    let mut records = Vec::new();
    for row in rows {
        let (
            id,
            project_id,
            name,
            status,
            starts_at,
            ends_at,
            configuration_json,
            created_at,
            updated_at,
        ) = row?;
        records.push(SeasonRecord {
            id,
            project_id,
            name,
            status,
            starts_at,
            ends_at,
            configuration: json_value(&configuration_json)?,
            created_at,
            updated_at,
        });
    }
    Ok(records)
}

fn query_participants(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<ParticipantRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, display_name, normalized_game_name, status, created_at, updated_at
        FROM participants
        WHERE project_id = ?1
        ORDER BY display_name ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(ParticipantRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            display_name: row.get(2)?,
            normalized_game_name: row.get(3)?,
            status: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    })?;
    collect_mapped_rows(rows)
}

fn query_platform_identities(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<PlatformIdentityRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, participant_id, platform, stable_platform_id, display_name, linked_at, revoked_at
        FROM platform_identities
        WHERE project_id = ?1
        ORDER BY linked_at ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(PlatformIdentityRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            participant_id: row.get(2)?,
            platform: row.get(3)?,
            stable_platform_id: row.get(4)?,
            display_name: row.get(5)?,
            linked_at: row.get(6)?,
            revoked_at: row.get(7)?,
        })
    })?;
    collect_mapped_rows(rows)
}

fn query_identity_link_request_records(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<IdentityLinkRequestRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, participant_id, platform, stable_platform_id, display_name,
               normalized_game_name, status, requested_at, resolved_at, actor_id, installation_id
        FROM identity_link_requests
        WHERE project_id = ?1
        ORDER BY requested_at ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(IdentityLinkRequestRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            participant_id: row.get(2)?,
            platform: row.get(3)?,
            stable_platform_id: row.get(4)?,
            display_name: row.get(5)?,
            normalized_game_name: row.get(6)?,
            status: row.get(7)?,
            requested_at: row.get(8)?,
            resolved_at: row.get(9)?,
            actor_id: row.get(10)?,
            installation_id: row.get(11)?,
        })
    })?;
    collect_mapped_rows(rows)
}

fn query_participation_queues(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<ParticipationQueueRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, season_id, label, state, snapshot_json, opened_at, closed_at, created_at, updated_at
        FROM participation_queues
        WHERE project_id = ?1
        ORDER BY created_at ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        let snapshot_json: Option<String> = row.get(5)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            snapshot_json,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, String>(8)?,
            row.get::<_, String>(9)?,
        ))
    })?;

    let mut records = Vec::new();
    for row in rows {
        let (
            id,
            project_id,
            season_id,
            label,
            state,
            snapshot_json,
            opened_at,
            closed_at,
            created_at,
            updated_at,
        ) = row?;
        records.push(ParticipationQueueRecord {
            id,
            project_id,
            season_id,
            label,
            state,
            snapshot: optional_json_value(snapshot_json)?,
            opened_at,
            closed_at,
            created_at,
            updated_at,
        });
    }
    Ok(records)
}

fn query_queue_entries(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<QueueEntryRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT qe.id, qe.queue_id, qe.participant_id, qe.state, qe.joined_at, qe.left_at, qe.source
        FROM queue_entries qe
        INNER JOIN participation_queues q ON q.id = qe.queue_id
        WHERE q.project_id = ?1
        ORDER BY qe.joined_at ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(QueueEntryRecord {
            id: row.get(0)?,
            queue_id: row.get(1)?,
            participant_id: row.get(2)?,
            state: row.get(3)?,
            joined_at: row.get(4)?,
            left_at: row.get(5)?,
            source: row.get(6)?,
        })
    })?;
    collect_mapped_rows(rows)
}

fn query_queue_entry_summaries(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<QueueEntrySummary>> {
    let mut statement = connection.prepare(
        "
        SELECT
          qe.id,
          qe.queue_id,
          q.project_id,
          q.season_id,
          qe.participant_id,
          p.display_name,
          qe.state,
          qe.joined_at,
          qe.left_at,
          qe.source
        FROM queue_entries qe
        INNER JOIN participation_queues q ON q.id = qe.queue_id
        INNER JOIN participants p ON p.id = qe.participant_id
        WHERE q.project_id = ?1
        ORDER BY
          CASE WHEN qe.left_at IS NULL THEN 0 ELSE 1 END,
          qe.joined_at DESC
        ",
    )?;
    let rows = statement.query_map(params![project_id], queue_entry_summary_from_row)?;
    collect_mapped_rows(rows)
}

fn find_active_queue_entry_summary(
    connection: &Connection,
    queue_id: &str,
    participant_id: &str,
) -> StorageResult<Option<QueueEntrySummary>> {
    connection
        .query_row(
            "
            SELECT
              qe.id,
              qe.queue_id,
              q.project_id,
              q.season_id,
              qe.participant_id,
              p.display_name,
              qe.state,
              qe.joined_at,
              qe.left_at,
              qe.source
            FROM queue_entries qe
            INNER JOIN participation_queues q ON q.id = qe.queue_id
            INNER JOIN participants p ON p.id = qe.participant_id
            WHERE qe.queue_id = ?1
              AND qe.participant_id = ?2
              AND qe.left_at IS NULL
            LIMIT 1
            ",
            params![queue_id, participant_id],
            queue_entry_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn find_queue_entry_summary_by_id(
    connection: &Connection,
    entry_id: &str,
) -> StorageResult<Option<QueueEntrySummary>> {
    connection
        .query_row(
            "
            SELECT
              qe.id,
              qe.queue_id,
              q.project_id,
              q.season_id,
              qe.participant_id,
              p.display_name,
              qe.state,
              qe.joined_at,
              qe.left_at,
              qe.source
            FROM queue_entries qe
            INNER JOIN participation_queues q ON q.id = qe.queue_id
            INNER JOIN participants p ON p.id = qe.participant_id
            WHERE qe.id = ?1
            ",
            params![entry_id],
            queue_entry_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn queue_entry_summary_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<QueueEntrySummary> {
    Ok(QueueEntrySummary {
        id: row.get(0)?,
        queue_id: row.get(1)?,
        project_id: row.get(2)?,
        season_id: row.get(3)?,
        participant_id: row.get(4)?,
        participant_display_name: row.get(5)?,
        state: row.get(6)?,
        joined_at: row.get(7)?,
        left_at: row.get(8)?,
        source: row.get(9)?,
    })
}

fn query_matches(connection: &Connection, project_id: &str) -> StorageResult<Vec<MatchRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, season_id, participant_a_id, participant_b_id, winner_id,
               result_type, forfeit_participant_id, status, source, created_at, updated_at
        FROM matches
        WHERE project_id = ?1
        ORDER BY created_at ASC, id ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(MatchRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            season_id: row.get(2)?,
            participant_a_id: row.get(3)?,
            participant_b_id: row.get(4)?,
            winner_id: row.get(5)?,
            result_type: row.get(6)?,
            forfeit_participant_id: row.get(7)?,
            status: row.get(8)?,
            source: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    })?;
    collect_mapped_rows(rows)
}

fn query_automation_rule_records(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<AutomationRuleRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, label, enabled, trigger, actions_json, created_at, updated_at
        FROM automation_rules
        WHERE project_id = ?1
        ORDER BY created_at ASC, id ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        let actions_json: String = row.get(5)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, String>(4)?,
            actions_json,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
        ))
    })?;

    let mut records = Vec::new();
    for row in rows {
        let (id, project_id, label, enabled, trigger, actions_json, created_at, updated_at) = row?;
        let actions_value = json_value(&actions_json)?;
        let actions = actions_value.as_array().cloned().ok_or_else(|| {
            StorageError::InvalidInput(
                "automation rule actions must be stored as an array".to_string(),
            )
        })?;

        records.push(AutomationRuleRecord {
            id,
            project_id,
            label,
            enabled: enabled != 0,
            trigger,
            actions,
            created_at,
            updated_at,
        });
    }
    Ok(records)
}

fn query_match_summaries(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<MatchSummary>> {
    let mut statement = connection.prepare(
        "
        SELECT
          m.id,
          m.project_id,
          m.season_id,
          m.participant_a_id,
          participant_a.display_name,
          m.participant_b_id,
          participant_b.display_name,
          m.winner_id,
          winner.display_name,
          m.result_type,
          m.forfeit_participant_id,
          forfeit_participant.display_name,
          m.status,
          m.source,
          m.created_at,
          m.updated_at
        FROM matches m
        JOIN participants participant_a ON participant_a.id = m.participant_a_id
        JOIN participants participant_b ON participant_b.id = m.participant_b_id
        LEFT JOIN participants winner ON winner.id = m.winner_id
        LEFT JOIN participants forfeit_participant ON forfeit_participant.id = m.forfeit_participant_id
        WHERE m.project_id = ?1
        ORDER BY m.created_at ASC, m.id ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], match_summary_from_row)?;
    collect_mapped_rows(rows)
}

fn find_match_summary_by_id(
    connection: &Connection,
    match_id: &str,
) -> StorageResult<Option<MatchSummary>> {
    connection
        .query_row(
            "
            SELECT
              m.id,
              m.project_id,
              m.season_id,
              m.participant_a_id,
              participant_a.display_name,
              m.participant_b_id,
              participant_b.display_name,
              m.winner_id,
              winner.display_name,
              m.result_type,
              m.forfeit_participant_id,
              forfeit_participant.display_name,
              m.status,
              m.source,
              m.created_at,
              m.updated_at
            FROM matches m
            JOIN participants participant_a ON participant_a.id = m.participant_a_id
            JOIN participants participant_b ON participant_b.id = m.participant_b_id
            LEFT JOIN participants winner ON winner.id = m.winner_id
            LEFT JOIN participants forfeit_participant ON forfeit_participant.id = m.forfeit_participant_id
            WHERE m.id = ?1
            ",
            params![match_id],
            match_summary_from_row,
        )
        .optional()
        .map_err(StorageError::from)
}

fn find_latest_match_result_event(
    connection: &Connection,
    project_id: &str,
    match_id: &str,
) -> StorageResult<Option<MatchResultEventRecord>> {
    let row = connection
        .query_row(
            "
            SELECT id, payload_json
            FROM domain_events
            WHERE project_id = ?1
              AND event_type = 'match.result.recorded'
              AND json_extract(payload_json, '$.matchId') = ?2
            ORDER BY occurred_at DESC, created_at DESC, id DESC
            LIMIT 1
            ",
            params![project_id, match_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;

    row.map(|(id, payload_json)| match_result_event_record_from_payload(id, &payload_json))
        .transpose()
}

fn match_result_event_record_from_payload(
    id: String,
    payload_json: &str,
) -> StorageResult<MatchResultEventRecord> {
    let payload = json_value(payload_json)?;
    let previous_winner_id = optional_json_string_field(&payload, "previousWinnerId");
    let previous_status =
        json_string_field(&payload, "previousStatus").unwrap_or_else(|| "pending".to_string());
    let previous_forfeit_participant_id =
        optional_json_string_field(&payload, "previousForfeitParticipantId");
    let previous_result_type = optional_json_string_field(&payload, "previousResultType")
        .unwrap_or_else(|| {
            infer_match_result_type(
                &previous_status,
                previous_winner_id.as_deref(),
                previous_forfeit_participant_id.as_deref(),
            )
        });

    Ok(MatchResultEventRecord {
        id,
        previous_winner_id,
        previous_result_type,
        previous_forfeit_participant_id,
    })
}

fn match_summary_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MatchSummary> {
    Ok(MatchSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        season_id: row.get(2)?,
        participant_a_id: row.get(3)?,
        participant_a_display_name: row.get(4)?,
        participant_b_id: row.get(5)?,
        participant_b_display_name: row.get(6)?,
        winner_id: row.get(7)?,
        winner_display_name: row.get(8)?,
        result_type: row.get(9)?,
        forfeit_participant_id: row.get(10)?,
        forfeit_participant_display_name: row.get(11)?,
        status: row.get(12)?,
        source: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn query_domain_events(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<DomainEventRecord>> {
    // `occurred_at`/`created_at` alone can tie: two events written in the
    // same transaction (e.g. a participant.registered + identity.linked
    // pair) share one `occurred_at` and can share the same millisecond
    // `created_at` too, since SQLite's `strftime('%f', 'now')` only has
    // millisecond resolution. `rowid` breaks the tie with true insertion
    // order, which matters here: sync push order determines the order a
    // remote installation applies these events in, and a projector for a
    // later event type (e.g. identity.linked, which foreign-keys to a
    // participant row) can fail if it arrives before the event that
    // creates that row. See sync-server's near-identical
    // cursor_pagination_returns_events_from_the_same_batch_after_the_cursor
    // fix for the same class of bug on the server side.
    let mut statement = connection.prepare(
        "
        SELECT id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json, sync_state, created_at
        FROM domain_events
        WHERE project_id = ?1
        ORDER BY occurred_at ASC, created_at ASC, rowid ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        let payload_json: String = row.get(7)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            payload_json,
            row.get::<_, String>(8)?,
            row.get::<_, String>(9)?,
        ))
    })?;

    let mut records = Vec::new();
    for row in rows {
        let (
            id,
            event_type,
            project_id,
            season_id,
            actor_id,
            installation_id,
            occurred_at,
            payload_json,
            sync_state,
            created_at,
        ) = row?;
        records.push(DomainEventRecord {
            id,
            event_type,
            project_id,
            season_id,
            actor_id,
            installation_id,
            occurred_at,
            payload: json_value(&payload_json)?,
            sync_state,
            created_at,
        });
    }
    Ok(records)
}

/// Events not yet acknowledged by a sync server (see `sync-server/` and
/// `src-tauri/src/sync.rs`). `sync_state` starts as `'local'` for every
/// event created on this installation; the sync client marks it `'synced'`
/// once a push has been accepted.
pub fn unsynced_domain_events(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<DomainEventRecord>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let all = query_domain_events(&connection, project_id)?;
    Ok(all
        .into_iter()
        .filter(|event| event.sync_state != "synced")
        .collect())
}

pub fn mark_domain_events_synced(
    path: &Path,
    project_id: &str,
    event_ids: &[String],
) -> StorageResult<usize> {
    let connection = open_initialized_connection(path)?;
    let mut updated = 0;

    for id in event_ids {
        updated += connection.execute(
            "UPDATE domain_events SET sync_state = 'synced' WHERE id = ?1 AND project_id = ?2",
            params![id, project_id],
        )?;
    }

    Ok(updated)
}

/// An event as received from a sync server (see `sync-server/` and
/// `src-tauri/src/sync.rs`) — the same shape the server stores and forwards,
/// before it's been decided whether this installation has a projector for
/// its `event_type`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteEvent {
    pub id: String,
    pub project_id: String,
    pub event_type: String,
    pub season_id: Option<String>,
    pub actor_id: String,
    pub installation_id: String,
    pub occurred_at: String,
    pub payload_json: serde_json::Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyRemoteEventsSummary {
    pub received_count: usize,
    pub applied_count: usize,
    pub recorded_count: usize,
    pub conflicted_count: usize,
}

/// Which event types are checked for conflicts, and how to read the
/// entity id they mutate out of their payload. Deliberately narrow: only
/// event types that *mutate* an existing entity are worth checking —
/// creation events (`participant.registered`, `identity.linked`,
/// `draw.completed`, `participation.joined`) already resolve safely via
/// `INSERT OR IGNORE`, and two installations both creating the "same"
/// thing independently isn't a conflict in any sense a human needs to
/// arbitrate. Returns `None` for any event type not in this list, which
/// simply skips conflict detection for it (not a claim that such an event
/// can never conflict — just that it isn't checked yet).
fn conflict_entity_key(event_type: &str, payload: &serde_json::Value) -> Option<String> {
    match event_type {
        "participant.status.changed"
        | "participant.archived_for_deletion"
        | "participant.display_name.changed"
        | "participant.deleted" => {
            json_string_field(payload, "participantId").map(|id| format!("participant:{id}"))
        }
        "match.result.recorded" => {
            json_string_field(payload, "matchId").map(|id| format!("match:{id}"))
        }
        "configuration.changed" => json_string_field(payload, "scope")
            .map(|scope| format!("project-configuration:{scope}")),
        _ => None,
    }
}

/// Finds a not-yet-synced local event (`sync_state != 'synced'`) that
/// mutates the same entity as `entity_key` — the signal that this
/// installation and the remote event's origin both changed the same
/// thing independently, without either having seen the other's change
/// yet. Scans rather than querying by a stored column because the entity
/// key is derived from `payload_json`, not a column of its own; the
/// local unsynced backlog is expected to be small (it shrinks every time
/// `push_local_events` succeeds), so this is not the O(n) concern it
/// would be against the full event history.
fn find_conflicting_local_event(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    entity_key: &str,
) -> StorageResult<Option<DomainEventRecord>> {
    let mut statement = transaction.prepare(
        "SELECT id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json, sync_state, created_at
         FROM domain_events
         WHERE project_id = ?1 AND sync_state != 'synced'
         ORDER BY created_at ASC, rowid ASC",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        let payload_json: String = row.get(7)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            payload_json,
            row.get::<_, String>(8)?,
            row.get::<_, String>(9)?,
        ))
    })?;

    for row in rows {
        let (
            id,
            event_type,
            row_project_id,
            season_id,
            actor_id,
            installation_id,
            occurred_at,
            payload_json,
            sync_state,
            created_at,
        ) = row?;
        let payload = json_value(&payload_json)?;
        if conflict_entity_key(&event_type, &payload).as_deref() == Some(entity_key) {
            return Ok(Some(DomainEventRecord {
                id,
                event_type,
                project_id: row_project_id,
                season_id,
                actor_id,
                installation_id,
                occurred_at,
                payload,
                sync_state,
                created_at,
            }));
        }
    }
    Ok(None)
}

/// Records a detected conflict (a queue row for human resolution via
/// `resolve_sync_conflict`, plus a `conflict.detected` audit event) and
/// returns its id. Conflict resolution is itself an auditable event, same
/// as every other consequential decision in this app — see
/// `docs/roadmap.md` Stage C, which named this as a stated requirement
/// before conflict detection existed to satisfy it.
fn record_sync_conflict(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    entity_key: &str,
    local: &DomainEventRecord,
    remote: &RemoteEvent,
    now: &str,
) -> StorageResult<String> {
    let conflict_id = format!("conflict_{}", uuid::Uuid::new_v4());
    let event_id = format!("event_{}", uuid::Uuid::new_v4());

    transaction.execute(
        "INSERT INTO sync_conflicts
          (id, project_id, entity_key, local_event_id, local_event_type, local_payload_json,
           remote_event_id, remote_event_type, remote_payload_json, remote_installation_id,
           detected_at, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'pending')",
        params![
            conflict_id,
            project_id,
            entity_key,
            local.id,
            local.event_type,
            json_string(local.payload.clone())?,
            remote.id,
            remote.event_type,
            remote.payload_json.to_string(),
            remote.installation_id,
            now
        ],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'conflict.detected', ?2, 'user_creator', 'install_local', ?3, ?4)",
        params![
            event_id,
            project_id,
            now,
            json_string(json!({
                "conflictId": conflict_id,
                "entityKey": entity_key,
                "localEventId": local.id,
                "localEventType": local.event_type,
                "remoteEventId": remote.id,
                "remoteEventType": remote.event_type,
                "remoteInstallationId": remote.installation_id
            }))?
        ],
    )?;

    Ok(conflict_id)
}

/// Applies a batch of remote events (already pulled from a sync server, in
/// server order) to this installation: for event types with a known
/// projector, updates the corresponding read-model tables; for every event
/// regardless of whether it has a projector, records it in `domain_events`
/// (`sync_state = 'synced'`, since it's already on the server) so the local
/// audit trail stays complete even for event types this installation
/// doesn't know how to project yet. Advances the per-project sync cursor to
/// the last event in the batch.
///
/// Before projecting a mutation-type event (see `conflict_entity_key`),
/// checks whether this installation has an unsynced local event mutating
/// the same entity — a genuine concurrent edit, not just a missing
/// dependency. When found, the remote event is *not* applied: instead it's
/// queued in `sync_conflicts` for a human to resolve via
/// `resolve_sync_conflict`, and `conflicted_count` is incremented instead
/// of `applied_count`. The event is still recorded in `domain_events`
/// either way, for audit completeness.
///
/// Both the read-model writes and the `domain_events` insert are
/// idempotent (`INSERT OR IGNORE` keyed by the event's own ids), so
/// reapplying an already-seen batch — including a batch made up entirely of
/// this installation's own previously-pushed events — is always safe.
pub fn apply_remote_events(
    path: &Path,
    project_id: &str,
    events: &[RemoteEvent],
) -> StorageResult<ApplyRemoteEventsSummary> {
    let mut connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let transaction = connection.transaction()?;
    let now = current_timestamp(&transaction)?;
    let mut applied_count = 0;
    let mut conflicted_count = 0;
    let mut recorded_count = 0;
    let mut last_event_id: Option<&str> = None;

    for event in events {
        if event.project_id != project_id {
            continue;
        }

        // A remote event's installation_id is, by definition, likely one
        // this database has never seen before — it belongs to another
        // organizer's machine. domain_events has a FOREIGN KEY on
        // installations(id), so it must exist locally before the insert
        // below, same as upsert_local_installation does for this
        // installation's own id elsewhere in this file.
        ensure_installation_exists(&transaction, &event.installation_id, &now)?;

        let conflict = match conflict_entity_key(&event.event_type, &event.payload_json) {
            Some(entity_key) => {
                find_conflicting_local_event(&transaction, project_id, &entity_key)?
                    .map(|local| (entity_key, local))
            }
            None => None,
        };

        if let Some((entity_key, local)) = conflict {
            record_sync_conflict(&transaction, project_id, &entity_key, &local, event, &now)?;
            conflicted_count += 1;
        } else if apply_event_projection(&transaction, event)? {
            applied_count += 1;
        }

        let inserted = transaction.execute(
            "INSERT OR IGNORE INTO domain_events
              (id, event_type, project_id, season_id, actor_id, installation_id, occurred_at, payload_json, sync_state)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'synced')",
            params![
                event.id,
                event.event_type,
                event.project_id,
                event.season_id,
                event.actor_id,
                event.installation_id,
                event.occurred_at,
                event.payload_json.to_string()
            ],
        )?;
        if inserted > 0 {
            recorded_count += 1;
        }

        last_event_id = Some(&event.id);
    }

    if let Some(cursor) = last_event_id {
        transaction.execute(
            "INSERT INTO sync_cursors (project_id, last_pulled_event_id, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(project_id) DO UPDATE SET
               last_pulled_event_id = excluded.last_pulled_event_id,
               updated_at = excluded.updated_at",
            params![project_id, cursor, now],
        )?;
    }

    transaction.commit()?;

    Ok(ApplyRemoteEventsSummary {
        received_count: events.len(),
        applied_count,
        recorded_count,
        conflicted_count,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConflictSummary {
    pub id: String,
    pub project_id: String,
    pub entity_key: String,
    pub local_event_id: String,
    pub local_event_type: String,
    pub local_payload: serde_json::Value,
    pub remote_event_id: String,
    pub remote_event_type: String,
    pub remote_payload: serde_json::Value,
    pub remote_installation_id: String,
    pub detected_at: String,
    pub status: String,
}

pub fn list_pending_sync_conflicts(
    path: &Path,
    project_id: &str,
) -> StorageResult<Vec<SyncConflictSummary>> {
    let connection = open_initialized_connection(path)?;

    if !project_exists(&connection, project_id)? {
        return Err(StorageError::NotFound(format!("project {project_id}")));
    }

    let mut statement = connection.prepare(
        "SELECT id, project_id, entity_key, local_event_id, local_event_type, local_payload_json,
                remote_event_id, remote_event_type, remote_payload_json, remote_installation_id,
                detected_at, status
         FROM sync_conflicts
         WHERE project_id = ?1 AND status = 'pending'
         ORDER BY detected_at ASC",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        let local_payload_json: String = row.get(5)?;
        let remote_payload_json: String = row.get(8)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            local_payload_json,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
            remote_payload_json,
            row.get::<_, String>(9)?,
            row.get::<_, String>(10)?,
            row.get::<_, String>(11)?,
        ))
    })?;

    let mut conflicts = Vec::new();
    for row in rows {
        let (
            id,
            project_id,
            entity_key,
            local_event_id,
            local_event_type,
            local_payload_json,
            remote_event_id,
            remote_event_type,
            remote_payload_json,
            remote_installation_id,
            detected_at,
            status,
        ) = row?;
        conflicts.push(SyncConflictSummary {
            id,
            project_id,
            entity_key,
            local_event_id,
            local_event_type,
            local_payload: json_value(&local_payload_json)?,
            remote_event_id,
            remote_event_type,
            remote_payload: json_value(&remote_payload_json)?,
            remote_installation_id,
            detected_at,
            status,
        });
    }
    Ok(conflicts)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolveSyncConflictSummary {
    pub status: String,
    pub conflict_id: String,
    pub resolution: String,
    pub event_id: String,
}

/// Resolves a pending conflict one of two ways: `"keepLocal"` leaves
/// things exactly as they are — the remote event was never applied in
/// the first place, so there's nothing to undo — while `"keepRemote"`
/// applies the remote event's projector now, using the *current* moment
/// as its effective timestamp (this is a deliberate human decision
/// taking effect now, not a backdated replay). Either way the decision
/// itself becomes a `conflict.resolved` audit event, per the same
/// principle `record_sync_conflict` already applies to detection.
pub fn resolve_sync_conflict(
    path: &Path,
    project_id: &str,
    conflict_id: &str,
    resolution: &str,
) -> StorageResult<ResolveSyncConflictSummary> {
    if resolution != "keepLocal" && resolution != "keepRemote" {
        return Err(StorageError::InvalidInput(format!(
            "unknown conflict resolution '{resolution}', expected 'keepLocal' or 'keepRemote'"
        )));
    }

    let mut connection = open_initialized_connection(path)?;
    let now = current_timestamp(&connection)?;

    let conflict = connection
        .query_row(
            "SELECT entity_key, remote_event_id, remote_event_type, remote_payload_json, remote_installation_id
             FROM sync_conflicts
             WHERE id = ?1 AND project_id = ?2 AND status = 'pending'",
            params![conflict_id, project_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| StorageError::NotFound(format!("pending conflict {conflict_id}")))?;
    let (
        entity_key,
        remote_event_id,
        remote_event_type,
        remote_payload_json,
        remote_installation_id,
    ) = conflict;

    let transaction = connection.transaction()?;

    if resolution == "keepRemote" {
        let remote_event = RemoteEvent {
            id: remote_event_id,
            project_id: project_id.to_string(),
            event_type: remote_event_type,
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: remote_installation_id,
            occurred_at: now.clone(),
            payload_json: json_value(&remote_payload_json)?,
        };
        apply_event_projection(&transaction, &remote_event)?;
    }

    let event_id = format!("event_{}", uuid::Uuid::new_v4());

    transaction.execute(
        "UPDATE sync_conflicts
         SET status = 'resolved', resolution = ?1, resolved_at = ?2, resolution_event_id = ?3
         WHERE id = ?4",
        params![resolution, now, event_id, conflict_id],
    )?;

    transaction.execute(
        "INSERT INTO domain_events
          (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json)
         VALUES (?1, 'conflict.resolved', ?2, 'user_creator', 'install_local', ?3, ?4)",
        params![
            event_id,
            project_id,
            now,
            json_string(json!({
                "conflictId": conflict_id,
                "entityKey": entity_key,
                "resolution": resolution
            }))?
        ],
    )?;

    transaction.commit()?;

    Ok(ResolveSyncConflictSummary {
        status: "resolved".to_string(),
        conflict_id: conflict_id.to_string(),
        resolution: resolution.to_string(),
        event_id,
    })
}

fn ensure_installation_exists(
    transaction: &rusqlite::Transaction<'_>,
    installation_id: &str,
    now: &str,
) -> StorageResult<()> {
    transaction.execute(
        "INSERT INTO installations (id, label, created_at, last_seen_at)
         VALUES (?1, ?1, ?2, ?2)
         ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at",
        params![installation_id, now],
    )?;
    Ok(())
}

/// Read-model projectors, one per known `event_type`. Returns whether a
/// projector ran (used for the "applied" vs. "recorded only" counts in
/// `ApplyRemoteEventsSummary`) — an unrecognized event type is not an
/// error, it just has no read-model effect yet.
///
/// Covers the participant lifecycle (registered/renamed/status changed/
/// archived/deleted/CSV-import-rolled-back), match results, platform
/// identity linking, leaderboard settings, chat-queue joins/leaves, and
/// official draw completion. Every other event type this app emits
/// (automation rules, game-name normalization settings, asset links,
/// ...) still gets recorded faithfully in `domain_events` by the caller
/// above, but does not yet update a read-model table when it arrives
/// from a remote installation.
/// Extending coverage means adding one arm here per event type plus its
/// own projector function, following the same pattern as
/// `apply_participant_registered` below. None of these projectors detect
/// conflicts with concurrent local edits (see `docs/roadmap.md` Stage C) —
/// a remote event always wins over whatever is locally present.
fn apply_event_projection(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<bool> {
    match event.event_type.as_str() {
        "participant.registered" => {
            apply_participant_registered(transaction, event)?;
            Ok(true)
        }
        "participant.status.changed" | "participant.archived_for_deletion" => {
            apply_participant_status_changed(transaction, event)?;
            Ok(true)
        }
        "participant.display_name.changed" => {
            apply_participant_display_name_changed(transaction, event)?;
            Ok(true)
        }
        "participant.deleted" => {
            apply_participant_deleted(transaction, event)?;
            Ok(true)
        }
        "match.result.recorded" => {
            apply_match_result_recorded(transaction, event)?;
            Ok(true)
        }
        "identity.linked" => apply_identity_linked(transaction, event),
        "configuration.changed" => apply_configuration_changed(transaction, event),
        "participation.joined" => apply_participation_joined(transaction, event),
        "participation.left" => apply_participation_left(transaction, event),
        "draw.completed" => {
            apply_draw_completed(transaction, event)?;
            Ok(true)
        }
        "participant.csv_import.rolled_back" => {
            apply_csv_import_rolled_back(transaction, event)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// `draw.completed`'s payload already carries everything
/// `record_official_draw` itself writes to `snapshots` — this just
/// replays the same `INSERT`, wrapping `audit` in the identical
/// `{"eventId", "audit"}` shape `official_draw_audit_summary_from_parts`
/// expects, so a remote official draw shows up in `list_official_draw_audits`
/// the same way a local one does. No participant-ordering dependency like
/// `identity.linked`/`participation.joined` have: `snapshots` only
/// foreign-keys to `projects`/`seasons`/`installations`, all of which
/// either already exist (project) or are handled the same way every other
/// projector already relies on (`installations`, via
/// `ensure_installation_exists` in the caller).
fn apply_draw_completed(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let snapshot_id = json_string_field(&event.payload_json, "snapshotId").ok_or_else(|| {
        StorageError::InvalidExport("draw.completed event is missing snapshotId".to_string())
    })?;
    let audit = event.payload_json.get("audit").cloned().ok_or_else(|| {
        StorageError::InvalidExport("draw.completed event is missing audit".to_string())
    })?;

    transaction.execute(
        "INSERT OR IGNORE INTO snapshots
          (id, project_id, season_id, reason, payload_json, created_at, actor_id, installation_id)
         VALUES (?1, ?2, ?3, 'draw.official', ?4, ?5, ?6, ?7)",
        params![
            snapshot_id,
            event.project_id,
            event.season_id,
            json_string(json!({ "eventId": event.id, "audit": audit }))?,
            event.occurred_at,
            event.actor_id,
            event.installation_id
        ],
    )?;

    Ok(())
}

/// Neither `participation.joined` nor `participation.left`'s payload
/// carries a stable `queueEntryId` (the local command never needed one —
/// it looks the row up by `(queue_id, participant_id)` instead). For
/// `joined`, a row still has to be created with *some* id, so one is
/// synthesized from the event id (`queue_entry_remote_<event id>`),
/// making `INSERT OR IGNORE` idempotent across replays the same way the
/// other projectors are. For `left`, no synthesized id is needed at all —
/// it looks up the currently-active entry for `(queue_id,
/// participant_id)` exactly like the local command's own
/// `find_active_queue_entry_summary` does, and updates that.
///
/// Both skip (return `Ok(false)`) rather than error when their
/// dependency isn't present yet: `joined` requires the participant to
/// already exist locally (same page-boundary caveat as
/// `apply_identity_linked`), and `left` requires a matching active entry
/// to exist (e.g. its `joined` event hasn't been applied here yet, or it
/// was already left). Neither is retried automatically once the cursor
/// moves past it.
///
/// Not handled: two installations can each independently open their own
/// queue for the same season (`find_or_create_open_participation_queue`
/// generates a fresh id when no open queue exists locally), so a synced
/// project can end up with more than one "open" queue instead of the two
/// installations converging on one. That's the same class of gap as
/// every other projector here — no conflict detection exists yet (see
/// `docs/roadmap.md` Stage C) — not something new introduced by queue
/// projection specifically.
fn ensure_participation_queue_exists(
    transaction: &rusqlite::Transaction<'_>,
    queue_id: &str,
    project_id: &str,
    season_id: &str,
    now: &str,
) -> StorageResult<()> {
    transaction.execute(
        "INSERT OR IGNORE INTO participation_queues
          (id, project_id, season_id, label, state, snapshot_json, opened_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'File chat', 'open', NULL, ?4, ?4, ?4)",
        params![queue_id, project_id, season_id, now],
    )?;
    Ok(())
}

fn apply_participation_joined(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<bool> {
    let participant_id =
        json_string_field(&event.payload_json, "participantId").ok_or_else(|| {
            StorageError::InvalidExport(
                "participation.joined event is missing participantId".to_string(),
            )
        })?;
    let queue_id = json_string_field(&event.payload_json, "queueId").ok_or_else(|| {
        StorageError::InvalidExport("participation.joined event is missing queueId".to_string())
    })?;
    let season_id = event.season_id.clone().ok_or_else(|| {
        StorageError::InvalidExport("participation.joined event is missing a season id".to_string())
    })?;

    let participant_exists = transaction
        .query_row(
            "SELECT 1 FROM participants WHERE id = ?1 AND project_id = ?2",
            params![participant_id, event.project_id],
            |_row| Ok(()),
        )
        .optional()?
        .is_some();
    if !participant_exists {
        return Ok(false);
    }

    ensure_participation_queue_exists(
        transaction,
        &queue_id,
        &event.project_id,
        &season_id,
        &event.occurred_at,
    )?;

    let queue_entry_id = format!("queue_entry_remote_{}", event.id);
    let platform =
        json_string_field(&event.payload_json, "platform").unwrap_or_else(|| "remote".to_string());

    transaction.execute(
        "INSERT OR IGNORE INTO queue_entries
          (id, queue_id, participant_id, state, joined_at, source)
         VALUES (?1, ?2, ?3, 'active', ?4, ?5)",
        params![
            queue_entry_id,
            queue_id,
            participant_id,
            event.occurred_at,
            format!("chat.{platform}")
        ],
    )?;

    Ok(true)
}

fn apply_participation_left(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<bool> {
    let participant_id =
        json_string_field(&event.payload_json, "participantId").ok_or_else(|| {
            StorageError::InvalidExport(
                "participation.left event is missing participantId".to_string(),
            )
        })?;
    let queue_id = json_string_field(&event.payload_json, "queueId").ok_or_else(|| {
        StorageError::InvalidExport("participation.left event is missing queueId".to_string())
    })?;

    let active_entry_id: Option<String> = transaction
        .query_row(
            "SELECT id FROM queue_entries WHERE queue_id = ?1 AND participant_id = ?2 AND left_at IS NULL",
            params![queue_id, participant_id],
            |row| row.get(0),
        )
        .optional()?;

    let Some(entry_id) = active_entry_id else {
        return Ok(false);
    };

    transaction.execute(
        "UPDATE queue_entries SET state = 'left', left_at = ?1 WHERE id = ?2",
        params![event.occurred_at, entry_id],
    )?;

    Ok(true)
}

/// `configuration.changed` covers more than one setting, disambiguated by
/// its `scope` field. `leaderboard` and `featureManifest` are pure
/// config writes, no other table depends on either. `gameNameNormalization`
/// also reindexes every local participant's `normalized_game_name` (see
/// `apply_normalization_settings_changed`) -- the settings write alone
/// would leave existing participants matched under the old rules while
/// new registrations used the new ones. Any other scope value (present
/// or future) is left recorded-only rather than guessed at.
fn apply_configuration_changed(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<bool> {
    match json_string_field(&event.payload_json, "scope").as_deref() {
        Some("leaderboard") => {
            apply_leaderboard_settings_changed(transaction, event)?;
            Ok(true)
        }
        Some("gameNameNormalization") => apply_normalization_settings_changed(transaction, event),
        Some("featureManifest") => {
            apply_feature_manifest_changed(transaction, event)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn apply_leaderboard_settings_changed(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let next = event.payload_json.get("next").cloned().ok_or_else(|| {
        StorageError::InvalidExport(
            "configuration.changed(leaderboard) event is missing next".to_string(),
        )
    })?;
    let settings: LeaderboardSettings = serde_json::from_value(next)?;
    let settings = validate_leaderboard_settings(settings)?;

    let configuration_json: String = transaction.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![event.project_id],
        |row| row.get(0),
    )?;
    let mut configuration = json_value(&configuration_json)?;
    if !configuration.is_object() {
        configuration = json!({});
    }
    let configuration_object = configuration.as_object_mut().ok_or_else(|| {
        StorageError::InvalidInput("project configuration must be an object".to_string())
    })?;
    configuration_object.insert("leaderboard".to_string(), serde_json::to_value(&settings)?);

    transaction.execute(
        "UPDATE projects SET configuration_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![
            json_string(configuration)?,
            event.occurred_at,
            event.project_id
        ],
    )?;

    Ok(())
}

/// A shared Feature Manifest is exactly what "Projet partagé" (see
/// `docs/ux-corrective-roadmap.md` §21) means for what's enabled --
/// organizers co-running a project should see the same capabilities, so
/// this projects like `leaderboard`, not like the per-installation-only
/// settings this file has none of yet.
fn apply_feature_manifest_changed(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let next = event.payload_json.get("next").cloned().ok_or_else(|| {
        StorageError::InvalidExport(
            "configuration.changed(featureManifest) event is missing next".to_string(),
        )
    })?;
    let manifest: ProjectFeatureManifest = serde_json::from_value(next)?;
    let manifest = validate_feature_manifest(manifest)?;

    let configuration_json: String = transaction.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![event.project_id],
        |row| row.get(0),
    )?;
    let mut configuration = json_value(&configuration_json)?;
    if !configuration.is_object() {
        configuration = json!({});
    }
    let configuration_object = configuration.as_object_mut().ok_or_else(|| {
        StorageError::InvalidInput("project configuration must be an object".to_string())
    })?;
    configuration_object.insert(
        "featureManifest".to_string(),
        serde_json::to_value(&manifest)?,
    );

    transaction.execute(
        "UPDATE projects SET configuration_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![
            json_string(configuration)?,
            event.occurred_at,
            event.project_id
        ],
    )?;

    Ok(())
}

/// Mirrors `update_project_normalization_settings`'s own two-pass reindex
/// (placeholder pass first so the second pass's `UPDATE`s can't collide on
/// `normalized_game_name`'s unique constraint mid-transaction), but
/// recomputed against *this installation's own* current participant set --
/// the event's `renormalizedParticipantCount` reflects what the sender saw,
/// which can differ from what's here (participants registered or renamed
/// locally after the sender made this change, before it was pulled).
///
/// If the new rules would collide two of this installation's own
/// participants (something the sender had no way to know, since it never
/// saw this participant set), the whole event is left recorded-only
/// (`Ok(false)`) rather than applying just the settings half: writing the
/// new rules without reindexing existing participants to match would
/// immediately desync new registrations (indexed under the new rules)
/// from every existing one (still indexed under the old rules). A
/// concurrent *local* change to the same scope is a separate, already-
/// handled case -- `conflict_entity_key` queues it as a sync conflict
/// before this function ever runs.
fn apply_normalization_settings_changed(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<bool> {
    let next = event.payload_json.get("next").cloned().ok_or_else(|| {
        StorageError::InvalidExport(
            "configuration.changed(gameNameNormalization) event is missing next".to_string(),
        )
    })?;
    let settings: GameNameNormalizationSettings = serde_json::from_value(next)?;
    let settings = validate_game_name_normalization_settings(settings)?;

    let participants = query_participant_summaries(transaction, &event.project_id)?;
    let normalized_names = participant_normalized_names_for_settings(&participants, &settings)?;
    let conflicts = normalization_conflicts(&participants, &normalized_names);

    if !conflicts.is_empty() {
        return Ok(false);
    }

    for participant in &participants {
        transaction.execute(
            "UPDATE participants SET normalized_game_name = ?1 WHERE id = ?2 AND project_id = ?3",
            params![
                format!("__poolaupot_reindex_{}", participant.id),
                participant.id,
                event.project_id
            ],
        )?;
    }
    for participant in &participants {
        let next_normalized_name = normalized_names.get(&participant.id).ok_or_else(|| {
            StorageError::NotFound(format!("normalized name for {}", participant.id))
        })?;
        transaction.execute(
            "UPDATE participants SET normalized_game_name = ?1, updated_at = ?2 WHERE id = ?3 AND project_id = ?4",
            params![
                next_normalized_name,
                event.occurred_at,
                participant.id,
                event.project_id
            ],
        )?;
    }

    let configuration_json: String = transaction.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![event.project_id],
        |row| row.get(0),
    )?;
    let mut configuration = json_value(&configuration_json)?;
    if !configuration.is_object() {
        configuration = json!({});
    }
    let configuration_object = configuration.as_object_mut().ok_or_else(|| {
        StorageError::InvalidInput("project configuration must be an object".to_string())
    })?;
    configuration_object.insert(
        "gameNameNormalization".to_string(),
        serde_json::to_value(&settings)?,
    );

    transaction.execute(
        "UPDATE projects SET configuration_json = ?1, updated_at = ?2 WHERE id = ?3",
        params![
            json_string(configuration)?,
            event.occurred_at,
            event.project_id
        ],
    )?;

    Ok(true)
}

fn apply_participant_registered(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let participant_id =
        json_string_field(&event.payload_json, "participantId").ok_or_else(|| {
            StorageError::InvalidExport(
                "participant.registered event is missing participantId".to_string(),
            )
        })?;
    let display_name = json_string_field(&event.payload_json, "displayName").ok_or_else(|| {
        StorageError::InvalidExport(
            "participant.registered event is missing displayName".to_string(),
        )
    })?;
    let normalized_game_name = json_string_field(&event.payload_json, "normalizedGameName")
        .ok_or_else(|| {
            StorageError::InvalidExport(
                "participant.registered event is missing normalizedGameName".to_string(),
            )
        })?;

    transaction.execute(
        "INSERT OR IGNORE INTO participants
          (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
        params![
            participant_id,
            event.project_id,
            display_name,
            normalized_game_name,
            event.occurred_at
        ],
    )?;

    Ok(())
}

/// Shared by `participant.status.changed` and `participant.archived_for_deletion`
/// — both carry a `nextStatus` field and mean the same thing to the read
/// model. A no-op if the participant does not exist locally yet (e.g. its
/// `participant.registered` event has not been pulled/applied yet).
fn apply_participant_status_changed(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let participant_id =
        json_string_field(&event.payload_json, "participantId").ok_or_else(|| {
            StorageError::InvalidExport(format!(
                "{} event is missing participantId",
                event.event_type
            ))
        })?;
    let next_status = json_string_field(&event.payload_json, "nextStatus").ok_or_else(|| {
        StorageError::InvalidExport(format!("{} event is missing nextStatus", event.event_type))
    })?;

    transaction.execute(
        "UPDATE participants SET status = ?1, updated_at = ?2 WHERE id = ?3 AND project_id = ?4",
        params![
            next_status,
            event.occurred_at,
            participant_id,
            event.project_id
        ],
    )?;

    Ok(())
}

fn apply_participant_display_name_changed(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let participant_id =
        json_string_field(&event.payload_json, "participantId").ok_or_else(|| {
            StorageError::InvalidExport(
                "participant.display_name.changed event is missing participantId".to_string(),
            )
        })?;
    let next_display_name =
        json_string_field(&event.payload_json, "nextDisplayName").ok_or_else(|| {
            StorageError::InvalidExport(
                "participant.display_name.changed event is missing nextDisplayName".to_string(),
            )
        })?;
    let next_normalized_game_name =
        json_string_field(&event.payload_json, "nextNormalizedGameName").ok_or_else(|| {
            StorageError::InvalidExport(
                "participant.display_name.changed event is missing nextNormalizedGameName"
                    .to_string(),
            )
        })?;

    transaction.execute(
        "UPDATE participants
         SET display_name = ?1, normalized_game_name = ?2, updated_at = ?3
         WHERE id = ?4 AND project_id = ?5",
        params![
            next_display_name,
            next_normalized_game_name,
            event.occurred_at,
            participant_id,
            event.project_id
        ],
    )?;

    Ok(())
}

/// Mirrors `delete_or_archive_participant`'s local behavior: a participant
/// with related local activity (matches, queue entries, audit trail, ...)
/// is archived instead of hard-deleted, so a remote deletion can never
/// orphan rows this installation already has and the origin installation
/// didn't know about.
fn apply_participant_deleted(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let participant_id =
        json_string_field(&event.payload_json, "participantId").ok_or_else(|| {
            StorageError::InvalidExport(
                "participant.deleted event is missing participantId".to_string(),
            )
        })?;

    delete_or_archive_remote_participant(
        transaction,
        &participant_id,
        &event.project_id,
        &event.occurred_at,
    )
}

/// Shared by `apply_participant_deleted` and
/// `apply_csv_import_rolled_back`: archives instead of hard-deleting
/// whenever this installation's own local data (matches, queue entries,
/// audit trail, ...) has activity for the participant the origin
/// installation never knew about — see `apply_participant_deleted`'s
/// original doc comment for why a literal delete would be unsafe.
fn delete_or_archive_remote_participant(
    transaction: &rusqlite::Transaction<'_>,
    participant_id: &str,
    project_id: &str,
    occurred_at: &str,
) -> StorageResult<()> {
    let related_activity_count = participant_related_activity_count(transaction, participant_id)?;
    if related_activity_count > 0 {
        transaction.execute(
            "UPDATE participants SET status = 'archived', updated_at = ?1 WHERE id = ?2 AND project_id = ?3",
            params![occurred_at, participant_id, project_id],
        )?;
    } else {
        transaction.execute(
            "DELETE FROM participants WHERE id = ?1 AND project_id = ?2",
            params![participant_id, project_id],
        )?;
    }

    Ok(())
}

fn apply_csv_import_rolled_back(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let participant_ids = event
        .payload_json
        .get("participantIds")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            StorageError::InvalidExport(
                "participant.csv_import.rolled_back event is missing participantIds".to_string(),
            )
        })?;

    for participant_id in participant_ids {
        let Some(participant_id) = participant_id.as_str() else {
            continue;
        };
        delete_or_archive_remote_participant(
            transaction,
            participant_id,
            &event.project_id,
            &event.occurred_at,
        )?;
    }

    Ok(())
}

fn apply_match_result_recorded(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<()> {
    let match_id = json_string_field(&event.payload_json, "matchId").ok_or_else(|| {
        StorageError::InvalidExport("match.result.recorded event is missing matchId".to_string())
    })?;
    let status = json_string_field(&event.payload_json, "status").ok_or_else(|| {
        StorageError::InvalidExport("match.result.recorded event is missing status".to_string())
    })?;
    let result_type = json_string_field(&event.payload_json, "resultType").ok_or_else(|| {
        StorageError::InvalidExport("match.result.recorded event is missing resultType".to_string())
    })?;
    let winner_id = optional_json_string_field(&event.payload_json, "winnerId");
    let forfeit_participant_id =
        optional_json_string_field(&event.payload_json, "forfeitParticipantId");

    transaction.execute(
        "UPDATE matches
         SET winner_id = ?1, status = ?2, result_type = ?3, forfeit_participant_id = ?4, updated_at = ?5
         WHERE id = ?6 AND project_id = ?7",
        params![
            winner_id,
            status,
            result_type,
            forfeit_participant_id,
            event.occurred_at,
            match_id,
            event.project_id
        ],
    )?;

    Ok(())
}

/// Unlike the other projectors, this one can legitimately have nothing to
/// do yet: `platform_identities.participant_id` foreign-keys to
/// `participants`, and while a single local transaction always writes
/// `participant.registered` before `identity.linked` (see
/// `query_domain_events`'s rowid tiebreaker, which keeps that order
/// intact through push), a pull page boundary (`events_since`'s 500-event
/// limit) could in principle still split the two across two separate
/// pulls. Rather than let a missing participant row abort the whole
/// batch, this returns `Ok(false)` (recorded, not applied) and moves on —
/// a real, documented gap rather than a silently "handled" one, since the
/// cursor advances past this event regardless and it will not be
/// retried automatically.
fn apply_identity_linked(
    transaction: &rusqlite::Transaction<'_>,
    event: &RemoteEvent,
) -> StorageResult<bool> {
    let identity_id = json_string_field(&event.payload_json, "identityId").ok_or_else(|| {
        StorageError::InvalidExport("identity.linked event is missing identityId".to_string())
    })?;
    let participant_id =
        json_string_field(&event.payload_json, "participantId").ok_or_else(|| {
            StorageError::InvalidExport(
                "identity.linked event is missing participantId".to_string(),
            )
        })?;
    let platform = json_string_field(&event.payload_json, "platform").ok_or_else(|| {
        StorageError::InvalidExport("identity.linked event is missing platform".to_string())
    })?;
    let stable_platform_id = json_string_field(&event.payload_json, "stablePlatformId")
        .ok_or_else(|| {
            StorageError::InvalidExport(
                "identity.linked event is missing stablePlatformId".to_string(),
            )
        })?;
    let display_name = json_string_field(&event.payload_json, "displayName").ok_or_else(|| {
        StorageError::InvalidExport("identity.linked event is missing displayName".to_string())
    })?;

    let participant_exists = transaction
        .query_row(
            "SELECT 1 FROM participants WHERE id = ?1 AND project_id = ?2",
            params![participant_id, event.project_id],
            |_row| Ok(()),
        )
        .optional()?
        .is_some();

    if !participant_exists {
        return Ok(false);
    }

    transaction.execute(
        "INSERT OR IGNORE INTO platform_identities
          (id, project_id, participant_id, platform, stable_platform_id, display_name, linked_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            identity_id,
            event.project_id,
            participant_id,
            platform,
            stable_platform_id,
            display_name,
            event.occurred_at
        ],
    )?;

    Ok(true)
}

pub fn get_sync_cursor(path: &Path, project_id: &str) -> StorageResult<Option<String>> {
    let connection = open_initialized_connection(path)?;
    Ok(connection
        .query_row(
            "SELECT last_pulled_event_id FROM sync_cursors WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .optional()?)
}

fn query_snapshots(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<Vec<SnapshotRecord>> {
    let mut statement = connection.prepare(
        "
        SELECT id, project_id, season_id, reason, payload_json, created_at, actor_id, installation_id
        FROM snapshots
        WHERE project_id = ?1
        ORDER BY created_at ASC
        ",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        let payload_json: String = row.get(4)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, String>(3)?,
            payload_json,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
        ))
    })?;

    let mut records = Vec::new();
    for row in rows {
        let (
            id,
            project_id,
            season_id,
            reason,
            payload_json,
            created_at,
            actor_id,
            installation_id,
        ) = row?;
        records.push(SnapshotRecord {
            id,
            project_id,
            season_id,
            reason,
            payload: json_value(&payload_json)?,
            created_at,
            actor_id,
            installation_id,
        });
    }
    Ok(records)
}

fn query_official_draw_audit(
    connection: &Connection,
    project_id: &str,
    snapshot_id: &str,
) -> StorageResult<Option<OfficialDrawAuditSummary>> {
    let row = connection
        .query_row(
            "
            SELECT id, project_id, season_id, payload_json, created_at, actor_id, installation_id
            FROM snapshots
            WHERE project_id = ?1
              AND id = ?2
              AND reason = 'draw.official'
            LIMIT 1
            ",
            params![project_id, snapshot_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?;

    row.map(
        |(
            snapshot_id,
            project_id,
            season_id,
            payload_json,
            created_at,
            actor_id,
            installation_id,
        )| {
            official_draw_audit_summary_from_parts(
                snapshot_id,
                project_id,
                season_id,
                payload_json,
                created_at,
                actor_id,
                installation_id,
            )
        },
    )
    .transpose()
}

fn official_draw_audit_summary_from_parts(
    snapshot_id: String,
    project_id: String,
    season_id: Option<String>,
    payload_json: String,
    created_at: String,
    actor_id: String,
    installation_id: String,
) -> StorageResult<OfficialDrawAuditSummary> {
    let payload = json_value(&payload_json)?;
    let event_id = payload
        .get("eventId")
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned);
    let audit = payload
        .get("audit")
        .cloned()
        .unwrap_or_else(|| serde_json::Value::Object(Default::default()));
    let selected_participant_ids = selected_participant_ids_from_audit(&audit);
    let selected_count = selected_participant_ids.len();
    let seed = audit
        .get("seed")
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned);

    Ok(OfficialDrawAuditSummary {
        snapshot_id,
        event_id,
        project_id,
        season_id,
        created_at,
        actor_id,
        installation_id,
        seed,
        selected_count,
        selected_participant_ids,
        audit,
    })
}

fn collect_mapped_rows<T>(
    rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>>,
) -> StorageResult<Vec<T>> {
    let mut records = Vec::new();
    for row in rows {
        records.push(row?);
    }
    Ok(records)
}

fn count_rows(connection: &Connection, table: &str) -> StorageResult<i64> {
    let query = format!("SELECT COUNT(*) FROM {table}");
    Ok(connection.query_row(&query, [], |row| row.get(0))?)
}

fn json_string(value: serde_json::Value) -> StorageResult<String> {
    Ok(serde_json::to_string(&value)?)
}

fn optional_json_string(value: &Option<serde_json::Value>) -> StorageResult<Option<String>> {
    value.clone().map(json_string).transpose()
}

fn json_value(value: &str) -> StorageResult<serde_json::Value> {
    Ok(serde_json::from_str(value)?)
}

fn json_string_field(value: &serde_json::Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned)
}

fn optional_json_string_field(value: &serde_json::Value, field: &str) -> Option<String> {
    value.get(field).and_then(|item| {
        if item.is_null() {
            None
        } else {
            item.as_str().map(ToOwned::to_owned)
        }
    })
}

fn selected_participant_ids_from_audit(audit: &serde_json::Value) -> Vec<String> {
    audit
        .get("selectedParticipantIds")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn optional_json_value(value: Option<String>) -> StorageResult<Option<serde_json::Value>> {
    value.map(|item| json_value(&item)).transpose()
}

fn current_timestamp(connection: &Connection) -> StorageResult<String> {
    Ok(
        connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
            row.get(0)
        })?,
    )
}

fn has_unsafe_csv_prefix(value: &str) -> bool {
    matches!(
        value.chars().next(),
        Some('=' | '+' | '-' | '@' | '\t' | '\r')
    )
}

fn sanitize_file_name(value: &str) -> String {
    let sanitized: String = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .collect();

    sanitized.trim_matches('-').to_string()
}

fn default_game_name_normalization_settings() -> GameNameNormalizationSettings {
    GameNameNormalizationSettings {
        case_sensitive: false,
        trim_whitespace: true,
        unicode: "NFKC".to_string(),
        ignored_separators: Vec::new(),
    }
}

fn default_leaderboard_settings() -> LeaderboardSettings {
    LeaderboardSettings {
        tie_breakers: vec![
            "points".to_string(),
            "wins".to_string(),
            "winRate".to_string(),
            "played".to_string(),
            "name".to_string(),
        ],
    }
}

/// Deliberately permissive: until the conditional navigation this
/// manifest is meant to drive (`docs/ux-corrective-roadmap.md` UX-R4) is
/// actually built, a restrictive default would hide capabilities the UI
/// doesn't yet know how to hide safely. This is also exactly the
/// fallback a pre-refonte project (with no manifest row of its own)
/// reads today -- matching its current de facto behavior of showing
/// everything, rather than surprising it with a newly-hidden feature. A
/// project created deliberately through the future wizard gets a
/// narrower manifest written explicitly; this default only ever applies
/// before that.
fn default_feature_manifest() -> ProjectFeatureManifest {
    ProjectFeatureManifest {
        schema_version: 1,
        configured_at: None,
        seasons: true,
        public_leaderboard: true,
        registration: RegistrationFeatures {
            manual: true,
            csv: true,
            twitch: true,
            youtube: true,
        },
        queue: true,
        draw: DrawFeatures {
            weighted: true,
            weighted_structured: true,
            bracket: true,
            swiss: true,
            round_robin: true,
            double_round_robin: true,
            single_elimination: true,
            double_elimination: true,
            pools: true,
            seeding: true,
            teams: true,
            draft: true,
        },
        allow_draw_system_switch: true,
        secondary_draws: true,
        chained_draws: true,
        dice: true,
        obs: true,
        chat_automation: true,
        external_automation: ExternalAutomationFeatures {
            streamer_bot: true,
            mix_it_up: true,
        },
        synchronization: true,
    }
}

fn project_normalization_settings(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<GameNameNormalizationSettings> {
    let configuration_json: String = connection.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let configuration = json_value(&configuration_json)?;
    normalization_settings_from_configuration(&configuration)
}

fn project_leaderboard_settings(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<LeaderboardSettings> {
    let configuration_json: String = connection.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let configuration = json_value(&configuration_json)?;
    leaderboard_settings_from_configuration(&configuration)
}

fn project_feature_manifest(
    connection: &Connection,
    project_id: &str,
) -> StorageResult<ProjectFeatureManifest> {
    let configuration_json: String = connection.query_row(
        "SELECT configuration_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let configuration = json_value(&configuration_json)?;
    feature_manifest_from_configuration(&configuration)
}

fn normalization_settings_from_configuration(
    configuration: &serde_json::Value,
) -> StorageResult<GameNameNormalizationSettings> {
    let Some(value) = configuration.get("gameNameNormalization") else {
        return Ok(default_game_name_normalization_settings());
    };

    let settings: GameNameNormalizationSettings = serde_json::from_value(value.clone())?;
    validate_game_name_normalization_settings(settings)
}

fn leaderboard_settings_from_configuration(
    configuration: &serde_json::Value,
) -> StorageResult<LeaderboardSettings> {
    let Some(value) = configuration.get("leaderboard") else {
        return Ok(default_leaderboard_settings());
    };

    let settings: LeaderboardSettings = serde_json::from_value(value.clone())?;
    validate_leaderboard_settings(settings)
}

fn feature_manifest_from_configuration(
    configuration: &serde_json::Value,
) -> StorageResult<ProjectFeatureManifest> {
    let Some(value) = configuration.get("featureManifest") else {
        return Ok(default_feature_manifest());
    };

    let manifest: ProjectFeatureManifest = serde_json::from_value(value.clone())?;
    validate_feature_manifest(manifest)
}

/// Unlike `validate_leaderboard_settings`/`validate_game_name_normalization_settings`,
/// there's little to reject here -- every field is a plain bool (or a
/// struct of bools), which has no invalid state. This exists mainly to
/// pin `schema_version` and keep the same shape as every other
/// `configuration.changed` scope in this file, so a future field that
/// does need validation (or a schema migration) has an established place
/// to add it.
fn validate_feature_manifest(
    manifest: ProjectFeatureManifest,
) -> StorageResult<ProjectFeatureManifest> {
    Ok(ProjectFeatureManifest {
        schema_version: 1,
        ..manifest
    })
}

fn validate_game_name_normalization_settings(
    settings: GameNameNormalizationSettings,
) -> StorageResult<GameNameNormalizationSettings> {
    let unicode = match settings.unicode.as_str() {
        "none" | "NFC" | "NFD" | "NFKC" | "NFKD" => settings.unicode,
        _ => {
            return Err(StorageError::InvalidInput(format!(
                "unknown unicode normalization {}",
                settings.unicode
            )));
        }
    };

    let mut ignored_separators = Vec::new();
    for separator in settings.ignored_separators {
        let separator = separator.trim().to_string();
        if separator.is_empty() {
            continue;
        }

        if separator.chars().count() > 8 {
            return Err(StorageError::InvalidInput(
                "ignored separators must be 8 characters or fewer".to_string(),
            ));
        }

        if !ignored_separators.contains(&separator) {
            ignored_separators.push(separator);
        }
    }

    if ignored_separators.len() > 16 {
        return Err(StorageError::InvalidInput(
            "ignored separator list cannot exceed 16 items".to_string(),
        ));
    }

    Ok(GameNameNormalizationSettings {
        case_sensitive: settings.case_sensitive,
        trim_whitespace: settings.trim_whitespace,
        unicode,
        ignored_separators,
    })
}

fn validate_leaderboard_settings(
    settings: LeaderboardSettings,
) -> StorageResult<LeaderboardSettings> {
    let mut tie_breakers = Vec::new();

    for tie_breaker in settings.tie_breakers {
        let normalized = validate_leaderboard_tie_breaker(&tie_breaker)?;
        if !tie_breakers.contains(&normalized) {
            tie_breakers.push(normalized);
        }
    }

    if tie_breakers.is_empty() {
        tie_breakers = default_leaderboard_settings().tie_breakers;
    }

    for tie_breaker in default_leaderboard_settings().tie_breakers {
        if !tie_breakers.contains(&tie_breaker) {
            tie_breakers.push(tie_breaker);
        }
    }

    if tie_breakers.len() > 8 {
        return Err(StorageError::InvalidInput(
            "leaderboard tie-breaker list cannot exceed 8 items".to_string(),
        ));
    }

    Ok(LeaderboardSettings { tie_breakers })
}

fn validate_leaderboard_tie_breaker(value: &str) -> StorageResult<String> {
    match value.trim() {
        "points" => Ok("points".to_string()),
        "wins" => Ok("wins".to_string()),
        "winRate" | "winrate" | "win_rate" => Ok("winRate".to_string()),
        "played" => Ok("played".to_string()),
        "draws" => Ok("draws".to_string()),
        "losses" => Ok("losses".to_string()),
        "name" => Ok("name".to_string()),
        other => Err(StorageError::InvalidInput(format!(
            "unknown leaderboard tie-breaker {other}"
        ))),
    }
}

impl From<&AutomationRuleRecord> for AutomationRuleConfig {
    fn from(record: &AutomationRuleRecord) -> Self {
        Self {
            id: record.id.clone(),
            label: record.label.clone(),
            enabled: record.enabled,
            trigger: record.trigger.clone(),
            actions: record.actions.clone(),
        }
    }
}

fn project_automation_rules_summary(
    project_id: &str,
    rules: Vec<AutomationRuleConfig>,
    updated_at: Option<String>,
) -> ProjectAutomationRulesSummary {
    ProjectAutomationRulesSummary {
        project_id: project_id.to_string(),
        rule_count: rules.len(),
        enabled_count: automation_enabled_count(&rules),
        updated_at,
        rules,
    }
}

fn automation_configs_from_records(records: &[AutomationRuleRecord]) -> Vec<AutomationRuleConfig> {
    records.iter().map(AutomationRuleConfig::from).collect()
}

fn latest_automation_rule_update(records: &[AutomationRuleRecord]) -> Option<String> {
    records.iter().map(|record| record.updated_at.clone()).max()
}

fn automation_enabled_count(rules: &[AutomationRuleConfig]) -> usize {
    rules.iter().filter(|rule| rule.enabled).count()
}

fn validate_automation_rule_configs(
    rules: Vec<AutomationRuleConfig>,
) -> StorageResult<Vec<AutomationRuleConfig>> {
    if rules.len() > 64 {
        return Err(StorageError::InvalidInput(
            "automation rule list cannot exceed 64 items".to_string(),
        ));
    }

    let mut rule_ids = BTreeSet::new();
    let mut normalized_rules = Vec::new();

    for rule in rules {
        let id = validate_automation_identifier(&rule.id, "automation rule id")?;
        let label = rule.label.trim().to_string();
        if label.is_empty() {
            return Err(StorageError::InvalidInput(
                "automation rule label is required".to_string(),
            ));
        }
        if label.chars().count() > 100 {
            return Err(StorageError::InvalidInput(
                "automation rule label cannot exceed 100 characters".to_string(),
            ));
        }
        if !rule_ids.insert(id.clone()) {
            return Err(StorageError::InvalidInput(format!(
                "duplicate automation rule id {id}"
            )));
        }

        if rule.actions.len() > 32 {
            return Err(StorageError::InvalidInput(format!(
                "automation rule {id} cannot exceed 32 actions"
            )));
        }

        let trigger = validate_automation_trigger(&rule.trigger)?;
        let mut action_ids = BTreeSet::new();
        let mut actions = Vec::new();

        for action in rule.actions {
            let action = validate_automation_action_value(action)?;
            let action_id = json_string_field(&action, "id").ok_or_else(|| {
                StorageError::InvalidInput(format!(
                    "automation rule {id} contains an action without an id"
                ))
            })?;

            if !action_ids.insert(action_id.clone()) {
                return Err(StorageError::InvalidInput(format!(
                    "duplicate automation action id {action_id} in rule {id}"
                )));
            }

            actions.push(action);
        }

        normalized_rules.push(AutomationRuleConfig {
            id,
            label,
            enabled: rule.enabled,
            trigger,
            actions,
        });
    }

    Ok(normalized_rules)
}

fn validate_automation_trigger(trigger: &str) -> StorageResult<String> {
    match trigger.trim() {
        "manual" => Ok("manual".to_string()),
        "participation.joined" => Ok("participation.joined".to_string()),
        "draw.completed" => Ok("draw.completed".to_string()),
        "match.result.recorded" => Ok("match.result.recorded".to_string()),
        other => Err(StorageError::InvalidInput(format!(
            "unknown automation trigger {other}"
        ))),
    }
}

fn validate_automation_action_value(action: serde_json::Value) -> StorageResult<serde_json::Value> {
    let mut object = match action {
        serde_json::Value::Object(object) => object,
        _ => {
            return Err(StorageError::InvalidInput(
                "automation actions must be objects".to_string(),
            ));
        }
    };

    let id = required_automation_action_string(&mut object, "id", "automation action")?;
    let id = validate_automation_identifier(&id, "automation action id")?;
    object.insert("id".to_string(), serde_json::Value::String(id));

    let kind = required_automation_action_string(&mut object, "kind", "automation action")?;
    let kind = validate_automation_action_kind(&kind)?;
    object.insert("kind".to_string(), serde_json::Value::String(kind.clone()));

    match kind.as_str() {
        "obs.scene.switch" => {
            required_automation_action_string(&mut object, "sceneName", &kind)?;
        }
        "obs.source.show" => {
            required_automation_action_string(&mut object, "sceneName", &kind)?;
            required_automation_action_string(&mut object, "sourceName", &kind)?;
        }
        "media.play" => {
            required_automation_action_string(&mut object, "mediaId", &kind)?;
            let motion = required_automation_action_string(&mut object, "motion", &kind)?;
            match motion.as_str() {
                "none" | "subtle" | "high" => {}
                other => {
                    return Err(StorageError::InvalidInput(format!(
                        "unknown media motion {other}"
                    )));
                }
            }
        }
        "wait" => {
            let duration_ms = object
                .get("durationMs")
                .and_then(serde_json::Value::as_i64)
                .ok_or_else(|| {
                    StorageError::InvalidInput(
                        "wait actions require a numeric durationMs".to_string(),
                    )
                })?;

            if !(0..=600_000).contains(&duration_ms) {
                return Err(StorageError::InvalidInput(
                    "wait duration must be between 0 ms and 10 minutes".to_string(),
                ));
            }

            object.insert("durationMs".to_string(), json!(duration_ms));
        }
        "variable.set" => {
            required_automation_action_string(&mut object, "variableName", &kind)?;
            required_automation_action_string(&mut object, "value", &kind)?;
        }
        "automation.run" => {
            let rule_id = required_automation_action_string(&mut object, "ruleId", &kind)?;
            let rule_id = validate_automation_identifier(&rule_id, "automation target rule id")?;
            object.insert("ruleId".to_string(), serde_json::Value::String(rule_id));
        }
        _ => unreachable!("automation action kind is validated before matching"),
    }

    let value = serde_json::Value::Object(object);
    if automation_json_contains_secret_key(&value) {
        return Err(StorageError::InvalidInput(
            "automation rules cannot contain secret-like fields".to_string(),
        ));
    }

    Ok(value)
}

fn validate_automation_action_kind(kind: &str) -> StorageResult<String> {
    match kind.trim() {
        "obs.scene.switch" => Ok("obs.scene.switch".to_string()),
        "obs.source.show" => Ok("obs.source.show".to_string()),
        "media.play" => Ok("media.play".to_string()),
        "wait" => Ok("wait".to_string()),
        "variable.set" => Ok("variable.set".to_string()),
        "automation.run" => Ok("automation.run".to_string()),
        other => Err(StorageError::InvalidInput(format!(
            "unknown automation action kind {other}"
        ))),
    }
}

fn validate_automation_identifier(value: &str, label: &str) -> StorageResult<String> {
    let value = value.trim();

    if value.is_empty() {
        return Err(StorageError::InvalidInput(format!("{label} is required")));
    }

    if value.chars().count() > 96 {
        return Err(StorageError::InvalidInput(format!(
            "{label} cannot exceed 96 characters"
        )));
    }

    if !value.chars().all(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | ':')
    }) {
        return Err(StorageError::InvalidInput(format!(
            "{label} can only contain letters, numbers, dash, underscore, dot or colon"
        )));
    }

    Ok(value.to_string())
}

fn required_automation_action_string(
    object: &mut serde_json::Map<String, serde_json::Value>,
    field: &str,
    action_kind: &str,
) -> StorageResult<String> {
    let value = object
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            StorageError::InvalidInput(format!("{action_kind} actions require {field}"))
        })?;

    if value.chars().count() > 240 {
        return Err(StorageError::InvalidInput(format!(
            "automation action field {field} cannot exceed 240 characters"
        )));
    }

    let value = value.to_string();
    object.insert(field.to_string(), serde_json::Value::String(value.clone()));
    Ok(value)
}

fn automation_json_contains_secret_key(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(object) => object.iter().any(|(key, child)| {
            automation_key_is_secret(key) || automation_json_contains_secret_key(child)
        }),
        serde_json::Value::Array(items) => items.iter().any(automation_json_contains_secret_key),
        _ => false,
    }
}

fn automation_key_is_secret(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    [
        "token",
        "secret",
        "credential",
        "password",
        "oauth",
        "api_key",
        "apikey",
    ]
    .iter()
    .any(|marker| key.contains(marker))
}

fn normalize_game_name(
    value: &str,
    settings: &GameNameNormalizationSettings,
) -> StorageResult<String> {
    let base = if settings.trim_whitespace {
        value.trim()
    } else {
        value
    };
    let mut normalized = match settings.unicode.as_str() {
        "none" => base.to_string(),
        "NFC" => base.nfc().collect(),
        "NFD" => base.nfd().collect(),
        "NFKC" => base.nfkc().collect(),
        "NFKD" => base.nfkd().collect(),
        _ => {
            return Err(StorageError::InvalidInput(format!(
                "unknown unicode normalization {}",
                settings.unicode
            )));
        }
    };

    if !settings.case_sensitive {
        normalized = normalized.to_lowercase();
    }

    for separator in &settings.ignored_separators {
        normalized = normalized.replace(separator, "");
    }

    if normalized.trim().is_empty() {
        return Err(StorageError::InvalidInput(
            "display name cannot be empty".to_string(),
        ));
    }

    Ok(normalized)
}

fn validate_participant_status(status: &str) -> StorageResult<String> {
    match status {
        "active" | "deregistered" | "banned" | "archived" | "suspended" => Ok(status.to_string()),
        _ => Err(StorageError::InvalidInput(format!(
            "unknown participant status {status}"
        ))),
    }
}

fn validate_identity_platform(platform: &str) -> StorageResult<String> {
    match platform.trim().to_lowercase().as_str() {
        "twitch" => Ok("twitch".to_string()),
        "youtube" => Ok("youtube".to_string()),
        "manual" => Ok("manual".to_string()),
        "csv" => Ok("csv".to_string()),
        _ => Err(StorageError::InvalidInput(format!(
            "unknown identity platform {platform}"
        ))),
    }
}

fn validate_chat_platform(platform: &str) -> StorageResult<String> {
    match platform.trim().to_lowercase().as_str() {
        "twitch" => Ok("twitch".to_string()),
        "youtube" => Ok("youtube".to_string()),
        _ => Err(StorageError::InvalidInput(format!(
            "unknown chat platform {platform}"
        ))),
    }
}

fn validate_chat_command_kind(command_kind: &str) -> StorageResult<String> {
    match command_kind.trim().to_lowercase().as_str() {
        "register" => Ok("register".to_string()),
        "join" => Ok("join".to_string()),
        "leave" => Ok("leave".to_string()),
        _ => Err(StorageError::InvalidInput(format!(
            "unknown chat command {command_kind}"
        ))),
    }
}

fn validate_identity_link_decision(decision: &str) -> StorageResult<String> {
    match decision {
        "approve" | "reject" => Ok(decision.to_string()),
        _ => Err(StorageError::InvalidInput(format!(
            "unknown identity link decision {decision}"
        ))),
    }
}

fn normalize_match_outcome(
    match_summary: &MatchSummary,
    result_type: Option<String>,
    winner_id: Option<String>,
    forfeit_participant_id: Option<String>,
) -> StorageResult<NormalizedMatchOutcome> {
    let winner_id = normalize_optional_id(winner_id);
    let forfeit_participant_id = normalize_optional_id(forfeit_participant_id);
    let result_type = result_type
        .and_then(|value| {
            let trimmed = value.trim().to_ascii_lowercase();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        })
        .unwrap_or_else(|| {
            if winner_id.is_some() {
                "win".to_string()
            } else {
                "pending".to_string()
            }
        });

    match result_type.as_str() {
        "pending" => Ok(NormalizedMatchOutcome {
            result_type,
            status: "pending".to_string(),
            winner_id: None,
            forfeit_participant_id: None,
        }),
        "voided" => Ok(NormalizedMatchOutcome {
            result_type,
            status: "voided".to_string(),
            winner_id: None,
            forfeit_participant_id: None,
        }),
        "draw" => Ok(NormalizedMatchOutcome {
            result_type,
            status: "completed".to_string(),
            winner_id: None,
            forfeit_participant_id: None,
        }),
        "win" => {
            let winner_id = winner_id.ok_or_else(|| {
                StorageError::InvalidInput("winner is required for a win result".to_string())
            })?;
            validate_match_participant_id(match_summary, &winner_id, "winner")?;
            Ok(NormalizedMatchOutcome {
                result_type,
                status: "completed".to_string(),
                winner_id: Some(winner_id),
                forfeit_participant_id: None,
            })
        }
        "forfeit" => {
            let (forfeit_participant_id, winner_id) = match (forfeit_participant_id, winner_id) {
                (Some(forfeit_participant_id), Some(winner_id)) => {
                    (forfeit_participant_id, winner_id)
                }
                (Some(forfeit_participant_id), None) => {
                    validate_match_participant_id(
                        match_summary,
                        &forfeit_participant_id,
                        "forfeit participant",
                    )?;
                    let winner_id =
                        other_match_participant_id(match_summary, &forfeit_participant_id)?;
                    (forfeit_participant_id, winner_id)
                }
                (None, Some(winner_id)) => {
                    validate_match_participant_id(match_summary, &winner_id, "winner")?;
                    let forfeit_participant_id =
                        other_match_participant_id(match_summary, &winner_id)?;
                    (forfeit_participant_id, winner_id)
                }
                (None, None) => {
                    return Err(StorageError::InvalidInput(
                        "forfeit participant or winner is required for a forfeit result"
                            .to_string(),
                    ));
                }
            };

            validate_match_participant_id(match_summary, &winner_id, "winner")?;
            validate_match_participant_id(
                match_summary,
                &forfeit_participant_id,
                "forfeit participant",
            )?;

            if winner_id == forfeit_participant_id {
                return Err(StorageError::InvalidInput(
                    "forfeit winner and forfeiting participant must be different".to_string(),
                ));
            }

            Ok(NormalizedMatchOutcome {
                result_type,
                status: "completed".to_string(),
                winner_id: Some(winner_id),
                forfeit_participant_id: Some(forfeit_participant_id),
            })
        }
        _ => Err(StorageError::InvalidInput(format!(
            "unknown match result type {result_type}"
        ))),
    }
}

fn normalize_optional_id(value: Option<String>) -> Option<String> {
    value.and_then(|item| {
        let trimmed = item.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

fn infer_match_result_type(
    status: &str,
    winner_id: Option<&str>,
    forfeit_participant_id: Option<&str>,
) -> String {
    match (status, winner_id, forfeit_participant_id) {
        ("voided", _, _) => "voided".to_string(),
        ("completed", Some(_), Some(_)) => "forfeit".to_string(),
        ("completed", Some(_), None) => "win".to_string(),
        ("completed", None, None) => "draw".to_string(),
        _ => "pending".to_string(),
    }
}

fn validate_match_participant_id(
    match_summary: &MatchSummary,
    participant_id: &str,
    label: &str,
) -> StorageResult<()> {
    if participant_id == match_summary.participant_a_id
        || participant_id == match_summary.participant_b_id
    {
        return Ok(());
    }

    Err(StorageError::InvalidInput(format!(
        "{label} must be one of match participants"
    )))
}

fn other_match_participant_id(
    match_summary: &MatchSummary,
    participant_id: &str,
) -> StorageResult<String> {
    validate_match_participant_id(match_summary, participant_id, "participant")?;

    if participant_id == match_summary.participant_a_id {
        Ok(match_summary.participant_b_id.clone())
    } else {
        Ok(match_summary.participant_a_id.clone())
    }
}

fn default_match_result_type() -> String {
    "pending".to_string()
}

fn normalized_match_record_result_type(match_record: &MatchRecord) -> String {
    let result_type = match_record.result_type.trim().to_ascii_lowercase();

    if result_type == "pending" {
        match (
            match_record.status.as_str(),
            match_record.winner_id.as_ref(),
        ) {
            ("completed", Some(_)) => "win".to_string(),
            ("completed", None) => "draw".to_string(),
            ("voided", _) => "voided".to_string(),
            _ => result_type,
        }
    } else {
        result_type
    }
}

fn safe_export_path(export_dir: &Path, file_name: &str) -> StorageResult<PathBuf> {
    safe_export_path_with_suffix(export_dir, file_name, ".poolaupot.json")
}

fn safe_export_path_with_suffix(
    export_dir: &Path,
    file_name: &str,
    suffix: &str,
) -> StorageResult<PathBuf> {
    let file_name_path = Path::new(file_name);

    if file_name_path.components().count() != 1 || !file_name.ends_with(suffix) {
        return Err(StorageError::Path(format!(
            "export file name must be a local {suffix} file"
        )));
    }

    Ok(export_dir.join(file_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let path = test_database_path("migrations_are_idempotent");

        let first = database_health(&path).expect("first migration should pass");
        let second = database_health(&path).expect("second migration should pass");

        assert_eq!(first.schema_version, LATEST_SCHEMA_VERSION);
        assert_eq!(second.schema_version, LATEST_SCHEMA_VERSION);
        assert_eq!(second.project_count, 0);

        cleanup_database_files(&path);
    }

    #[test]
    fn migrations_fail_atomically_and_do_not_partially_apply() {
        let path = test_database_path("migrations_fail_atomically");

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent dir should be creatable");
        }
        let mut connection = Connection::open(&path).expect("connection should open");
        connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                  version INTEGER PRIMARY KEY,
                  name TEXT NOT NULL,
                  applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                );",
            )
            .expect("bootstrap table should be creatable");

        let broken_migrations: &[Migration] = &[
            Migration {
                version: 1,
                name: "ok_step",
                sql: "CREATE TABLE migration_probe (id INTEGER PRIMARY KEY);",
            },
            Migration {
                version: 2,
                name: "broken_step",
                sql: "CREATE TABLE this is not valid sql;",
            },
        ];

        let result = apply_migration_set(&mut connection, broken_migrations);
        assert!(result.is_err(), "a broken migration set should fail");

        let applied_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("schema_migrations should be queryable");
        assert_eq!(
            applied_count, 0,
            "no migration should be recorded when the set fails partway"
        );

        let probe_table_exists: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'migration_probe'",
                [],
                |row| row.get(0),
            )
            .expect("sqlite_master should be queryable");
        assert_eq!(
            probe_table_exists, 0,
            "the successful step before the failure should roll back too"
        );

        drop(connection);
        cleanup_database_files(&path);
    }

    #[test]
    fn sample_seed_is_idempotent() {
        let path = test_database_path("sample_seed_is_idempotent");

        let first = seed_sample_project(&path).expect("sample seed should pass");
        let second = seed_sample_project(&path).expect("sample seed should be idempotent");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(first.participant_count, 8);
        assert_eq!(second.participant_count, 8);
        assert_eq!(health.project_count, 1);
        assert_eq!(health.season_count, 1);
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_list_reports_seeded_counts() {
        let path = test_database_path("project_list_reports_seeded_counts");

        seed_sample_project(&path).expect("sample seed should pass");
        let projects = list_projects(&path).expect("project listing should pass");

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "PoolAuPot");
        assert_eq!(projects[0].season_count, 1);
        assert_eq!(projects[0].participant_count, 8);
        assert_eq!(projects[0].event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_seasons_can_be_listed() {
        let path = test_database_path("project_seasons_can_be_listed");

        seed_sample_project(&path).expect("sample seed should pass");
        let seasons =
            list_project_seasons(&path, "project_poolaupot").expect("seasons should list");

        assert_eq!(seasons.len(), 1);
        assert_eq!(seasons[0].id, "season_ygo_2026");
        assert_eq!(seasons[0].name, "Championnat ouvert Yu-Gi-Oh! 2026");
        assert_eq!(seasons[0].status, "active");

        cleanup_database_files(&path);
    }

    #[test]
    fn duplicate_season_copies_configuration_but_not_matches_or_participants() {
        let path = test_database_path("duplicate_season_copies_configuration");

        seed_sample_project(&path).expect("sample seed should pass");
        let health_before = database_health(&path).expect("health should pass");

        let duplicated = duplicate_season(
            &path,
            "project_poolaupot",
            "season_ygo_2026",
            "  Championnat ouvert Yu-Gi-Oh! 2027  ",
        )
        .expect("season duplication should pass");

        assert_eq!(duplicated.status, "duplicated");
        // The name is trimmed, same as every other command's input handling.
        assert_eq!(duplicated.season_name, "Championnat ouvert Yu-Gi-Oh! 2027");
        assert_ne!(duplicated.season_id, "season_ygo_2026");

        let seasons =
            list_project_seasons(&path, "project_poolaupot").expect("seasons should list");
        assert_eq!(seasons.len(), 2);
        let new_season = seasons
            .iter()
            .find(|season| season.id == duplicated.season_id)
            .expect("the new season should be in the list");
        assert_eq!(new_season.status, "active");
        assert!(new_season.starts_at.is_none());
        assert!(new_season.ends_at.is_none());

        // The reusable season-level configuration (registration rules,
        // chat commands) is copied verbatim...
        let connection = database_connection(&path);
        let configuration_json: String = connection
            .query_row(
                "SELECT configuration_json FROM seasons WHERE id = ?1",
                params![duplicated.season_id],
                |row| row.get(0),
            )
            .expect("new season configuration should read");
        let configuration: serde_json::Value =
            serde_json::from_str(&configuration_json).expect("configuration should parse");
        assert_eq!(configuration["joinCommand"], "!join");
        assert_eq!(configuration["leaveCommand"], "!leave");

        // ...but matches and participants -- what makes a season's
        // history distinct -- are not.
        let health_after = database_health(&path).expect("health should pass");
        assert_eq!(
            health_after.participant_count,
            health_before.participant_count
        );
        let new_season_matches: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM matches WHERE season_id = ?1",
                params![duplicated.season_id],
                |row| row.get(0),
            )
            .expect("match count should read");
        assert_eq!(new_season_matches, 0);

        cleanup_database_files(&path);
    }

    #[test]
    fn duplicate_season_rejects_an_unknown_source_season() {
        let path = test_database_path("duplicate_season_rejects_unknown_source");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = duplicate_season(&path, "project_poolaupot", "season_does_not_exist", "Copy")
            .expect_err("duplicating an unknown season should fail");

        assert!(matches!(error, StorageError::NotFound(_)));

        cleanup_database_files(&path);
    }

    #[test]
    fn duplicate_season_rejects_an_empty_name() {
        let path = test_database_path("duplicate_season_rejects_empty_name");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = duplicate_season(&path, "project_poolaupot", "season_ygo_2026", "   ")
            .expect_err("an empty season name should be rejected");

        assert!(matches!(error, StorageError::InvalidInput(_)));

        cleanup_database_files(&path);
    }

    #[test]
    fn create_match_makes_a_new_pending_match_between_two_participants() {
        let path = test_database_path("create_match_makes_a_new_pending_match");

        seed_sample_project(&path).expect("sample seed should pass");
        let before = list_project_matches(&path, "project_poolaupot").expect("list should pass");

        let created = create_match(
            &path,
            "project_poolaupot",
            "participant_iris",
            "participant_nova",
        )
        .expect("creating a match should pass");

        assert_eq!(created.status, "pending");
        assert_eq!(created.result_type, "pending");
        assert!(created.winner_id.is_none());
        assert_eq!(created.participant_a_id, "participant_iris");
        assert_eq!(created.participant_b_id, "participant_nova");

        let after = list_project_matches(&path, "project_poolaupot").expect("list should pass");
        assert_eq!(after.len(), before.len() + 1);

        // The new match is real enough to record a result against, using
        // the exact same function every other match in the app uses.
        let recorded = record_match_result(
            &path,
            "project_poolaupot",
            &created.id,
            Some("win".to_string()),
            Some("participant_iris".to_string()),
            None,
        )
        .expect("recording a result on the new match should pass");
        assert_eq!(recorded.match_summary.status, "completed");

        cleanup_database_files(&path);
    }

    #[test]
    fn create_match_rejects_the_same_participant_twice() {
        let path = test_database_path("create_match_rejects_same_participant");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = create_match(
            &path,
            "project_poolaupot",
            "participant_iris",
            "participant_iris",
        )
        .expect_err("a match against oneself should be rejected");

        assert!(error
            .to_string()
            .contains("a match needs two distinct participants"));

        cleanup_database_files(&path);
    }

    #[test]
    fn matches_can_be_listed_and_results_recorded_with_audit_event() {
        let path = test_database_path("matches_can_record_results");

        seed_sample_project(&path).expect("sample seed should pass");
        let matches =
            list_project_matches(&path, "project_poolaupot").expect("matches should list");
        let pending = matches
            .iter()
            .find(|match_summary| match_summary.id == "match_002")
            .expect("pending match should exist");

        assert_eq!(matches.len(), 3);
        assert_eq!(pending.status, "pending");
        assert!(pending.winner_id.is_none());

        let recorded = record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("win".to_string()),
            Some("participant_mistral".to_string()),
            None,
        )
        .expect("result should record");
        let unchanged = record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("win".to_string()),
            Some("participant_mistral".to_string()),
            None,
        )
        .expect("same result should be idempotent");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(recorded.status, "recorded");
        assert_eq!(recorded.previous_winner_id, None);
        assert_eq!(recorded.match_summary.status, "completed");
        assert_eq!(recorded.match_summary.result_type, "win");
        assert_eq!(
            recorded.match_summary.winner_id.as_deref(),
            Some("participant_mistral")
        );
        assert!(recorded.event_id.is_some());
        assert_eq!(unchanged.status, "unchanged");
        assert!(unchanged.event_id.is_none());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn match_result_rejects_non_participant_winner() {
        let path = test_database_path("match_result_rejects_non_participant_winner");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("win".to_string()),
            Some("participant_dragonygo".to_string()),
            None,
        )
        .expect_err("winner outside the match should fail");
        let health = database_health(&path).expect("health should pass");

        assert!(error
            .to_string()
            .contains("winner must be one of match participants"));
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn match_results_support_draws_forfeits_and_voiding() {
        let path = test_database_path("match_results_support_draws_forfeits_and_voiding");

        seed_sample_project(&path).expect("sample seed should pass");
        let draw = record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("draw".to_string()),
            None,
            None,
        )
        .expect("draw should record");
        let forfeit = record_match_result(
            &path,
            "project_poolaupot",
            "match_001",
            Some("forfeit".to_string()),
            None,
            Some("participant_rook".to_string()),
        )
        .expect("forfeit should record");
        let voided = record_match_result(
            &path,
            "project_poolaupot",
            "match_003",
            Some("voided".to_string()),
            None,
            None,
        )
        .expect("void should record");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(draw.match_summary.status, "completed");
        assert_eq!(draw.match_summary.result_type, "draw");
        assert!(draw.match_summary.winner_id.is_none());
        assert_eq!(forfeit.match_summary.status, "completed");
        assert_eq!(forfeit.match_summary.result_type, "forfeit");
        assert_eq!(
            forfeit.match_summary.winner_id.as_deref(),
            Some("participant_dragonygo")
        );
        assert_eq!(
            forfeit.match_summary.forfeit_participant_id.as_deref(),
            Some("participant_rook")
        );
        assert_eq!(voided.match_summary.status, "voided");
        assert_eq!(voided.match_summary.result_type, "voided");
        assert!(voided.match_summary.winner_id.is_none());
        assert_eq!(health.event_count, 5);

        cleanup_database_files(&path);
    }

    #[test]
    fn match_result_rejects_non_participant_forfeit() {
        let path = test_database_path("match_result_rejects_non_participant_forfeit");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("forfeit".to_string()),
            None,
            Some("participant_dragonygo".to_string()),
        )
        .expect_err("forfeit participant outside the match should fail");
        let health = database_health(&path).expect("health should pass");

        assert!(error
            .to_string()
            .contains("forfeit participant must be one of match participants"));
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn replace_match_participant_swaps_the_absent_side_and_keeps_the_other() {
        let path = test_database_path("replace_match_participant_swaps_the_absent_side");

        seed_sample_project(&path).expect("sample seed should pass");
        let replaced = replace_match_participant(
            &path,
            "project_poolaupot",
            "match_002",
            "participant_iris",
            "participant_nova",
        )
        .expect("replacement should succeed");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(
            replaced.match_summary.participant_a_id,
            "participant_mistral"
        );
        assert_eq!(replaced.match_summary.participant_b_id, "participant_nova");
        assert_eq!(replaced.match_summary.status, "pending");
        assert_eq!(replaced.absent_participant_id, "participant_iris");
        assert_eq!(replaced.replacement_participant_id, "participant_nova");
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn replace_match_participant_rejects_a_participant_not_in_the_match() {
        let path = test_database_path("replace_match_participant_rejects_outsider");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = replace_match_participant(
            &path,
            "project_poolaupot",
            "match_002",
            "participant_dragonygo",
            "participant_nova",
        )
        .expect_err("absent participant outside the match should fail");

        assert!(error
            .to_string()
            .contains("absent participant is not part of this match"));

        cleanup_database_files(&path);
    }

    #[test]
    fn replace_match_participant_rejects_the_other_side_as_the_replacement() {
        let path = test_database_path("replace_match_participant_rejects_the_other_side");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = replace_match_participant(
            &path,
            "project_poolaupot",
            "match_002",
            "participant_iris",
            "participant_mistral",
        )
        .expect_err("replacing with the match's other participant should fail");

        assert!(error
            .to_string()
            .contains("replacement participant is already the other side of this match"));

        cleanup_database_files(&path);
    }

    #[test]
    fn replace_match_participant_rejects_a_banned_replacement() {
        let path = test_database_path("replace_match_participant_rejects_banned_replacement");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = replace_match_participant(
            &path,
            "project_poolaupot",
            "match_002",
            "participant_iris",
            "participant_vega",
        )
        .expect_err("banned replacement should fail");

        assert!(error
            .to_string()
            .contains("replacement participant must be active"));

        cleanup_database_files(&path);
    }

    #[test]
    fn replace_match_participant_rejects_once_the_match_is_completed() {
        let path = test_database_path("replace_match_participant_rejects_completed_match");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = replace_match_participant(
            &path,
            "project_poolaupot",
            "match_001",
            "participant_rook",
            "participant_nova",
        )
        .expect_err("completed match should reject a replacement");

        assert!(error
            .to_string()
            .contains("only a pending match's participant can be replaced"));

        cleanup_database_files(&path);
    }

    #[test]
    fn match_result_can_be_undone_from_latest_audit_event() {
        let path = test_database_path("match_result_can_be_undone");

        seed_sample_project(&path).expect("sample seed should pass");
        let recorded = record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("win".to_string()),
            Some("participant_mistral".to_string()),
            None,
        )
        .expect("result should record");
        let undone =
            undo_match_result(&path, "project_poolaupot", "match_002").expect("result should undo");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(undone.status, "undone");
        assert_eq!(undone.undo_of_event_id, recorded.event_id);
        assert_eq!(undone.match_summary.status, "pending");
        assert_eq!(undone.match_summary.result_type, "pending");
        assert!(undone.match_summary.winner_id.is_none());
        assert!(undone.event_id.is_some());
        assert_eq!(health.event_count, 4);

        cleanup_database_files(&path);
    }

    #[test]
    fn match_result_undo_restores_previous_forfeit_state() {
        let path = test_database_path("match_result_undo_restores_forfeit");

        seed_sample_project(&path).expect("sample seed should pass");
        record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("forfeit".to_string()),
            Some("participant_mistral".to_string()),
            Some("participant_iris".to_string()),
        )
        .expect("forfeit should record");
        let second = record_match_result(
            &path,
            "project_poolaupot",
            "match_002",
            Some("draw".to_string()),
            None,
            None,
        )
        .expect("draw should record");
        let undone =
            undo_match_result(&path, "project_poolaupot", "match_002").expect("draw should undo");

        assert_eq!(undone.undo_of_event_id, second.event_id);
        assert_eq!(undone.match_summary.status, "completed");
        assert_eq!(undone.match_summary.result_type, "forfeit");
        assert_eq!(
            undone.match_summary.winner_id.as_deref(),
            Some("participant_mistral")
        );
        assert_eq!(
            undone.match_summary.forfeit_participant_id.as_deref(),
            Some("participant_iris")
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn match_result_undo_requires_prior_audit_event() {
        let path = test_database_path("match_result_undo_requires_event");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = undo_match_result(&path, "project_poolaupot", "match_001")
            .expect_err("seeded result has no correction event to undo");

        assert!(error
            .to_string()
            .contains("match result event for match match_001"));

        cleanup_database_files(&path);
    }

    #[test]
    fn project_normalization_settings_default_to_nfkc_lowercase() {
        let path = test_database_path("normalization_settings_default");

        seed_sample_project(&path).expect("sample seed should pass");
        let settings = get_project_normalization_settings(&path, "project_poolaupot")
            .expect("settings should load");

        assert_eq!(settings.unicode, "NFKC");
        assert!(!settings.case_sensitive);
        assert!(settings.trim_whitespace);
        assert!(settings.ignored_separators.is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn project_sync_mode_defaults_to_manual() {
        let path = test_database_path("project_sync_mode_defaults");

        seed_sample_project(&path).expect("sample seed should pass");
        let mode = get_project_sync_mode(&path, "project_poolaupot").expect("mode should read");

        assert_eq!(mode, "manual");

        cleanup_database_files(&path);
    }

    #[test]
    fn update_project_sync_mode_changes_the_mode_and_is_audited() {
        let path = test_database_path("update_project_sync_mode_changes");

        seed_sample_project(&path).expect("sample seed should pass");
        let health_before = database_health(&path).expect("health should pass");

        let updated = update_project_sync_mode(&path, "project_poolaupot", "automatic")
            .expect("sync mode update should pass");
        assert_eq!(updated.status, "updated");
        assert_eq!(updated.sync_mode, "automatic");
        assert!(updated.event_id.is_some());

        let mode = get_project_sync_mode(&path, "project_poolaupot").expect("mode should read");
        assert_eq!(mode, "automatic");

        let health_after = database_health(&path).expect("health should pass");
        assert_eq!(health_after.event_count, health_before.event_count + 1);

        cleanup_database_files(&path);
    }

    #[test]
    fn update_project_sync_mode_is_a_no_op_when_already_set() {
        let path = test_database_path("update_project_sync_mode_unchanged");

        seed_sample_project(&path).expect("sample seed should pass");
        // Already "manual" from the seed -- setting it again should not
        // record a spurious audit event.
        let updated = update_project_sync_mode(&path, "project_poolaupot", "manual")
            .expect("sync mode update should pass");

        assert_eq!(updated.status, "unchanged");
        assert!(updated.event_id.is_none());

        cleanup_database_files(&path);
    }

    #[test]
    fn update_project_sync_mode_rejects_an_unknown_mode() {
        let path = test_database_path("update_project_sync_mode_rejects_unknown");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = update_project_sync_mode(&path, "project_poolaupot", "turbo")
            .expect_err("an unknown sync mode should be rejected");

        assert!(matches!(error, StorageError::InvalidInput(_)));

        cleanup_database_files(&path);
    }

    #[test]
    fn project_leaderboard_settings_default_to_standard_order() {
        let path = test_database_path("leaderboard_settings_default");

        seed_sample_project(&path).expect("sample seed should pass");
        let settings = get_project_leaderboard_settings(&path, "project_poolaupot")
            .expect("leaderboard settings should load");

        assert_eq!(
            settings.tie_breakers,
            vec!["points", "wins", "winRate", "played", "name"]
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn project_leaderboard_settings_update_is_audited_and_normalized() {
        let path = test_database_path("leaderboard_settings_update");

        seed_sample_project(&path).expect("sample seed should pass");
        let updated = update_project_leaderboard_settings(
            &path,
            "project_poolaupot",
            LeaderboardSettings {
                tie_breakers: vec![
                    "losses".to_string(),
                    "points".to_string(),
                    "losses".to_string(),
                ],
            },
        )
        .expect("leaderboard settings should update");
        let loaded = get_project_leaderboard_settings(&path, "project_poolaupot")
            .expect("leaderboard settings should reload");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(updated.status, "updated");
        assert_eq!(loaded.tie_breakers[0], "losses");
        assert_eq!(loaded.tie_breakers[1], "points");
        assert_eq!(loaded.tie_breakers.last().map(String::as_str), Some("name"));
        assert!(updated.event_id.is_some());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    fn permissive_feature_manifest_with_configured_at(
        configured_at: Option<&str>,
    ) -> ProjectFeatureManifest {
        ProjectFeatureManifest {
            configured_at: configured_at.map(str::to_string),
            ..default_feature_manifest()
        }
    }

    #[test]
    fn project_feature_manifest_defaults_to_permissive_and_unconfigured() {
        let path = test_database_path("feature_manifest_default");

        seed_sample_project(&path).expect("sample seed should pass");
        let manifest = get_project_feature_manifest(&path, "project_poolaupot")
            .expect("feature manifest should load");

        // Permissive by design until UX-R4's conditional navigation
        // actually reads this -- see default_feature_manifest's doc
        // comment. `configuredAt` stays None: the wizard never ran.
        assert_eq!(manifest.schema_version, 1);
        assert!(manifest.configured_at.is_none());
        assert!(manifest.seasons);
        assert!(manifest.dice);
        assert!(manifest.obs);
        assert!(manifest.draw.weighted);
        assert!(manifest.draw.bracket);
        assert!(manifest.registration.twitch);
        assert!(manifest.external_automation.streamer_bot);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_feature_manifest_update_is_audited_and_stamps_configured_at() {
        let path = test_database_path("feature_manifest_update");

        seed_sample_project(&path).expect("sample seed should pass");
        let mut next = permissive_feature_manifest_with_configured_at(None);
        next.dice = false;
        next.draw.bracket = false;
        next.draw.swiss = false;

        let updated = update_project_feature_manifest(&path, "project_poolaupot", next)
            .expect("feature manifest should update");
        let loaded = get_project_feature_manifest(&path, "project_poolaupot")
            .expect("feature manifest should reload");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(updated.status, "updated");
        assert!(!loaded.dice);
        assert!(!loaded.draw.bracket);
        assert!(!loaded.draw.swiss);
        // The wizard didn't set configuredAt explicitly, so the write
        // stamps it -- proves a project is never left ambiguous about
        // whether it was actually configured.
        assert!(loaded.configured_at.is_some());
        assert!(updated.event_id.is_some());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_feature_manifest_update_is_a_no_op_when_unchanged() {
        let path = test_database_path("feature_manifest_update_unchanged");

        seed_sample_project(&path).expect("sample seed should pass");
        let first = update_project_feature_manifest(
            &path,
            "project_poolaupot",
            permissive_feature_manifest_with_configured_at(Some("2026-08-19T10:00:00.000Z")),
        )
        .expect("first feature manifest update should pass");
        assert_eq!(first.status, "updated");

        // Resubmitting the exact manifest just returned (configuredAt
        // included) should be recognized as unchanged, not re-audited.
        let second =
            update_project_feature_manifest(&path, "project_poolaupot", first.manifest.clone())
                .expect("second feature manifest update should pass");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(second.status, "unchanged");
        assert!(second.event_id.is_none());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_leaderboard_settings_reject_unknown_tie_breakers() {
        let path = test_database_path("leaderboard_settings_reject_unknown");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = update_project_leaderboard_settings(
            &path,
            "project_poolaupot",
            LeaderboardSettings {
                tie_breakers: vec!["coinFlip".to_string()],
            },
        )
        .expect_err("unknown tie-breaker should fail");
        let health = database_health(&path).expect("health should pass");

        assert!(error
            .to_string()
            .contains("unknown leaderboard tie-breaker coinFlip"));
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_automation_rules_are_seeded_and_listed() {
        let path = test_database_path("automation_rules_seeded");

        seed_sample_project(&path).expect("sample seed should pass");
        let rules = get_project_automation_rules(&path, "project_poolaupot")
            .expect("automation rules should load");

        assert_eq!(rules.project_id, "project_poolaupot");
        assert_eq!(rules.rule_count, 5);
        assert_eq!(rules.enabled_count, 3);
        assert_eq!(rules.rules[0].id, "chat-join-overlay");
        assert_eq!(rules.rules[0].actions.len(), 3);
        assert!(rules.updated_at.is_some());

        cleanup_database_files(&path);
    }

    #[test]
    fn project_automation_rules_update_is_audited() {
        let path = test_database_path("automation_rules_update");

        seed_sample_project(&path).expect("sample seed should pass");
        let updated = update_project_automation_rules(
            &path,
            "project_poolaupot",
            vec![AutomationRuleConfig {
                id: "manual-break".to_string(),
                label: "Pause stream".to_string(),
                enabled: true,
                trigger: "manual".to_string(),
                actions: vec![json!({
                    "id": "wait-break",
                    "kind": "wait",
                    "durationMs": 1500
                })],
            }],
        )
        .expect("automation rules should update");
        let loaded = get_project_automation_rules(&path, "project_poolaupot")
            .expect("automation rules should reload");
        let connection = database_connection(&path);
        let event_type: String = connection
            .query_row(
                "SELECT event_type FROM domain_events WHERE id = ?1",
                params![updated.event_id.as_deref().expect("event id")],
                |row| row.get(0),
            )
            .expect("event should exist");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(updated.status, "updated");
        assert_eq!(updated.rule_count, 1);
        assert_eq!(updated.enabled_count, 1);
        assert_eq!(loaded.rules.len(), 1);
        assert_eq!(loaded.rules[0].id, "manual-break");
        assert_eq!(event_type, "automation.rules.changed");
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_automation_rules_reject_secret_payloads() {
        let path = test_database_path("automation_rules_reject_secret");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = update_project_automation_rules(
            &path,
            "project_poolaupot",
            vec![AutomationRuleConfig {
                id: "secret-obs".to_string(),
                label: "Secret OBS".to_string(),
                enabled: true,
                trigger: "manual".to_string(),
                actions: vec![json!({
                    "id": "switch",
                    "kind": "obs.scene.switch",
                    "sceneName": "Stream principal",
                    "accessToken": "should-not-be-here"
                })],
            }],
        )
        .expect_err("secret-like payload should fail");
        let loaded = get_project_automation_rules(&path, "project_poolaupot")
            .expect("automation rules should remain unchanged");
        let health = database_health(&path).expect("health should pass");

        assert!(error.to_string().contains("secret-like fields"));
        assert_eq!(loaded.rule_count, 5);
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_asset_links_round_trip_and_are_audited() {
        let path = test_database_path("asset_links_round_trip");

        seed_sample_project(&path).expect("sample seed should pass");
        let empty = get_project_asset_links(&path, "project_poolaupot")
            .expect("empty asset links should list");
        assert!(empty.links.is_empty());

        let updated = update_project_asset_links(
            &path,
            "project_poolaupot",
            vec![
                AssetLinkConfig {
                    slot_id: "leaderboard.win".to_string(),
                    file_path: "C:/emotes/leaderboard.win.png".to_string(),
                },
                AssetLinkConfig {
                    slot_id: "queue.waiting".to_string(),
                    file_path: "C:/emotes/queue.waiting.gif".to_string(),
                },
            ],
        )
        .expect("asset links update should pass");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(updated.status, "updated");
        assert_eq!(updated.links.len(), 2);
        assert!(updated.event_id.is_some());
        assert_eq!(health.event_count, 3);

        let loaded = get_project_asset_links(&path, "project_poolaupot")
            .expect("asset links should list after update");
        assert_eq!(loaded.links.len(), 2);
        assert!(loaded
            .links
            .iter()
            .any(|link| link.slot_id == "leaderboard.win"
                && link.file_path == "C:/emotes/leaderboard.win.png"));

        let unchanged = update_project_asset_links(
            &path,
            "project_poolaupot",
            vec![
                AssetLinkConfig {
                    slot_id: "leaderboard.win".to_string(),
                    file_path: "C:/emotes/leaderboard.win.png".to_string(),
                },
                AssetLinkConfig {
                    slot_id: "queue.waiting".to_string(),
                    file_path: "C:/emotes/queue.waiting.gif".to_string(),
                },
            ],
        )
        .expect("re-submitting the same links should pass");
        assert_eq!(unchanged.status, "unchanged");
        assert!(unchanged.event_id.is_none());

        cleanup_database_files(&path);
    }

    #[test]
    fn project_asset_links_reject_unknown_slots() {
        let path = test_database_path("asset_links_reject_unknown_slot");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = update_project_asset_links(
            &path,
            "project_poolaupot",
            vec![AssetLinkConfig {
                slot_id: "not-a-real-slot".to_string(),
                file_path: "C:/emotes/whatever.png".to_string(),
            }],
        )
        .expect_err("unknown slot should be rejected");

        assert!(error.to_string().contains("unknown asset slot"));

        cleanup_database_files(&path);
    }

    #[test]
    fn local_asset_folder_scan_matches_known_slots_by_filename() {
        let temp_dir =
            std::env::temp_dir().join(format!("poolaupot-asset-scan-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir should be creatable");
        fs::write(temp_dir.join("leaderboard.win.png"), b"fake-png").expect("write should pass");
        fs::write(temp_dir.join("queue.waiting.gif"), b"fake-gif").expect("write should pass");
        fs::write(temp_dir.join("unrelated-file.png"), b"fake-png").expect("write should pass");
        fs::write(temp_dir.join("chat.join.txt"), b"wrong-extension").expect("write should pass");

        let matches = scan_local_asset_folder(&temp_dir).expect("scan should pass");

        assert_eq!(matches.len(), 2);
        assert!(matches.iter().any(|item| item.slot_id == "leaderboard.win"));
        assert!(matches.iter().any(|item| item.slot_id == "queue.waiting"));

        fs::remove_dir_all(&temp_dir).expect("temp dir cleanup should pass");
    }

    fn remote_participant_registered_event(
        id: &str,
        participant_id: &str,
        display_name: &str,
    ) -> RemoteEvent {
        RemoteEvent {
            id: id.to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "participant.registered".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-16T22:00:00.000Z".to_string(),
            payload_json: json!({
                "participantId": participant_id,
                "displayName": display_name,
                "normalizedGameName": display_name.to_lowercase(),
                "source": "manual"
            }),
        }
    }

    #[test]
    fn apply_remote_events_projects_participant_registered_and_advances_the_cursor() {
        let path = test_database_path("apply_remote_events_projects_participant");

        seed_sample_project(&path).expect("sample seed should pass");
        assert_eq!(
            get_sync_cursor(&path, "project_poolaupot").expect("cursor read should pass"),
            None
        );

        let events = vec![
            remote_participant_registered_event("event_remote_1", "participant_remote_1", "Zephyr"),
            remote_participant_registered_event("event_remote_2", "participant_remote_2", "Comet"),
        ];
        let summary = apply_remote_events(&path, "project_poolaupot", &events)
            .expect("applying remote events should pass");

        assert_eq!(summary.received_count, 2);
        assert_eq!(summary.applied_count, 2);
        assert_eq!(summary.recorded_count, 2);

        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");
        assert!(participants
            .iter()
            .any(|participant| participant.id == "participant_remote_1"
                && participant.display_name == "Zephyr"));
        assert!(participants
            .iter()
            .any(|participant| participant.id == "participant_remote_2"
                && participant.display_name == "Comet"));

        assert_eq!(
            get_sync_cursor(&path, "project_poolaupot").expect("cursor read should pass"),
            Some("event_remote_2".to_string())
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_is_idempotent_when_reapplying_the_same_batch() {
        let path = test_database_path("apply_remote_events_idempotent");

        seed_sample_project(&path).expect("sample seed should pass");
        let events = vec![remote_participant_registered_event(
            "event_remote_1",
            "participant_remote_1",
            "Zephyr",
        )];

        apply_remote_events(&path, "project_poolaupot", &events).expect("first apply should pass");
        let health_after_first = database_health(&path).expect("health should pass");

        let second_summary = apply_remote_events(&path, "project_poolaupot", &events)
            .expect("reapplying the same batch should pass, not error");
        let health_after_second = database_health(&path).expect("health should pass");

        // Idempotent: no new participant row, no new domain_events row.
        assert_eq!(second_summary.recorded_count, 0);
        assert_eq!(
            health_after_first.participant_count,
            health_after_second.participant_count
        );
        assert_eq!(
            health_after_first.event_count,
            health_after_second.event_count
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_records_but_does_not_project_an_unrecognized_event_type() {
        let path = test_database_path("apply_remote_events_unknown_type");

        seed_sample_project(&path).expect("sample seed should pass");
        let health_before = database_health(&path).expect("health should pass");

        let event = RemoteEvent {
            id: "event_remote_unknown".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "automation.rules.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-16T22:00:00.000Z".to_string(),
            payload_json: json!({ "ruleCount": 5, "enabledCount": 3 }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying an event with no projector should still pass");
        let health_after = database_health(&path).expect("health should pass");

        // Recorded for audit completeness...
        assert_eq!(summary.recorded_count, 1);
        assert_eq!(health_after.event_count, health_before.event_count + 1);
        // ...but not projected: no table has a projector for
        // automation.rules.changed yet, so nothing else should change.
        assert_eq!(summary.applied_count, 0);
        assert_eq!(
            health_after.participant_count,
            health_before.participant_count
        );

        cleanup_database_files(&path);
    }

    fn remote_participant_status_changed_event(
        id: &str,
        participant_id: &str,
        next_status: &str,
    ) -> RemoteEvent {
        RemoteEvent {
            id: id.to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "participant.status.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-19T10:00:00.000Z".to_string(),
            payload_json: json!({
                "participantId": participant_id,
                "displayName": "DragonYGO",
                "previousStatus": "active",
                "nextStatus": next_status
            }),
        }
    }

    #[test]
    fn apply_remote_events_queues_a_conflict_instead_of_overwriting_an_unsynced_local_change() {
        let path = test_database_path("apply_remote_events_conflict_detected");

        seed_sample_project(&path).expect("sample seed should pass");
        // A local, not-yet-pushed change to the same participant the
        // incoming remote event also mutates.
        update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "banned",
        )
        .expect("local status change should pass");

        let event = remote_participant_status_changed_event(
            "event_remote_conflict",
            "participant_dragonygo",
            "deregistered",
        );
        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a conflicting event should not error");

        assert_eq!(summary.conflicted_count, 1);
        assert_eq!(summary.applied_count, 0);
        // Still recorded for audit completeness, just not projected.
        assert!(summary.recorded_count >= 1);

        // The remote change must NOT have overwritten the local one.
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.status, "banned");

        let conflicts = list_pending_sync_conflicts(&path, "project_poolaupot")
            .expect("pending conflicts should list");
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].entity_key, "participant:participant_dragonygo");
        assert_eq!(conflicts[0].local_event_type, "participant.status.changed");
        assert_eq!(conflicts[0].remote_event_type, "participant.status.changed");
        assert_eq!(conflicts[0].remote_event_id, "event_remote_conflict");
        assert_eq!(conflicts[0].status, "pending");

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_does_not_conflict_across_different_entities() {
        let path = test_database_path("apply_remote_events_no_conflict_different_entity");

        seed_sample_project(&path).expect("sample seed should pass");
        update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "banned",
        )
        .expect("local status change should pass");

        // Targets a different participant than the local unsynced change.
        let event = remote_participant_status_changed_event(
            "event_remote_other",
            "participant_nova",
            "deregistered",
        );
        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying an unrelated event should pass");

        assert_eq!(summary.conflicted_count, 0);
        assert_eq!(summary.applied_count, 1);

        let conflicts = list_pending_sync_conflicts(&path, "project_poolaupot")
            .expect("pending conflicts should list");
        assert!(conflicts.is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_does_not_conflict_with_an_already_synced_local_event() {
        let path = test_database_path("apply_remote_events_no_conflict_already_synced");

        seed_sample_project(&path).expect("sample seed should pass");
        update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "banned",
        )
        .expect("local status change should pass");
        // Simulate that push_local_events already synced it.
        let unsynced = unsynced_domain_events(&path, "project_poolaupot")
            .expect("unsynced events should list");
        let event_ids: Vec<String> = unsynced.iter().map(|event| event.id.clone()).collect();
        mark_domain_events_synced(&path, "project_poolaupot", &event_ids)
            .expect("marking events synced should pass");

        let event = remote_participant_status_changed_event(
            "event_remote_after_sync",
            "participant_dragonygo",
            "deregistered",
        );
        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying should pass");

        assert_eq!(summary.conflicted_count, 0);
        assert_eq!(summary.applied_count, 1);

        cleanup_database_files(&path);
    }

    #[test]
    fn resolve_sync_conflict_keep_remote_applies_the_remote_change() {
        let path = test_database_path("resolve_sync_conflict_keep_remote");

        seed_sample_project(&path).expect("sample seed should pass");
        update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "banned",
        )
        .expect("local status change should pass");
        let event = remote_participant_status_changed_event(
            "event_remote_keep_remote",
            "participant_dragonygo",
            "deregistered",
        );
        apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying should pass");
        let conflicts = list_pending_sync_conflicts(&path, "project_poolaupot")
            .expect("pending conflicts should list");
        let conflict_id = conflicts[0].id.clone();

        let resolved =
            resolve_sync_conflict(&path, "project_poolaupot", &conflict_id, "keepRemote")
                .expect("resolving should pass");
        assert_eq!(resolved.status, "resolved");
        assert_eq!(resolved.resolution, "keepRemote");

        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.status, "deregistered");

        let remaining = list_pending_sync_conflicts(&path, "project_poolaupot")
            .expect("pending conflicts should list");
        assert!(remaining.is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn resolve_sync_conflict_keep_local_leaves_local_state_untouched() {
        let path = test_database_path("resolve_sync_conflict_keep_local");

        seed_sample_project(&path).expect("sample seed should pass");
        update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "banned",
        )
        .expect("local status change should pass");
        let event = remote_participant_status_changed_event(
            "event_remote_keep_local",
            "participant_dragonygo",
            "deregistered",
        );
        apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying should pass");
        let conflicts = list_pending_sync_conflicts(&path, "project_poolaupot")
            .expect("pending conflicts should list");
        let conflict_id = conflicts[0].id.clone();

        let resolved = resolve_sync_conflict(&path, "project_poolaupot", &conflict_id, "keepLocal")
            .expect("resolving should pass");
        assert_eq!(resolved.resolution, "keepLocal");

        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.status, "banned");

        let remaining = list_pending_sync_conflicts(&path, "project_poolaupot")
            .expect("pending conflicts should list");
        assert!(remaining.is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn resolve_sync_conflict_rejects_an_unknown_conflict_id() {
        let path = test_database_path("resolve_sync_conflict_rejects_unknown_id");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = resolve_sync_conflict(
            &path,
            "project_poolaupot",
            "conflict_does_not_exist",
            "keepLocal",
        )
        .expect_err("resolving an unknown conflict should fail");

        assert!(matches!(error, StorageError::NotFound(_)));

        cleanup_database_files(&path);
    }

    #[test]
    fn resolve_sync_conflict_rejects_an_unknown_resolution() {
        let path = test_database_path("resolve_sync_conflict_rejects_unknown_resolution");

        seed_sample_project(&path).expect("sample seed should pass");
        update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "banned",
        )
        .expect("local status change should pass");
        let event = remote_participant_status_changed_event(
            "event_remote_bad_resolution",
            "participant_dragonygo",
            "deregistered",
        );
        apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying should pass");
        let conflicts = list_pending_sync_conflicts(&path, "project_poolaupot")
            .expect("pending conflicts should list");
        let conflict_id = conflicts[0].id.clone();

        let error = resolve_sync_conflict(&path, "project_poolaupot", &conflict_id, "keepBoth")
            .expect_err("an unknown resolution value should be rejected");

        assert!(matches!(error, StorageError::InvalidInput(_)));

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_participant_status_change() {
        let path = test_database_path("apply_remote_events_status_changed");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_status".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "participant.status.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-17T09:00:00.000Z".to_string(),
            payload_json: json!({
                "participantId": "participant_dragonygo",
                "displayName": "DragonYGO",
                "previousStatus": "active",
                "nextStatus": "deregistered"
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a status change should pass");
        assert_eq!(summary.applied_count, 1);

        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.status, "deregistered");

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_participant_rename() {
        let path = test_database_path("apply_remote_events_renamed");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_rename".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "participant.display_name.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-17T09:05:00.000Z".to_string(),
            payload_json: json!({
                "participantId": "participant_dragonygo",
                "previousDisplayName": "DragonYGO",
                "nextDisplayName": "DragonYGO2",
                "previousNormalizedGameName": "dragonygo",
                "nextNormalizedGameName": "dragonygo2"
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a rename should pass");
        assert_eq!(summary.applied_count, 1);

        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.display_name, "DragonYGO2");
        assert_eq!(participant.normalized_game_name, "dragonygo2");

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_archives_a_deleted_participant_with_local_activity_instead_of_hard_deleting(
    ) {
        let path = test_database_path("apply_remote_events_deleted_archives");

        // participant_dragonygo has local matches and platform identities
        // from the sample seed, so a remote deletion must archive it rather
        // than hard-delete — deleting the row out from under match_001's
        // foreign key would break the local database.
        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_delete".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "participant.deleted".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-17T09:10:00.000Z".to_string(),
            payload_json: json!({
                "participantId": "participant_dragonygo",
                "displayName": "DragonYGO",
                "relatedActivityCountBeforeDelete": 0
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a deletion should pass");
        assert_eq!(summary.applied_count, 1);

        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant with local activity should be archived, not deleted");
        assert_eq!(participant.status, "archived");

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_an_identity_link_for_an_existing_participant() {
        let path = test_database_path("apply_remote_events_identity_linked");

        // participant_dragonygo already has one seeded "twitch" identity;
        // this adds a second, on "youtube".
        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_identity".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "identity.linked".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-18T15:30:00.000Z".to_string(),
            payload_json: json!({
                "participantId": "participant_dragonygo",
                "identityId": "identity_remote_yt_dragon",
                "platform": "youtube",
                "stablePlatformId": "yt_dragon",
                "displayName": "DragonYGO"
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying an identity link should pass");
        assert_eq!(summary.applied_count, 1);

        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.identity_count, 2);

        // Idempotent: reapplying the same event does not double-link.
        apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("reapplying the identity link should pass");
        let participant_again =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant_again.identity_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_records_but_does_not_link_identity_for_an_unknown_participant() {
        let path = test_database_path("apply_remote_events_identity_unknown_participant");

        // The participant.registered event for this id hasn't been applied
        // here yet (e.g. split across two pull pages) -- the identity
        // link must not error the whole batch.
        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_identity_orphan".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "identity.linked".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-18T15:31:00.000Z".to_string(),
            payload_json: json!({
                "participantId": "participant_not_yet_local",
                "identityId": "identity_remote_orphan",
                "platform": "youtube",
                "stablePlatformId": "yt_orphan",
                "displayName": "Orphan"
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying an identity link for an unknown participant should not error");
        assert_eq!(summary.applied_count, 0);
        assert_eq!(summary.recorded_count, 1);

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_leaderboard_settings_change() {
        let path = test_database_path("apply_remote_events_leaderboard_settings");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_leaderboard".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "configuration.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-18T16:00:00.000Z".to_string(),
            payload_json: json!({
                "scope": "leaderboard",
                "previous": { "tieBreakers": ["points", "wins", "winRate", "played", "name"] },
                "next": { "tieBreakers": ["wins", "points", "name"] },
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a leaderboard settings change should pass");
        assert_eq!(summary.applied_count, 1);

        let settings = get_project_leaderboard_settings(&path, "project_poolaupot")
            .expect("leaderboard settings should read");
        // validate_leaderboard_settings appends any missing canonical
        // tie-breakers after the caller's chosen order, same as the local
        // command applies.
        assert_eq!(
            settings.tie_breakers,
            vec!["wins", "points", "name", "winRate", "played"]
        );

        // The merge must not clobber the sibling gameNameNormalization key.
        let normalization = get_project_normalization_settings(&path, "project_poolaupot")
            .expect("normalization settings should still read");
        assert_eq!(normalization.unicode, "NFKC");

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_feature_manifest_change() {
        let path = test_database_path("apply_remote_events_feature_manifest");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_feature_manifest".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "configuration.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-19T16:00:00.000Z".to_string(),
            payload_json: json!({
                "scope": "featureManifest",
                "previous": default_feature_manifest(),
                "next": {
                    "schemaVersion": 1,
                    "configuredAt": "2026-08-19T15:59:00.000Z",
                    "seasons": true,
                    "publicLeaderboard": true,
                    "registration": { "manual": true, "csv": true, "twitch": true, "youtube": true },
                    "queue": true,
                    "draw": {
                        "weighted": true, "weightedStructured": true, "bracket": false,
                        "swiss": false, "roundRobin": false, "doubleRoundRobin": false,
                        "singleElimination": false, "doubleElimination": false, "pools": false,
                        "seeding": false, "teams": false, "draft": false
                    },
                    "allowDrawSystemSwitch": false,
                    "secondaryDraws": true,
                    "chainedDraws": false,
                    "dice": false,
                    "obs": false,
                    "chatAutomation": true,
                    "externalAutomation": { "streamerBot": false, "mixItUp": false },
                    "synchronization": true
                }
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a feature manifest change should pass");
        assert_eq!(summary.applied_count, 1);

        let manifest = get_project_feature_manifest(&path, "project_poolaupot")
            .expect("feature manifest should read");
        assert!(!manifest.dice);
        assert!(!manifest.obs);
        assert!(!manifest.draw.bracket);
        assert!(manifest.draw.weighted);

        // The merge must not clobber sibling scopes.
        let leaderboard = get_project_leaderboard_settings(&path, "project_poolaupot")
            .expect("leaderboard settings should still read");
        assert!(!leaderboard.tie_breakers.is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_normalization_settings_change() {
        let path = test_database_path("apply_remote_events_normalization_projected");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_normalization".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "configuration.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-18T16:01:00.000Z".to_string(),
            payload_json: json!({
                "scope": "gameNameNormalization",
                "previous": { "caseSensitive": false, "trimWhitespace": true, "unicode": "NFKC", "ignoredSeparators": [] },
                "next": { "caseSensitive": true, "trimWhitespace": true, "unicode": "NFC", "ignoredSeparators": [] },
                "renormalizedParticipantCount": 8
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying the normalization change should not error");
        assert_eq!(summary.applied_count, 1);
        assert_eq!(summary.recorded_count, 1);

        let normalization = get_project_normalization_settings(&path, "project_poolaupot")
            .expect("normalization settings should read");
        assert_eq!(normalization.unicode, "NFC");
        assert!(normalization.case_sensitive);

        // Existing participants were reindexed under the new rules, not
        // left matched under the old ones.
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.normalized_game_name, "DragonYGO");

        cleanup_database_files(&path);
    }

    /// The remote sender's `renormalizedParticipantCount` reflects *its*
    /// participant set at the time it made this change -- if this
    /// installation's own, independently-created participants would
    /// collide under the new rules (something the sender couldn't have
    /// known), the event must be left recorded-only rather than applying
    /// just the settings half, which would desync new registrations
    /// (indexed under the new rules) from every existing participant
    /// (still indexed under the old ones). Mirrors
    /// `project_normalization_settings_report_conflicts_without_reindexing`'s
    /// local-command counterpart.
    #[test]
    fn apply_remote_events_skips_a_normalization_settings_change_that_would_collide_locally() {
        let path = test_database_path("apply_remote_events_normalization_collision");

        seed_sample_project(&path).expect("sample seed should pass");
        create_manual_participant(&path, "project_poolaupot", "Dragon-YGO")
            .expect("hyphenated participant should be created");
        let health_before = database_health(&path).expect("health should pass");
        let normalization_before = get_project_normalization_settings(&path, "project_poolaupot")
            .expect("normalization settings should read");

        let event = RemoteEvent {
            id: "event_remote_normalization_collision".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "configuration.changed".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-18T16:01:00.000Z".to_string(),
            payload_json: json!({
                "scope": "gameNameNormalization",
                "previous": { "caseSensitive": false, "trimWhitespace": true, "unicode": "NFKC", "ignoredSeparators": [] },
                "next": { "caseSensitive": false, "trimWhitespace": true, "unicode": "NFKC", "ignoredSeparators": ["-"] },
                "renormalizedParticipantCount": 1
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a locally-colliding normalization change should not error");
        assert_eq!(summary.applied_count, 0);
        assert_eq!(summary.recorded_count, 1);

        // Neither half of the change took effect -- settings and every
        // participant's normalized name are exactly as they were.
        let normalization_after = get_project_normalization_settings(&path, "project_poolaupot")
            .expect("normalization settings should read");
        assert_eq!(normalization_after, normalization_before);
        let hyphenated = find_participant_by_normalized_name(
            &database_connection(&path),
            "project_poolaupot",
            "dragon-ygo",
        )
        .expect("participant lookup should pass")
        .expect("hyphenated participant should keep its old normalized name");
        assert_eq!(hyphenated.display_name, "Dragon-YGO");
        let health_after = database_health(&path).expect("health should pass");
        assert_eq!(
            health_after.participant_count,
            health_before.participant_count
        );

        cleanup_database_files(&path);
    }

    fn remote_participation_event(
        id: &str,
        event_type: &str,
        participant_id: &str,
        queue_id: &str,
        occurred_at: &str,
    ) -> RemoteEvent {
        RemoteEvent {
            id: id.to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: event_type.to_string(),
            season_id: Some("season_ygo_2026".to_string()),
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: occurred_at.to_string(),
            payload_json: json!({
                "participantId": participant_id,
                "queueId": queue_id,
                "platform": "twitch",
                "stablePlatformId": "tw_dragon",
                "displayName": "DragonYGO",
                "messageId": "msg_1",
                "rawText": "!join",
                "source": "chat.mock"
            }),
        }
    }

    #[test]
    fn apply_remote_events_projects_a_participation_joined_and_creates_the_queue() {
        let path = test_database_path("apply_remote_events_participation_joined");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = remote_participation_event(
            "event_remote_joined",
            "participation.joined",
            "participant_dragonygo",
            "queue_remote_1",
            "2026-08-18T17:00:00.000Z",
        );

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a participation.joined event should pass");
        assert_eq!(summary.applied_count, 1);

        let entries = list_project_queue_entries(&path, "project_poolaupot")
            .expect("queue entries should list");
        let entry = entries
            .iter()
            .find(|entry| entry.queue_id == "queue_remote_1")
            .expect("the remote queue entry should exist");
        assert_eq!(entry.participant_id, "participant_dragonygo");
        assert_eq!(entry.state, "active");
        assert!(entry.left_at.is_none());

        // Idempotent: reapplying does not create a second entry.
        apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("reapplying should pass");
        let entries_again = list_project_queue_entries(&path, "project_poolaupot")
            .expect("queue entries should list");
        assert_eq!(
            entries_again
                .iter()
                .filter(|entry| entry.queue_id == "queue_remote_1")
                .count(),
            1
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_participation_left_after_joined() {
        let path = test_database_path("apply_remote_events_participation_left");

        seed_sample_project(&path).expect("sample seed should pass");
        let joined = remote_participation_event(
            "event_remote_joined_2",
            "participation.joined",
            "participant_dragonygo",
            "queue_remote_2",
            "2026-08-18T17:05:00.000Z",
        );
        let left = remote_participation_event(
            "event_remote_left_2",
            "participation.left",
            "participant_dragonygo",
            "queue_remote_2",
            "2026-08-18T17:06:00.000Z",
        );

        apply_remote_events(&path, "project_poolaupot", &[joined, left])
            .expect("applying joined then left should pass");

        let entries = list_project_queue_entries(&path, "project_poolaupot")
            .expect("queue entries should list");
        let entry = entries
            .iter()
            .find(|entry| entry.queue_id == "queue_remote_2")
            .expect("the remote queue entry should exist");
        assert_eq!(entry.state, "left");
        assert!(entry.left_at.is_some());

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_skips_participation_joined_for_an_unknown_participant() {
        let path = test_database_path("apply_remote_events_participation_joined_unknown");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = remote_participation_event(
            "event_remote_joined_orphan",
            "participation.joined",
            "participant_not_yet_local",
            "queue_remote_3",
            "2026-08-18T17:10:00.000Z",
        );

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying for an unknown participant should not error");
        assert_eq!(summary.applied_count, 0);
        assert_eq!(summary.recorded_count, 1);

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_skips_participation_left_without_a_matching_active_entry() {
        let path = test_database_path("apply_remote_events_participation_left_orphan");

        // No participation.joined was ever applied for this queue, so
        // there is no active entry for "left" to find.
        seed_sample_project(&path).expect("sample seed should pass");
        let event = remote_participation_event(
            "event_remote_left_orphan",
            "participation.left",
            "participant_dragonygo",
            "queue_remote_4",
            "2026-08-18T17:11:00.000Z",
        );

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a left event with no active entry should not error");
        assert_eq!(summary.applied_count, 0);
        assert_eq!(summary.recorded_count, 1);

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_csv_import_rollback_deleting_and_archiving_as_appropriate() {
        let path = test_database_path("apply_remote_events_csv_rollback");

        seed_sample_project(&path).expect("sample seed should pass");
        // participant_related_activity_count counts a participant's own
        // domain_events row (created via any normal command, including
        // create_manual_participant), so a participant that went through
        // a real creation flow always has related_activity_count >= 1 --
        // the same property participant_delete_removes_rows_without_related_activity
        // works around by inserting the fixture directly, bypassing the
        // audit trail entirely. Mirrored here for the same reason: this
        // is the only way to construct a participant with truly zero
        // related activity, which is what a remote rollback's
        // hard-delete branch needs to actually exercise.
        let fresh_participant_id = "participant_no_history".to_string();
        {
            let connection = database_connection(&path);
            connection
                .execute(
                    "INSERT INTO participants
                      (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
                    params![
                        fresh_participant_id,
                        "project_poolaupot",
                        "No History",
                        "no history",
                        "2026-08-15T02:00:00.000Z"
                    ],
                )
                .expect("participant fixture should insert");
        }

        let event = RemoteEvent {
            id: "event_remote_csv_rollback".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "participant.csv_import.rolled_back".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-18T19:00:00.000Z".to_string(),
            payload_json: json!({
                "importBatchId": "batch_remote_1",
                "participantIds": [fresh_participant_id.clone(), "participant_dragonygo"],
                "removedCount": 2
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a csv import rollback should pass");
        assert_eq!(summary.applied_count, 1);

        let fresh_participant =
            find_participant_by_id(&database_connection(&path), &fresh_participant_id)
                .expect("participant lookup should pass");
        assert!(
            fresh_participant.is_none(),
            "the participant with no related activity should be hard-deleted"
        );

        let dragonygo =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant with local activity should be archived, not deleted");
        assert_eq!(dragonygo.status, "archived");

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_draw_completed_snapshot() {
        let path = test_database_path("apply_remote_events_draw_completed");

        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_draw".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "draw.completed".to_string(),
            season_id: Some("season_ygo_2026".to_string()),
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-18T18:00:00.000Z".to_string(),
            payload_json: json!({
                "snapshotId": "snapshot_remote_1",
                "audit": {
                    "seed": "poolaupot-remote-seed",
                    "selectedParticipantIds": ["participant_dragonygo", "participant_nova"]
                }
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a draw.completed event should pass");
        assert_eq!(summary.applied_count, 1);

        let audits = list_official_draw_audits(&path, "project_poolaupot", 8)
            .expect("official draw audits should list");
        let audit = audits
            .iter()
            .find(|audit| audit.snapshot_id == "snapshot_remote_1")
            .expect("the remote draw snapshot should exist");
        assert_eq!(audit.event_id, Some("event_remote_draw".to_string()));
        assert_eq!(audit.seed, Some("poolaupot-remote-seed".to_string()));
        assert_eq!(audit.selected_count, 2);
        assert!(audit
            .selected_participant_ids
            .contains(&"participant_dragonygo".to_string()));

        // Idempotent: reapplying does not create a second snapshot.
        apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("reapplying should pass");
        let audits_again = list_official_draw_audits(&path, "project_poolaupot", 8)
            .expect("official draw audits should list");
        assert_eq!(
            audits_again
                .iter()
                .filter(|audit| audit.snapshot_id == "snapshot_remote_1")
                .count(),
            1
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn apply_remote_events_projects_a_match_result() {
        let path = test_database_path("apply_remote_events_match_result");

        // match_002 (Mistral vs. Iris) is seeded as pending with no winner.
        seed_sample_project(&path).expect("sample seed should pass");
        let event = RemoteEvent {
            id: "event_remote_match".to_string(),
            project_id: "project_poolaupot".to_string(),
            event_type: "match.result.recorded".to_string(),
            season_id: Some("season_ygo_2026".to_string()),
            actor_id: "user_creator".to_string(),
            installation_id: "install_remote".to_string(),
            occurred_at: "2026-08-17T09:15:00.000Z".to_string(),
            payload_json: json!({
                "matchId": "match_002",
                "participantAId": "participant_mistral",
                "participantBId": "participant_iris",
                "previousWinnerId": null,
                "winnerId": "participant_mistral",
                "previousStatus": "pending",
                "status": "completed",
                "previousResultType": "pending",
                "resultType": "win",
                "previousForfeitParticipantId": null,
                "forfeitParticipantId": null,
                "undoOfEventId": null
            }),
        };

        let summary = apply_remote_events(&path, "project_poolaupot", std::slice::from_ref(&event))
            .expect("applying a match result should pass");
        assert_eq!(summary.applied_count, 1);

        let match_summary = find_match_summary_by_id(&database_connection(&path), "match_002")
            .expect("match lookup should pass")
            .expect("match should exist");
        assert_eq!(match_summary.status, "completed");
        assert_eq!(match_summary.result_type, "win");
        assert_eq!(
            match_summary.winner_id,
            Some("participant_mistral".to_string())
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn unsynced_domain_events_preserves_insertion_order_when_timestamps_tie() {
        let path = test_database_path("unsynced_events_tie_break");

        seed_sample_project(&path).expect("sample seed should pass");
        let connection = database_connection(&path);
        // Both events share the exact same occurred_at AND created_at, as
        // two events written in the same local transaction realistically
        // can (see the comment on query_domain_events's ORDER BY). Without
        // a rowid tiebreaker, SQLite is free to return these in either
        // order.
        let tied_timestamp = "2026-08-18T15:00:00.000Z";
        connection
            .execute(
                "INSERT INTO domain_events
                  (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json, created_at)
                 VALUES ('event_first', 'participant.registered', 'project_poolaupot', 'user_creator', 'install_local', ?1, '{}', ?1)",
                params![tied_timestamp],
            )
            .expect("first tied event should insert");
        connection
            .execute(
                "INSERT INTO domain_events
                  (id, event_type, project_id, actor_id, installation_id, occurred_at, payload_json, created_at)
                 VALUES ('event_second', 'identity.linked', 'project_poolaupot', 'user_creator', 'install_local', ?1, '{}', ?1)",
                params![tied_timestamp],
            )
            .expect("second tied event should insert");

        let unsynced = unsynced_domain_events(&path, "project_poolaupot")
            .expect("unsynced events should list");
        let tied_ids: Vec<&str> = unsynced
            .iter()
            .filter(|event| event.id == "event_first" || event.id == "event_second")
            .map(|event| event.id.as_str())
            .collect();

        assert_eq!(tied_ids, vec!["event_first", "event_second"]);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_normalization_settings_update_reindexes_participants() {
        let path = test_database_path("normalization_settings_update");

        seed_sample_project(&path).expect("sample seed should pass");
        let updated = update_project_normalization_settings(
            &path,
            "project_poolaupot",
            GameNameNormalizationSettings {
                case_sensitive: true,
                trim_whitespace: true,
                unicode: "NFKC".to_string(),
                ignored_separators: Vec::new(),
            },
        )
        .expect("settings should update");
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(updated.status, "updated");
        assert_eq!(participant.normalized_game_name, "DragonYGO");
        assert!(updated.event_id.is_some());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_normalization_settings_report_conflicts_without_reindexing() {
        let path = test_database_path("normalization_settings_conflict");

        seed_sample_project(&path).expect("sample seed should pass");
        create_manual_participant(&path, "project_poolaupot", "Dragon-YGO")
            .expect("hyphenated participant should be created");
        let conflict = update_project_normalization_settings(
            &path,
            "project_poolaupot",
            GameNameNormalizationSettings {
                case_sensitive: false,
                trim_whitespace: true,
                unicode: "NFKC".to_string(),
                ignored_separators: vec!["-".to_string()],
            },
        )
        .expect("settings conflict should be reported");
        let participant = find_participant_by_normalized_name(
            &database_connection(&path),
            "project_poolaupot",
            "dragon-ygo",
        )
        .expect("participant lookup should pass")
        .expect("hyphenated participant should keep old normalized name");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(conflict.status, "conflict");
        assert_eq!(conflict.conflicts.len(), 1);
        assert_eq!(conflict.conflicts[0].normalized_game_name, "dragonygo");
        assert_eq!(conflict.conflicts[0].participants.len(), 2);
        assert!(conflict.event_id.is_none());
        assert_eq!(participant.display_name, "Dragon-YGO");
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn participants_can_be_listed_and_created_with_audit_event() {
        let path = test_database_path("participants_can_be_created");

        seed_sample_project(&path).expect("sample seed should pass");
        let created = create_manual_participant(&path, "project_poolaupot", "  Solaria  ")
            .expect("participant should be created");
        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(created.status, "created");
        assert_eq!(created.participant.display_name, "Solaria");
        assert_eq!(created.participant.normalized_game_name, "solaria");
        assert!(created.event_id.is_some());
        assert_eq!(participants.len(), 9);
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn manual_participant_creation_reports_duplicates_without_audit_event() {
        let path = test_database_path("participant_duplicate");

        seed_sample_project(&path).expect("sample seed should pass");
        let duplicate = create_manual_participant(&path, "project_poolaupot", " dragonygo ")
            .expect("duplicate should be reported");
        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(duplicate.status, "duplicate");
        assert_eq!(duplicate.participant.display_name, "DragonYGO");
        assert!(duplicate.event_id.is_none());
        assert_eq!(participants.len(), 8);
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_preview_classifies_creates_duplicates_and_invalid_rows() {
        let path = test_database_path("participant_csv_preview");

        seed_sample_project(&path).expect("sample seed should pass");
        let preview = preview_participant_csv(
            &path,
            "project_poolaupot",
            "PseudoInGame,Source\nSolaria,csv\nDragonYGO,csv\nsolaria,csv\n,missing\n",
        )
        .expect("CSV preview should pass");

        assert_eq!(preview.total_rows, 4);
        assert_eq!(preview.creatable_count, 1);
        assert_eq!(preview.duplicate_count, 2);
        assert_eq!(preview.invalid_count, 1);
        assert_eq!(preview.rows[0].status, "create");
        assert_eq!(preview.rows[1].status, "duplicateExisting");
        assert_eq!(preview.rows[2].status, "duplicateCsv");
        assert_eq!(preview.rows[3].status, "invalid");
        assert_eq!(
            preview.rows[1]
                .existing_participant
                .as_ref()
                .expect("existing participant")
                .display_name,
            "DragonYGO"
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_preview_rejects_formula_prefixed_names() {
        let path = test_database_path("participant_csv_preview_formula");

        seed_sample_project(&path).expect("sample seed should pass");
        let preview = preview_participant_csv(
            &path,
            "project_poolaupot",
            "PseudoInGame\n=cmd|'/c calc'!A1\n+1+1\n-2+3\n@SUM(A1)\nSolaria\n",
        )
        .expect("CSV preview should pass");

        assert_eq!(preview.total_rows, 5);
        assert_eq!(preview.invalid_count, 4);
        assert_eq!(preview.creatable_count, 1);
        for row in &preview.rows[..4] {
            assert_eq!(row.status, "invalid");
        }
        assert_eq!(preview.rows[4].status, "create");
        assert_eq!(preview.rows[4].display_name, "Solaria");

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_import_creates_only_previewed_rows_with_audit_events() {
        let path = test_database_path("participant_csv_import");

        seed_sample_project(&path).expect("sample seed should pass");
        let summary = import_participant_csv(
            &path,
            "project_poolaupot",
            "PseudoInGame,Source\nSolaria,csv\nDragonYGO,csv\nsolaria,csv\n,missing\n",
        )
        .expect("CSV import should pass");
        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(summary.status, "imported");
        assert!(summary.import_batch_id.is_some());
        assert_eq!(summary.created_count, 1);
        assert_eq!(summary.skipped_count, 3);
        assert_eq!(summary.event_ids.len(), 1);
        assert_eq!(summary.participants[0].display_name, "Solaria");
        assert!(participants
            .iter()
            .any(|participant| participant.display_name == "Solaria"));
        assert_eq!(participants.len(), 9);
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_import_can_be_rolled_back_when_rows_are_untouched() {
        let path = test_database_path("participant_csv_import_rollback");

        seed_sample_project(&path).expect("sample seed should pass");
        let imported =
            import_participant_csv(&path, "project_poolaupot", "PseudoInGame\nSolaria\n")
                .expect("CSV import should pass");
        let rollback = rollback_participant_csv_import(
            &path,
            "project_poolaupot",
            imported
                .import_batch_id
                .as_ref()
                .expect("CSV import batch id"),
        )
        .expect("CSV import rollback should pass");
        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(rollback.status, "rolledBack");
        assert_eq!(rollback.removed_count, 1);
        assert!(rollback.event_id.is_some());
        assert!(!participants
            .iter()
            .any(|participant| participant.display_name == "Solaria"));
        assert_eq!(participants.len(), 8);
        assert_eq!(health.event_count, 4);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_import_rollback_blocks_when_rows_have_activity() {
        let path = test_database_path("participant_csv_import_rollback_blocked");

        seed_sample_project(&path).expect("sample seed should pass");
        let imported =
            import_participant_csv(&path, "project_poolaupot", "PseudoInGame\nSolaria\n")
                .expect("CSV import should pass");
        let participant_id = imported.participants[0].id.clone();
        update_participant_status(&path, "project_poolaupot", &participant_id, "banned")
            .expect("status update should pass");
        let rollback = rollback_participant_csv_import(
            &path,
            "project_poolaupot",
            imported
                .import_batch_id
                .as_ref()
                .expect("CSV import batch id"),
        )
        .expect("CSV import rollback should be blocked");
        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(rollback.status, "blocked");
        assert_eq!(rollback.removed_count, 0);
        assert_eq!(rollback.blocked_participants.len(), 1);
        assert!(rollback.event_id.is_none());
        assert!(participants
            .iter()
            .any(|participant| participant.display_name == "Solaria"));
        assert_eq!(health.event_count, 4);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_import_rollback_is_all_or_nothing_for_mixed_batches() {
        let path = test_database_path("participant_csv_import_rollback_mixed");

        seed_sample_project(&path).expect("sample seed should pass");
        let imported = import_participant_csv(
            &path,
            "project_poolaupot",
            "PseudoInGame\nImportEdgeOne\nImportEdgeTwo\n",
        )
        .expect("CSV import should pass");
        assert_eq!(imported.participants.len(), 2);
        let import_batch_id = imported
            .import_batch_id
            .as_ref()
            .expect("CSV import batch id")
            .clone();
        let blocked_participant_id = imported.participants[0].id.clone();
        update_participant_status(
            &path,
            "project_poolaupot",
            &blocked_participant_id,
            "banned",
        )
        .expect("status update should pass");

        let rollback =
            rollback_participant_csv_import(&path, "project_poolaupot", &import_batch_id)
                .expect("CSV import rollback should be blocked");
        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");

        assert_eq!(rollback.status, "blocked");
        assert_eq!(rollback.removed_count, 0);
        assert_eq!(rollback.blocked_participants.len(), 1);
        assert!(participants
            .iter()
            .any(|participant| participant.display_name == "ImportEdgeOne"));
        assert!(participants
            .iter()
            .any(|participant| participant.display_name == "ImportEdgeTwo"));

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_import_rollback_is_idempotent() {
        let path = test_database_path("participant_csv_import_rollback_idempotent");

        seed_sample_project(&path).expect("sample seed should pass");
        let imported =
            import_participant_csv(&path, "project_poolaupot", "PseudoInGame\nImportIdemp\n")
                .expect("CSV import should pass");
        let import_batch_id = imported
            .import_batch_id
            .as_ref()
            .expect("CSV import batch id")
            .clone();

        let first = rollback_participant_csv_import(&path, "project_poolaupot", &import_batch_id)
            .expect("first rollback should pass");
        let second = rollback_participant_csv_import(&path, "project_poolaupot", &import_batch_id)
            .expect("second rollback should pass");

        assert_eq!(first.status, "rolledBack");
        assert_eq!(first.removed_count, 1);
        assert_eq!(second.status, "alreadyRolledBack");
        assert_eq!(second.removed_count, 0);
        assert!(second.event_id.is_none());

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_csv_import_can_be_reimported_after_rollback() {
        let path = test_database_path("participant_csv_import_reimport");

        seed_sample_project(&path).expect("sample seed should pass");
        let first_import =
            import_participant_csv(&path, "project_poolaupot", "PseudoInGame\nImportReplay\n")
                .expect("first CSV import should pass");
        rollback_participant_csv_import(
            &path,
            "project_poolaupot",
            first_import
                .import_batch_id
                .as_ref()
                .expect("CSV import batch id"),
        )
        .expect("rollback should pass");

        let second_import =
            import_participant_csv(&path, "project_poolaupot", "PseudoInGame\nImportReplay\n")
                .expect("re-import after rollback should pass");
        let participants = list_project_participants(&path, "project_poolaupot")
            .expect("participants should list");

        assert_eq!(second_import.status, "imported");
        assert_eq!(second_import.created_count, 1);
        assert_ne!(second_import.import_batch_id, first_import.import_batch_id);
        assert!(participants
            .iter()
            .any(|participant| participant.display_name == "ImportReplay"));

        cleanup_database_files(&path);
    }

    #[test]
    fn identity_link_request_is_created_when_game_name_matches_existing_participant() {
        let path = test_database_path("identity_link_request_created");

        seed_sample_project(&path).expect("sample seed should pass");
        let summary = request_identity_link(
            &path,
            "project_poolaupot",
            "youtube",
            "yt_dragon_alt",
            "DragonYGO",
        )
        .expect("identity link request should be created");
        let requests = list_identity_link_requests(&path, "project_poolaupot")
            .expect("identity requests should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(summary.status, "pendingReview");
        assert_eq!(
            summary
                .request
                .as_ref()
                .expect("request")
                .participant_display_name,
            "DragonYGO"
        );
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].platform, "youtube");
        assert_eq!(health.participant_count, 8);
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn identity_link_request_is_idempotent_for_same_pending_identity() {
        let path = test_database_path("identity_link_request_idempotent");

        seed_sample_project(&path).expect("sample seed should pass");
        request_identity_link(
            &path,
            "project_poolaupot",
            "youtube",
            "yt_dragon_alt",
            "DragonYGO",
        )
        .expect("first identity request should pass");
        let second = request_identity_link(
            &path,
            "project_poolaupot",
            "youtube",
            "yt_dragon_alt",
            "DragonYGO",
        )
        .expect("second identity request should be idempotent");
        let requests = list_identity_link_requests(&path, "project_poolaupot")
            .expect("identity requests should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(second.status, "pendingExisting");
        assert_eq!(requests.len(), 1);
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn identity_link_creates_and_links_new_participant_without_review() {
        let path = test_database_path("identity_link_creates_participant");

        seed_sample_project(&path).expect("sample seed should pass");
        let summary = request_identity_link(
            &path,
            "project_poolaupot",
            "twitch",
            "tw_solaria",
            "Solaria",
        )
        .expect("new identity should create participant");
        let participant = summary.participant.expect("created participant");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(summary.status, "createdAndLinked");
        assert_eq!(participant.display_name, "Solaria");
        assert_eq!(participant.identity_count, 1);
        assert!(summary.identity_id.is_some());
        assert_eq!(summary.event_ids.len(), 2);
        assert_eq!(health.participant_count, 9);
        assert_eq!(health.event_count, 4);

        cleanup_database_files(&path);
    }

    #[test]
    fn chat_registration_creates_and_links_participant() {
        let path = test_database_path("chat_registration_creates_participant");

        seed_sample_project(&path).expect("sample seed should pass");
        let summary = apply_chat_command(
            &path,
            "project_poolaupot",
            "twitch",
            "tw_solaria",
            "SolariaChat",
            "register",
            Some("Solaria".to_string()),
            "!inscription Solaria",
            "chat_001",
            "2026-08-16T10:00:00.000Z",
        )
        .expect("chat registration should apply");
        let health = database_health(&path).expect("health should pass");
        let entries = list_project_queue_entries(&path, "project_poolaupot")
            .expect("queue entries should list");

        assert_eq!(summary.status, "registered");
        assert_eq!(summary.command_kind, "register");
        assert_eq!(
            summary
                .participant
                .as_ref()
                .expect("participant")
                .display_name,
            "Solaria"
        );
        assert_eq!(
            summary
                .participant
                .as_ref()
                .expect("participant")
                .identity_count,
            1
        );
        assert_eq!(summary.event_ids.len(), 2);
        assert!(entries.is_empty());
        assert_eq!(health.participant_count, 9);
        assert_eq!(health.event_count, 4);

        cleanup_database_files(&path);
    }

    #[test]
    fn chat_join_existing_identity_creates_queue_entry_and_event() {
        let path = test_database_path("chat_join_existing_identity");

        seed_sample_project(&path).expect("sample seed should pass");
        let joined = apply_chat_command(
            &path,
            "project_poolaupot",
            "twitch",
            "tw_dragon",
            "DragonYGO",
            "join",
            None,
            "!join",
            "chat_002",
            "2026-08-16T10:01:00.000Z",
        )
        .expect("chat join should apply");
        let duplicate = apply_chat_command(
            &path,
            "project_poolaupot",
            "twitch",
            "tw_dragon",
            "DragonYGO",
            "join",
            None,
            "!join",
            "chat_003",
            "2026-08-16T10:02:00.000Z",
        )
        .expect("second chat join should be idempotent");
        let entries = list_project_queue_entries(&path, "project_poolaupot")
            .expect("queue entries should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(joined.status, "joined");
        assert_eq!(
            joined.participant.as_ref().expect("participant").id,
            "participant_dragonygo"
        );
        assert!(joined
            .queue_entry
            .as_ref()
            .expect("queue entry")
            .left_at
            .is_none());
        assert_eq!(joined.event_ids.len(), 1);
        assert_eq!(duplicate.status, "alreadyQueued");
        assert!(duplicate.event_ids.is_empty());
        assert_eq!(entries.len(), 1);
        assert!(entries[0].left_at.is_none());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn chat_leave_closes_active_queue_entry() {
        let path = test_database_path("chat_leave_closes_entry");

        seed_sample_project(&path).expect("sample seed should pass");
        apply_chat_command(
            &path,
            "project_poolaupot",
            "twitch",
            "tw_dragon",
            "DragonYGO",
            "join",
            None,
            "!join",
            "chat_004",
            "2026-08-16T10:03:00.000Z",
        )
        .expect("chat join should apply");
        let left = apply_chat_command(
            &path,
            "project_poolaupot",
            "twitch",
            "tw_dragon",
            "DragonYGO",
            "leave",
            None,
            "!leave",
            "chat_005",
            "2026-08-16T10:04:00.000Z",
        )
        .expect("chat leave should apply");
        let entries = list_project_queue_entries(&path, "project_poolaupot")
            .expect("queue entries should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(left.status, "left");
        assert_eq!(left.event_ids.len(), 1);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].state, "left");
        assert_eq!(
            entries[0].left_at.as_deref(),
            Some("2026-08-16T10:04:00.000Z")
        );
        assert_eq!(health.event_count, 4);

        cleanup_database_files(&path);
    }

    #[test]
    fn chat_join_matching_name_creates_pending_identity_review_without_queue_entry() {
        let path = test_database_path("chat_join_pending_identity_review");

        seed_sample_project(&path).expect("sample seed should pass");
        let summary = apply_chat_command(
            &path,
            "project_poolaupot",
            "youtube",
            "yt_dragon_alt",
            "DragonYGO",
            "join",
            None,
            "!join",
            "chat_006",
            "2026-08-16T10:05:00.000Z",
        )
        .expect("chat join should create pending review");
        let requests = list_identity_link_requests(&path, "project_poolaupot")
            .expect("identity requests should list");
        let entries = list_project_queue_entries(&path, "project_poolaupot")
            .expect("queue entries should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(summary.status, "pendingReview");
        assert!(summary.queue_entry.is_none());
        assert_eq!(summary.event_ids.len(), 1);
        assert_eq!(requests.len(), 1);
        assert!(entries.is_empty());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn identity_link_request_approval_links_identity_and_clears_pending_queue() {
        let path = test_database_path("identity_link_request_approval");

        seed_sample_project(&path).expect("sample seed should pass");
        let requested = request_identity_link(
            &path,
            "project_poolaupot",
            "youtube",
            "yt_dragon_alt",
            "DragonYGO",
        )
        .expect("identity request should pass");
        let request_id = requested.request.expect("request").id;
        let approved =
            resolve_identity_link_request(&path, "project_poolaupot", &request_id, "approve")
                .expect("request should be approved");
        let requests = list_identity_link_requests(&path, "project_poolaupot")
            .expect("identity requests should list");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(approved.status, "approved");
        assert_eq!(approved.request.status, "approved");
        assert_eq!(approved.participant.display_name, "DragonYGO");
        assert_eq!(approved.participant.identity_count, 2);
        assert!(approved.identity_id.is_some());
        assert!(approved.event_id.is_some());
        assert!(requests.is_empty());
        assert_eq!(health.event_count, 4);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_status_changes_are_audited() {
        let path = test_database_path("participant_status_changes_are_audited");

        seed_sample_project(&path).expect("sample seed should pass");
        let updated = update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "banned",
        )
        .expect("status should update");
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(updated.status, "updated");
        assert_eq!(updated.previous_status, "active");
        assert_eq!(updated.participant.status, "banned");
        assert_eq!(participant.status, "banned");
        assert!(updated.event_id.is_some());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn unchanged_participant_status_does_not_create_event() {
        let path = test_database_path("unchanged_participant_status");

        seed_sample_project(&path).expect("sample seed should pass");
        let unchanged = update_participant_status(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "active",
        )
        .expect("same status should be accepted");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(unchanged.status, "unchanged");
        assert!(unchanged.event_id.is_none());
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn project_scope_ban_sets_global_status_and_records_an_event() {
        let path = test_database_path("project_scope_ban");

        seed_sample_project(&path).expect("sample seed should pass");
        let banned = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "project",
            None,
            Some("triste comportement"),
        )
        .expect("project-scope ban should pass");

        assert_eq!(banned.status, "banned");
        assert_eq!(banned.participant.status, "banned");
        assert_eq!(banned.ban_event.scope, "project");
        assert!(banned.ban_event.season_id.is_none());
        assert_eq!(
            banned.ban_event.reason.as_deref(),
            Some("triste comportement")
        );
        assert!(banned.ban_event.lifted_at.is_none());

        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        assert_eq!(participant.status, "banned");

        cleanup_database_files(&path);
    }

    #[test]
    fn season_scope_ban_records_an_event_without_touching_global_status() {
        let path = test_database_path("season_scope_ban");

        seed_sample_project(&path).expect("sample seed should pass");
        let banned = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "season",
            Some("season_ygo_2026"),
            None,
        )
        .expect("season-scope ban should pass");

        assert_eq!(banned.ban_event.scope, "season");
        assert_eq!(
            banned.ban_event.season_id.as_deref(),
            Some("season_ygo_2026")
        );
        // The whole point of season scope: the participant's global
        // status is left untouched, unlike project scope.
        assert_eq!(banned.participant.status, "active");

        cleanup_database_files(&path);
    }

    #[test]
    fn season_scope_ban_rejects_a_season_from_another_project() {
        let path = test_database_path("season_scope_ban_wrong_project");

        seed_sample_project(&path).expect("sample seed should pass");
        let result = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "season",
            Some("season_from_nowhere"),
            None,
        );

        assert!(result.is_err());

        cleanup_database_files(&path);
    }

    #[test]
    fn lifting_a_project_scope_ban_restores_active_status() {
        let path = test_database_path("lift_project_scope_ban");

        seed_sample_project(&path).expect("sample seed should pass");
        let banned = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "project",
            None,
            None,
        )
        .expect("ban should pass");

        let lifted = lift_participant_ban(&path, "project_poolaupot", &banned.ban_event.id)
            .expect("lift should pass");

        assert_eq!(lifted.status, "lifted");
        assert_eq!(lifted.participant.status, "active");
        assert!(lifted.ban_event.lifted_at.is_some());

        cleanup_database_files(&path);
    }

    #[test]
    fn lifting_a_season_scope_ban_does_not_touch_global_status() {
        let path = test_database_path("lift_season_scope_ban");

        seed_sample_project(&path).expect("sample seed should pass");
        let banned = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "season",
            Some("season_ygo_2026"),
            None,
        )
        .expect("ban should pass");

        let lifted = lift_participant_ban(&path, "project_poolaupot", &banned.ban_event.id)
            .expect("lift should pass");

        assert_eq!(lifted.participant.status, "active");
        assert!(lifted.ban_event.lifted_at.is_some());

        cleanup_database_files(&path);
    }

    #[test]
    fn lifting_an_already_lifted_ban_is_rejected() {
        let path = test_database_path("lift_already_lifted_ban");

        seed_sample_project(&path).expect("sample seed should pass");
        let banned = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "project",
            None,
            None,
        )
        .expect("ban should pass");
        lift_participant_ban(&path, "project_poolaupot", &banned.ban_event.id)
            .expect("first lift should pass");

        let second_lift = lift_participant_ban(&path, "project_poolaupot", &banned.ban_event.id);

        assert!(second_lift.is_err());

        cleanup_database_files(&path);
    }

    #[test]
    fn list_participant_bans_returns_newest_first() {
        let path = test_database_path("list_participant_bans");

        seed_sample_project(&path).expect("sample seed should pass");
        ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "season",
            Some("season_ygo_2026"),
            None,
        )
        .expect("first ban should pass");
        lift_participant_ban(
            &path,
            "project_poolaupot",
            &list_participant_bans(&path, "project_poolaupot", "participant_dragonygo")
                .expect("list should pass")[0]
                .id,
        )
        .expect("lift should pass");
        let second = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "project",
            None,
            None,
        )
        .expect("second ban should pass");

        let history = list_participant_bans(&path, "project_poolaupot", "participant_dragonygo")
            .expect("list should pass");

        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, second.ban_event.id);
        assert!(history[0].lifted_at.is_none());
        assert!(history[1].lifted_at.is_some());

        cleanup_database_files(&path);
    }

    #[test]
    fn list_active_project_ban_events_excludes_lifted_bans() {
        let path = test_database_path("list_active_project_ban_events");

        seed_sample_project(&path).expect("sample seed should pass");
        let lifted = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "season",
            Some("season_ygo_2026"),
            None,
        )
        .expect("first ban should pass");
        lift_participant_ban(&path, "project_poolaupot", &lifted.ban_event.id)
            .expect("lift should pass");
        let active = ban_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "project",
            None,
            None,
        )
        .expect("second ban should pass");

        let events =
            list_active_project_ban_events(&path, "project_poolaupot").expect("list should pass");

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, active.ban_event.id);

        cleanup_database_files(&path);
    }

    #[test]
    fn join_participant_to_queue_creates_an_entry_for_a_manual_participant() {
        let path = test_database_path("join_participant_to_queue_creates_an_entry");

        seed_sample_project(&path).expect("sample seed should pass");
        let result = join_participant_to_queue(&path, "project_poolaupot", "participant_rook")
            .expect("join should pass");

        assert_eq!(result.status, "joined");
        let entry = result.queue_entry.expect("a queue entry should be created");
        assert_eq!(entry.participant_id, "participant_rook");
        assert_eq!(entry.source, "manual");
        assert_eq!(entry.state, "active");

        cleanup_database_files(&path);
    }

    #[test]
    fn join_participant_to_queue_is_idempotent_when_already_queued() {
        let path = test_database_path("join_participant_to_queue_idempotent");

        seed_sample_project(&path).expect("sample seed should pass");
        let first = join_participant_to_queue(&path, "project_poolaupot", "participant_rook")
            .expect("first join should pass");
        let second = join_participant_to_queue(&path, "project_poolaupot", "participant_rook")
            .expect("second join should pass");

        assert_eq!(second.status, "alreadyQueued");
        assert_eq!(
            second.queue_entry.expect("entry should be returned").id,
            first.queue_entry.expect("entry should be returned").id
        );

        cleanup_database_files(&path);
    }

    #[test]
    fn join_participant_to_queue_rejects_a_non_active_participant() {
        let path = test_database_path("join_participant_to_queue_rejects_non_active");

        seed_sample_project(&path).expect("sample seed should pass");
        let result = join_participant_to_queue(&path, "project_poolaupot", "participant_vega")
            .expect("call should not error, just report blocked");

        assert_eq!(result.status, "participantBlocked");
        assert!(result.queue_entry.is_none());

        cleanup_database_files(&path);
    }

    #[test]
    fn suspend_participant_sets_status_and_records_the_penalty() {
        let path = test_database_path("suspend_participant_sets_status");

        seed_sample_project(&path).expect("sample seed should pass");
        let result = suspend_participant(&path, "project_poolaupot", "participant_iris", -1)
            .expect("suspension should pass");

        assert_eq!(result.status, "suspended");
        assert_eq!(result.participant.status, "suspended");
        assert_eq!(result.suspension.penalty_points, -1);
        assert!(result.suspension.lifted_at.is_none());

        cleanup_database_files(&path);
    }

    #[test]
    fn suspend_participant_rejects_a_positive_penalty() {
        let path = test_database_path("suspend_participant_rejects_positive_penalty");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = suspend_participant(&path, "project_poolaupot", "participant_iris", 1)
            .expect_err("a positive penalty should be rejected");

        assert!(error
            .to_string()
            .contains("penalty points must be zero or negative"));

        cleanup_database_files(&path);
    }

    #[test]
    fn lift_all_active_suspensions_restores_active_status_but_keeps_penalty_points() {
        let path = test_database_path("lift_all_active_suspensions");

        seed_sample_project(&path).expect("sample seed should pass");
        suspend_participant(&path, "project_poolaupot", "participant_iris", -1)
            .expect("suspension with penalty should pass");
        suspend_participant(&path, "project_poolaupot", "participant_rook", 0)
            .expect("plain suspension should pass");

        let restored =
            lift_all_active_suspensions(&path, "project_poolaupot").expect("lifting should pass");
        assert_eq!(restored.len(), 2);
        assert!(restored
            .iter()
            .all(|participant| participant.status == "active"));

        let participants =
            list_project_participants(&path, "project_poolaupot").expect("list should pass");
        let iris = participants
            .iter()
            .find(|participant| participant.id == "participant_iris")
            .expect("iris should still exist");
        let rook = participants
            .iter()
            .find(|participant| participant.id == "participant_rook")
            .expect("rook should still exist");

        assert_eq!(iris.status, "active");
        // The eligibility exclusion is lifted, but the point penalty is
        // permanent -- it stays recorded even after the suspension ends.
        assert_eq!(iris.penalty_points, -1);
        assert_eq!(rook.status, "active");
        assert_eq!(rook.penalty_points, 0);

        cleanup_database_files(&path);
    }

    #[test]
    fn create_duel_rule_and_list_project_duel_rules_round_trip() {
        let path = test_database_path("create_duel_rule_round_trip");

        seed_sample_project(&path).expect("sample seed should pass");
        let created = create_duel_rule(
            &path,
            "project_poolaupot",
            "Best of 1",
            Some("Un seul jeu, pas de side deck."),
        )
        .expect("creating a rule should pass");

        assert_eq!(created.name, "Best of 1");
        assert_eq!(
            created.description.as_deref(),
            Some("Un seul jeu, pas de side deck.")
        );

        let rules =
            list_project_duel_rules(&path, "project_poolaupot").expect("listing should pass");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].id, created.id);

        cleanup_database_files(&path);
    }

    #[test]
    fn create_duel_rule_rejects_an_empty_name() {
        let path = test_database_path("create_duel_rule_rejects_empty_name");

        seed_sample_project(&path).expect("sample seed should pass");
        let error = create_duel_rule(&path, "project_poolaupot", "   ", None)
            .expect_err("an empty name should be rejected");

        assert!(error.to_string().contains("rule name cannot be empty"));

        cleanup_database_files(&path);
    }

    #[test]
    fn delete_duel_rule_removes_it_and_rejects_an_unknown_id() {
        let path = test_database_path("delete_duel_rule");

        seed_sample_project(&path).expect("sample seed should pass");
        let created = create_duel_rule(&path, "project_poolaupot", "Best of 3", None)
            .expect("creating a rule should pass");

        delete_duel_rule(&path, "project_poolaupot", &created.id)
            .expect("deleting an existing rule should pass");
        let rules =
            list_project_duel_rules(&path, "project_poolaupot").expect("listing should pass");
        assert!(rules.is_empty());

        let error = delete_duel_rule(&path, "project_poolaupot", &created.id)
            .expect_err("deleting an already-deleted rule should fail");
        assert!(error.to_string().contains("duel rule"));

        cleanup_database_files(&path);
    }

    #[test]
    fn opening_a_participation_queue_creates_one_when_none_exists() {
        let path = test_database_path("open_participation_queue_creates");

        seed_sample_project(&path).expect("sample seed should pass");
        let opened =
            open_participation_queue(&path, "project_poolaupot").expect("open should pass");

        assert_eq!(opened.state, "open");
        assert_eq!(opened.season_id, "season_ygo_2026");
        assert!(!opened.queue_id.is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn closing_then_reopening_a_participation_queue_reuses_it() {
        let path = test_database_path("close_reopen_participation_queue");

        seed_sample_project(&path).expect("sample seed should pass");
        let opened =
            open_participation_queue(&path, "project_poolaupot").expect("open should pass");
        let closed =
            close_participation_queue(&path, "project_poolaupot").expect("close should pass");

        assert_eq!(closed.state, "closed");
        assert_eq!(closed.queue_id, opened.queue_id);

        let reopened =
            open_participation_queue(&path, "project_poolaupot").expect("reopen should pass");

        assert_eq!(reopened.state, "open");
        assert_eq!(reopened.queue_id, opened.queue_id);

        cleanup_database_files(&path);
    }

    #[test]
    fn closing_a_participation_queue_that_was_never_open_is_a_safe_no_op() {
        let path = test_database_path("close_participation_queue_never_open");

        seed_sample_project(&path).expect("sample seed should pass");
        let closed =
            close_participation_queue(&path, "project_poolaupot").expect("close should pass");

        assert_eq!(closed.state, "closed");

        cleanup_database_files(&path);
    }

    #[test]
    fn installation_acquisition_mode_defaults_to_direct() {
        let path = test_database_path("acquisition_mode_default");

        seed_sample_project(&path).expect("sample seed should pass");
        let mode = get_installation_acquisition_mode(&path).expect("read should pass");

        assert_eq!(mode, "direct");

        cleanup_database_files(&path);
    }

    #[test]
    fn installation_acquisition_mode_round_trips() {
        let path = test_database_path("acquisition_mode_round_trip");

        seed_sample_project(&path).expect("sample seed should pass");
        set_installation_acquisition_mode(&path, "streamerbot").expect("set should pass");
        let mode = get_installation_acquisition_mode(&path).expect("read should pass");

        assert_eq!(mode, "streamerbot");

        cleanup_database_files(&path);
    }

    #[test]
    fn installation_acquisition_mode_rejects_unknown_values() {
        let path = test_database_path("acquisition_mode_invalid");

        seed_sample_project(&path).expect("sample seed should pass");
        let result = set_installation_acquisition_mode(&path, "obs-mock-remote");

        assert!(result.is_err());

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_rename_updates_name_and_writes_audit_event() {
        let path = test_database_path("participant_rename");

        seed_sample_project(&path).expect("sample seed should pass");
        let renamed = rename_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            " Dragon Prime ",
        )
        .expect("rename should pass");
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(renamed.status, "updated");
        assert_eq!(renamed.previous_display_name.as_deref(), Some("DragonYGO"));
        assert_eq!(renamed.participant.display_name, "Dragon Prime");
        assert_eq!(renamed.participant.normalized_game_name, "dragon prime");
        assert_eq!(participant.display_name, "Dragon Prime");
        assert!(renamed.event_id.is_some());
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_rename_reports_duplicates_without_event() {
        let path = test_database_path("participant_rename_duplicate");

        seed_sample_project(&path).expect("sample seed should pass");
        let duplicate = rename_participant(
            &path,
            "project_poolaupot",
            "participant_dragonygo",
            "mistral",
        )
        .expect("duplicate should be reported");
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should exist");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(duplicate.status, "duplicate");
        assert_eq!(duplicate.participant.display_name, "Mistral");
        assert_eq!(participant.display_name, "DragonYGO");
        assert!(duplicate.event_id.is_none());
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_delete_archives_when_related_activity_exists() {
        let path = test_database_path("participant_delete_archives_with_activity");

        seed_sample_project(&path).expect("sample seed should pass");
        let deleted =
            delete_or_archive_participant(&path, "project_poolaupot", "participant_dragonygo")
                .expect("participant should be archived");
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_dragonygo")
                .expect("participant lookup should pass")
                .expect("participant should still exist");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(deleted.status, "archived");
        assert_eq!(
            deleted
                .participant
                .as_ref()
                .expect("archived participant")
                .status,
            "archived"
        );
        assert!(deleted.related_activity_count > 0);
        assert!(deleted.event_id.is_some());
        assert_eq!(participant.status, "archived");
        assert_eq!(health.participant_count, 8);
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_delete_is_idempotent_for_already_archived_rows() {
        let path = test_database_path("participant_delete_already_archived");

        seed_sample_project(&path).expect("sample seed should pass");
        delete_or_archive_participant(&path, "project_poolaupot", "participant_dragonygo")
            .expect("first delete should archive");
        let second =
            delete_or_archive_participant(&path, "project_poolaupot", "participant_dragonygo")
                .expect("second delete should be a no-op");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(second.status, "alreadyArchived");
        assert!(second.participant.is_some());
        assert!(second.event_id.is_none());
        assert!(second.related_activity_count > 0);
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn participant_delete_removes_rows_without_related_activity() {
        let path = test_database_path("participant_delete_without_activity");

        seed_sample_project(&path).expect("sample seed should pass");
        {
            let connection = database_connection(&path);
            connection
                .execute(
                    "INSERT INTO participants
                      (id, project_id, display_name, normalized_game_name, status, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
                    rusqlite::params![
                        "participant_no_history",
                        "project_poolaupot",
                        "No History",
                        "no history",
                        "2026-08-15T02:00:00.000Z"
                    ],
                )
                .expect("participant fixture should insert");
        }

        let deleted =
            delete_or_archive_participant(&path, "project_poolaupot", "participant_no_history")
                .expect("participant should be hard-deleted");
        let participant =
            find_participant_by_id(&database_connection(&path), "participant_no_history")
                .expect("participant lookup should pass");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(deleted.status, "deleted");
        assert!(deleted.participant.is_none());
        assert_eq!(deleted.related_activity_count, 0);
        assert!(deleted.event_id.is_some());
        assert!(participant.is_none());
        assert_eq!(health.participant_count, 8);
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn official_draw_records_event_and_snapshot() {
        let path = test_database_path("official_draw_records_event_and_snapshot");

        seed_sample_project(&path).expect("sample seed should pass");
        let audit = serde_json::json!({
            "seed": "poolaupot-test-seed",
            "algorithm": "poolaupot.weighted-without-replacement.v1",
            "engineVersion": "0.1.0",
            "generatedAt": "2026-08-15T03:00:00.000Z",
            "selectedParticipantIds": ["participant_dragonygo"],
            "candidates": []
        });
        let summary = record_official_draw(&path, "project_poolaupot", audit)
            .expect("official draw should be recorded");
        let connection = database_connection(&path);
        let event_type: String = connection
            .query_row(
                "SELECT event_type FROM domain_events WHERE id = ?1",
                params![summary.event_id.as_str()],
                |row| row.get(0),
            )
            .expect("event should exist");
        let event_snapshot_id: String = connection
            .query_row(
                "SELECT json_extract(payload_json, '$.snapshotId') FROM domain_events WHERE id = ?1",
                params![summary.event_id.as_str()],
                |row| row.get(0),
            )
            .expect("event should reference snapshot");
        let snapshot_reason: String = connection
            .query_row(
                "SELECT reason FROM snapshots WHERE id = ?1",
                params![summary.snapshot_id.as_str()],
                |row| row.get(0),
            )
            .expect("snapshot should exist");
        let snapshot_event_id: String = connection
            .query_row(
                "SELECT json_extract(payload_json, '$.eventId') FROM snapshots WHERE id = ?1",
                params![summary.snapshot_id.as_str()],
                |row| row.get(0),
            )
            .expect("snapshot should reference event");
        let health = database_health(&path).expect("health should pass");

        assert_eq!(summary.status, "recorded");
        assert_eq!(summary.selected_count, 1);
        assert_eq!(event_type, "draw.completed");
        assert_eq!(event_snapshot_id, summary.snapshot_id);
        assert_eq!(snapshot_reason, "draw.official");
        assert_eq!(snapshot_event_id, summary.event_id);
        assert_eq!(
            count_rows(&connection, "snapshots").expect("snapshots should count"),
            1
        );
        assert_eq!(health.event_count, 3);

        cleanup_database_files(&path);
    }

    #[test]
    fn official_draw_audit_history_lists_persisted_snapshots() {
        let path = test_database_path("official_draw_audit_history");

        seed_sample_project(&path).expect("sample seed should pass");
        let audit = serde_json::json!({
            "seed": "poolaupot-history-seed",
            "algorithm": "poolaupot.weighted-without-replacement.v1",
            "engineVersion": "0.1.0",
            "generatedAt": "2026-08-15T03:00:00.000Z",
            "selectedParticipantIds": ["participant_dragonygo", "participant_mistral"],
            "candidates": []
        });
        let recorded = record_official_draw(&path, "project_poolaupot", audit.clone())
            .expect("official draw should be recorded");
        let history = list_official_draw_audits(&path, "project_poolaupot", 8)
            .expect("official draw history should list");

        assert_eq!(history.len(), 1);
        assert_eq!(history[0].snapshot_id, recorded.snapshot_id);
        assert_eq!(
            history[0].event_id.as_deref(),
            Some(recorded.event_id.as_str())
        );
        assert_eq!(history[0].seed.as_deref(), Some("poolaupot-history-seed"));
        assert_eq!(history[0].selected_count, 2);
        assert_eq!(
            history[0].selected_participant_ids,
            vec![
                "participant_dragonygo".to_string(),
                "participant_mistral".to_string()
            ]
        );
        assert_eq!(history[0].audit, audit);

        cleanup_database_files(&path);
    }

    #[test]
    fn official_draw_audit_export_writes_portable_json_without_secrets() {
        let path = test_database_path("official_draw_audit_export");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_audit_export_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&path).expect("sample seed should pass");
        let audit = serde_json::json!({
            "seed": "poolaupot-export-seed",
            "algorithm": "poolaupot.weighted-without-replacement.v1",
            "engineVersion": "0.1.0",
            "generatedAt": "2026-08-15T03:00:00.000Z",
            "selectedParticipantIds": ["participant_dragonygo"],
            "candidates": []
        });
        let recorded = record_official_draw(&path, "project_poolaupot", audit)
            .expect("official draw should be recorded");
        let summary = export_official_draw_audit_to_directory(
            &path,
            &export_dir,
            "project_poolaupot",
            &recorded.snapshot_id,
        )
        .expect("official draw audit export should pass");
        let payload = fs::read_to_string(&summary.path).expect("audit export should be readable");
        let value: serde_json::Value =
            serde_json::from_str(&payload).expect("audit export should be valid json");

        assert_eq!(summary.snapshot_id, recorded.snapshot_id);
        assert_eq!(
            summary.event_id.as_deref(),
            Some(recorded.event_id.as_str())
        );
        assert_eq!(summary.selected_count, 1);
        assert!(summary.path.ends_with(".poolaupot.draw-audit.json"));
        assert_eq!(value["format"], "poolaupot.official-draw-audit.export");
        assert_eq!(value["formatVersion"], 1);
        assert_eq!(value["containsSecrets"], false);
        assert_eq!(value["snapshotId"], recorded.snapshot_id);
        assert_eq!(value["eventId"], recorded.event_id);
        assert_eq!(value["seed"], "poolaupot-export-seed");
        assert_eq!(value["selectedParticipantIds"][0], "participant_dragonygo");
        assert!(value.get("oauthTokens").is_none());

        cleanup_database_files(&path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn official_draw_audit_export_can_be_listed_and_read_without_importing_project() {
        let path = test_database_path("official_draw_audit_export_read");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_audit_read_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&path).expect("sample seed should pass");
        let audit = serde_json::json!({
            "seed": "poolaupot-read-seed",
            "algorithm": "poolaupot.weighted-without-replacement.v1",
            "engineVersion": "0.1.0",
            "generatedAt": "2026-08-15T03:00:00.000Z",
            "selectedParticipantIds": ["participant_mistral"],
            "candidates": []
        });
        let recorded = record_official_draw(&path, "project_poolaupot", audit)
            .expect("official draw should be recorded");
        export_official_draw_audit_to_directory(
            &path,
            &export_dir,
            "project_poolaupot",
            &recorded.snapshot_id,
        )
        .expect("official draw audit export should pass");
        let exports =
            list_official_draw_audit_exports(&export_dir).expect("audit exports should list");
        let opened =
            read_official_draw_audit_export_from_directory(&export_dir, &exports[0].file_name)
                .expect("audit export should open read-only");

        assert_eq!(exports.len(), 1);
        assert!(exports[0].file_name.ends_with(".poolaupot.draw-audit.json"));
        assert_eq!(opened.snapshot_id, recorded.snapshot_id);
        assert_eq!(opened.event_id.as_deref(), Some(recorded.event_id.as_str()));
        assert_eq!(opened.seed.as_deref(), Some("poolaupot-read-seed"));
        assert_eq!(opened.selected_count, 1);
        assert_eq!(opened.selected_participant_ids, vec!["participant_mistral"]);
        assert_eq!(
            database_health(&path)
                .expect("health should pass")
                .event_count,
            3
        );

        cleanup_database_files(&path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn official_draw_rejects_empty_selection_without_audit_rows() {
        let path = test_database_path("official_draw_rejects_empty_selection");

        seed_sample_project(&path).expect("sample seed should pass");
        let audit = serde_json::json!({
            "seed": "poolaupot-test-seed",
            "algorithm": "poolaupot.weighted-without-replacement.v1",
            "engineVersion": "0.1.0",
            "generatedAt": "2026-08-15T03:00:00.000Z",
            "selectedParticipantIds": [],
            "candidates": []
        });
        let error = record_official_draw(&path, "project_poolaupot", audit)
            .expect_err("empty selection should be rejected");
        let connection = database_connection(&path);
        let health = database_health(&path).expect("health should pass");

        assert!(error.to_string().contains("at least one participant"));
        assert_eq!(
            count_rows(&connection, "snapshots").expect("snapshots should count"),
            0
        );
        assert_eq!(health.event_count, 2);

        cleanup_database_files(&path);
    }

    #[test]
    fn export_writes_portable_project_without_secrets() {
        let path = test_database_path("export_writes_portable_project_without_secrets");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_export_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&path).expect("sample seed should pass");
        let summary = export_project_to_directory(&path, &export_dir, "project_poolaupot")
            .expect("export should pass");
        let payload = fs::read_to_string(&summary.path).expect("export file should be readable");
        let value: serde_json::Value =
            serde_json::from_str(&payload).expect("export should be valid json");

        assert_eq!(summary.participant_count, 8);
        assert_eq!(summary.event_count, 2);
        assert_eq!(value["containsSecrets"], false);
        assert_eq!(
            value["participants"]
                .as_array()
                .expect("participants")
                .len(),
            8
        );
        assert_eq!(value["matches"].as_array().expect("matches").len(), 3);
        assert_eq!(
            value["automationRules"]
                .as_array()
                .expect("automation rules")
                .len(),
            5
        );
        assert!(value.get("oauthTokens").is_none());
        assert!(value.get("obsCredentials").is_none());

        cleanup_database_files(&path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn project_template_export_excludes_all_historical_data() {
        let path = test_database_path("project_template_export_excludes_history");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_template_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&path).expect("sample seed should pass");
        let summary = export_project_template_to_directory(&path, &export_dir, "project_poolaupot")
            .expect("template export should pass");

        assert_eq!(summary.template_name, "PoolAuPot");

        let value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&summary.path).expect("template should read"))
                .expect("template should parse");

        // Structurally impossible to smuggle history in -- ProjectTemplate
        // has no field for any of these -- but assert on the actual file
        // contents anyway, not just the Rust type.
        for excluded_key in [
            "participants",
            "matches",
            "queueEntries",
            "domainEvents",
            "snapshots",
            "platformIdentities",
            "assetLinks",
        ] {
            assert!(
                value.get(excluded_key).is_none(),
                "template should not include {excluded_key}"
            );
        }
        assert_eq!(value["season"]["configuration"]["joinCommand"], "!join");
        assert_eq!(value["automationRules"].as_array().unwrap().len(), 5);

        cleanup_database_files(&path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn project_template_import_creates_an_independent_project_with_no_history() {
        let path = test_database_path("project_template_import_creates_project");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_template_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&path).expect("sample seed should pass");
        let export_summary =
            export_project_template_to_directory(&path, &export_dir, "project_poolaupot")
                .expect("template export should pass");
        let templates = list_project_templates(&export_dir).expect("templates should list");
        assert_eq!(templates.len(), 1);

        let file_name = std::path::Path::new(&export_summary.path)
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        let imported = import_project_template_from_directory(
            &path,
            &export_dir,
            &file_name,
            "Championnat printemps 2027",
        )
        .expect("template import should pass");

        assert_eq!(imported.status, "created");
        assert_eq!(imported.project_name, "Championnat printemps 2027");
        assert_ne!(imported.project_id, "project_poolaupot");
        assert_eq!(imported.automation_rule_count, 5);

        let projects = list_projects(&path).expect("projects should list");
        assert_eq!(
            projects.len(),
            2,
            "the original seeded project plus the new one"
        );
        let new_project = projects
            .iter()
            .find(|project| project.id == imported.project_id)
            .expect("the new project should be in the list");
        assert_eq!(new_project.participant_count, 0);
        assert_eq!(
            new_project.event_count, 1,
            "only project.created_from_template"
        );

        let new_project_rules = get_project_automation_rules(&path, &imported.project_id)
            .expect("new project's automation rules should load");
        assert_eq!(new_project_rules.rule_count, 5);
        assert_eq!(new_project_rules.enabled_count, 3);

        let new_project_matches = list_project_matches(&path, &imported.project_id)
            .expect("new project's matches should list");
        assert!(new_project_matches.is_empty());

        // Running the same template again creates a second, independent
        // project rather than colliding or being treated as "already
        // present" the way a full export/import would be.
        let imported_again = import_project_template_from_directory(
            &path,
            &export_dir,
            &file_name,
            "Championnat printemps 2027",
        )
        .expect("importing the same template twice should pass");
        assert_ne!(imported_again.project_id, imported.project_id);

        cleanup_database_files(&path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn project_template_import_rejects_an_empty_project_name() {
        let path = test_database_path("project_template_import_rejects_empty_name");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_template_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&path).expect("sample seed should pass");
        let export_summary =
            export_project_template_to_directory(&path, &export_dir, "project_poolaupot")
                .expect("template export should pass");
        let file_name = std::path::Path::new(&export_summary.path)
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        let error = import_project_template_from_directory(&path, &export_dir, &file_name, "   ")
            .expect_err("an empty project name should be rejected");

        assert!(matches!(error, StorageError::InvalidInput(_)));

        cleanup_database_files(&path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn create_project_makes_a_brand_new_empty_project_with_one_season() {
        let path = test_database_path("create_project_makes_empty_project");

        let created = create_project(&path, "Championnat ouvert Yu-Gi-Oh! 2026", "Saison 1")
            .expect("project creation should pass");

        assert_eq!(created.project_name, "Championnat ouvert Yu-Gi-Oh! 2026");

        let projects = list_projects(&path).expect("projects should list");
        assert_eq!(projects.len(), 1);
        let project = &projects[0];
        assert_eq!(project.id, created.project_id);
        assert_eq!(project.name, "Championnat ouvert Yu-Gi-Oh! 2026");
        assert_eq!(project.participant_count, 0);
        assert_eq!(project.season_count, 1);
        assert_eq!(project.event_count, 1, "only project.created");

        let seasons =
            list_project_seasons(&path, &created.project_id).expect("seasons should list");
        assert_eq!(seasons.len(), 1);
        assert_eq!(seasons[0].id, created.season_id);
        assert_eq!(seasons[0].name, "Saison 1");

        let matches =
            list_project_matches(&path, &created.project_id).expect("matches should list");
        assert!(matches.is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn create_project_rejects_an_empty_project_name() {
        let path = test_database_path("create_project_rejects_empty_name");

        let error = create_project(&path, "   ", "Saison 1")
            .expect_err("an empty project name should be rejected");

        assert!(matches!(error, StorageError::InvalidInput(_)));
        assert!(list_projects(&path)
            .expect("projects should list")
            .is_empty());

        cleanup_database_files(&path);
    }

    #[test]
    fn create_project_defaults_the_season_name_when_left_blank() {
        let path = test_database_path("create_project_defaults_season_name");

        let created =
            create_project(&path, "Ligue amicale", "   ").expect("project creation should pass");
        let seasons =
            list_project_seasons(&path, &created.project_id).expect("seasons should list");

        assert_eq!(seasons.len(), 1);
        assert_eq!(seasons[0].name, "Saison 1");

        cleanup_database_files(&path);
    }

    #[test]
    fn export_can_be_listed_and_imported_into_empty_database() {
        let source_path = test_database_path("export_roundtrip_source");
        let restore_path = test_database_path("export_roundtrip_restore");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_export_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&source_path).expect("sample seed should pass");
        export_project_to_directory(&source_path, &export_dir, "project_poolaupot")
            .expect("export should pass");

        let exports = list_project_exports(&export_dir).expect("exports should be listed");
        assert_eq!(exports.len(), 1);

        let imported =
            import_project_export_from_directory(&restore_path, &export_dir, &exports[0].file_name)
                .expect("import should pass");
        let health = database_health(&restore_path).expect("restored db should open");
        let restored_matches = list_project_matches(&restore_path, "project_poolaupot")
            .expect("restored matches should list");
        let restored_automation_rules =
            get_project_automation_rules(&restore_path, "project_poolaupot")
                .expect("restored automation rules should list");
        let already_present =
            import_project_export_from_directory(&restore_path, &export_dir, &exports[0].file_name)
                .expect("second import should not overwrite");

        assert_eq!(imported.status, "imported");
        assert_eq!(already_present.status, "alreadyPresent");
        assert_eq!(health.project_count, 1);
        assert_eq!(health.season_count, 1);
        assert_eq!(health.participant_count, 8);
        assert_eq!(health.event_count, 2);
        assert_eq!(restored_matches.len(), 3);
        assert_eq!(restored_automation_rules.rule_count, 5);
        assert_eq!(restored_automation_rules.enabled_count, 3);

        cleanup_database_files(&source_path);
        cleanup_database_files(&restore_path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[test]
    fn import_refuses_exports_marked_as_containing_secrets() {
        let source_path = test_database_path("import_refuses_secret_source");
        let restore_path = test_database_path("import_refuses_secret_restore");
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_export_{}", uuid::Uuid::new_v4()));

        seed_sample_project(&source_path).expect("sample seed should pass");
        let summary = export_project_to_directory(&source_path, &export_dir, "project_poolaupot")
            .expect("export should pass");
        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&summary.path).expect("export should read"))
                .expect("export should parse");
        value["containsSecrets"] = serde_json::Value::Bool(true);
        fs::write(
            &summary.path,
            serde_json::to_vec_pretty(&value).expect("json should write"),
        )
        .expect("export should be overwritten");

        let exports = list_project_exports(&export_dir).expect("exports should be listed");
        let error =
            import_project_export_from_directory(&restore_path, &export_dir, &exports[0].file_name)
                .expect_err("secret export should be refused");

        assert!(error.to_string().contains("containing secrets"));

        cleanup_database_files(&source_path);
        cleanup_database_files(&restore_path);
        let _ = fs::remove_dir_all(export_dir);
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct FakeDiagnosticsBundle {
        app_version: String,
        participant_count: i64,
    }

    #[test]
    fn diagnostics_bundle_can_be_written_and_listed() {
        let export_dir =
            std::env::temp_dir().join(format!("poolaupot_diagnostics_{}", uuid::Uuid::new_v4()));
        let bundle = FakeDiagnosticsBundle {
            app_version: "0.1.0".to_string(),
            participant_count: 8,
        };

        let summary =
            write_diagnostics_bundle_to_directory(&export_dir, "2026-08-18T10-00-00.000Z", &bundle)
                .expect("writing a diagnostics bundle should pass");
        assert!(summary.file_name.starts_with("diagnostics-"));
        assert!(summary.file_name.ends_with(".json"));
        assert!(summary.bytes > 0);

        let listed = list_diagnostics_bundles(&export_dir).expect("bundles should list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].file_name, summary.file_name);

        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&summary.path).expect("bundle should read"))
                .expect("bundle should parse as json");
        assert_eq!(written["appVersion"], "0.1.0");
        assert_eq!(written["participantCount"], 8);

        let _ = fs::remove_dir_all(export_dir);
    }

    fn test_database_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("poolaupot_{name}_{}.sqlite3", uuid::Uuid::new_v4()))
    }

    fn cleanup_database_files(path: &Path) {
        for suffix in ["", "-wal", "-shm"] {
            let file = PathBuf::from(format!("{}{}", path.display(), suffix));
            let _ = fs::remove_file(file);
        }
    }

    fn database_connection(path: &Path) -> Connection {
        open_initialized_connection(path).expect("database should open")
    }
}
