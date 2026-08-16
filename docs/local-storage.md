# Local Storage

PoolAuPot uses a local SQLite database managed by the Tauri/Rust layer.

## Database

Default filename:

```text
poolaupot.sqlite3
```

The file is created in the application data directory selected by Tauri for the current operating system.

## Current Schema Version

`5`

Version 1 creates:
- `schema_migrations`
- `installations`
- `projects`
- `seasons`
- `participants`
- `platform_identities`
- `participation_queues`
- `queue_entries`
- `domain_events`
- `snapshots`

Version 2 adds:
- `identity_link_requests`

Version 3 adds:
- `matches`

Version 4 adds match result columns:
- `matches.result_type`
- `matches.forfeit_participant_id`

Version 5 adds:
- `automation_rules`

Project `configuration_json` also stores:
- `gameNameNormalization`, the project-level rules used to normalize participant names before duplicate checks.
- `leaderboard`, the ordered tie-breakers used to sort leaderboard rows.

## Migration Rules

- Migrations must be append-only.
- Every schema change must add a migration and a test.
- Migration execution must be idempotent.
- Existing project data must not be discarded during app updates.

## Event Journal

`domain_events` is the durable base for audit and future synchronization. Events include project, season, actor, installation, occurrence time, payload JSON and sync state.

Completed official draws are written as `draw.completed` events. Each recorded draw also creates a paired `snapshots` row with `reason = draw.official`, so the full draw audit can be replayed from either the event journal or the snapshot stream.

`list_official_draw_audits` reads the latest official draw snapshots back into UI summaries. This is the first replay surface; reconstructing full application state from snapshots is still future work.

`export_official_draw_audit_to_app_data` writes a standalone `.poolaupot.draw-audit.json` file in the app data `exports` directory. These files are audit artifacts only and are not imported as full project backups.

`list_official_draw_audit_exports` and `read_official_draw_audit_export_from_app_data` provide a read-only verification path for those audit artifacts. The reader does not write SQLite rows.

Match results are stored in `matches`. `record_match_result` updates the durable row and writes a `match.result.recorded` event containing before/after winner, status, result type and forfeit participant values. `undo_match_result` reads the latest matching audit event, restores the previous values and writes a new `match.result.recorded` event with `undoOfEventId`. Replaying the full leaderboard from events is still future work; the current UI reads the latest match rows directly.

Leaderboard tie-breaker changes update `projects.configuration_json` and write a `configuration.changed` event with `scope = leaderboard`.

Automation rule changes replace the project's `automation_rules` rows in one transaction and write an `automation.rules.changed` event. Rule payloads are validated for supported triggers/action kinds and rejected when they contain secret-like fields.

Mocked chat commands can now write local rows through `apply_chat_command`. `!inscription` creates or links platform identities, `!join` creates the default open chat queue when needed and inserts an active queue entry, and `!leave` closes the active entry. Applied chat actions are journaled with platform, stable platform identity, source message id and raw text. Ambiguous same-name identities remain pending review and do not enter the queue until approved.

## Portable Export

The first export command writes a JSON file in the app data `exports` directory:

```text
<project-name>-<project-id>-<timestamp>.poolaupot.json
```

Export format:

```json
{
  "format": "poolaupot.project.export",
  "formatVersion": 1,
  "containsSecrets": false,
  "project": {},
  "seasons": [],
  "participants": [],
  "platformIdentities": [],
  "identityLinkRequests": [],
  "participationQueues": [],
  "queueEntries": [],
  "matches": [],
  "automationRules": [],
  "domainEvents": [],
  "snapshots": []
}
```

## Import and Restore

The first import command reads only from the app data `exports` directory. It refuses:
- file names containing path components;
- files not ending in `.poolaupot.json`;
- unsupported format names or versions;
- exports created with a newer schema version;
- exports marked with `containsSecrets: true`;
- records that point to another project than the exported project.

When the project already exists locally, import returns `alreadyPresent` and does not overwrite existing rows.

This is a safe restore foundation, not yet a complete user-facing merge tool. Conflict-aware import and external file picker support will come later.

## Secrets

SQLite stores project data and audit metadata only. OAuth tokens, OBS credentials and third-party secrets belong in OS secure storage, not in this database.
