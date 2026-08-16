# Participants

Phase 2 starts with manual participant creation backed by SQLite.

## Manual Creation

The Tauri command `create_manual_participant`:
- trims the display name;
- normalizes the game name with the project rules;
- refuses empty names;
- detects duplicates inside the same project before insert;
- inserts an active participant when no duplicate exists;
- writes a `participant.registered` event in `domain_events`;
- updates the parent project timestamp.

Duplicate attempts return `duplicate` and do not create an audit event.

## Normalization Rules

The Tauri command `get_project_normalization_settings` returns the project-level rules used by manual creation, CSV preview/import, rename and identity-link review.

The Tauri command `update_project_normalization_settings` supports:
- Unicode mode: `none`, `NFC`, `NFD`, `NFKC`, `NFKD`;
- case-sensitive or lowercase matching;
- trim whitespace on/off;
- ignored separators.

Changing rules recalculates existing `participants.normalized_game_name` values in one transaction and writes `configuration.changed`. If the new rules would merge two existing participants into the same normalized name, the command returns `conflict` and leaves participant rows unchanged.

## CSV Import

The Tauri command `preview_participant_csv`:
- accepts CSV text with a supported name header such as `PseudoInGame`, `displayName`, `name`, `nom`, `player` or `joueur`;
- falls back to the first column when no known header is present;
- ignores blank rows;
- classifies each row as `create`, `duplicateExisting`, `duplicateCsv` or `invalid`;
- uses the same project normalization rules as manual creation.

The Tauri command `import_participant_csv` rebuilds the preview, inserts only `create` rows in one transaction, writes one `participant.registered` event per created participant and returns an `importBatchId` for rollback. Duplicate or invalid rows are left untouched.

The Tauri command `rollback_participant_csv_import` removes participants created by one CSV import batch when they have no activity beyond their original CSV registration event. If any imported participant already has identities, queue entries, link requests, snapshots or later audit events, rollback returns `blocked` and leaves the batch untouched. A successful rollback writes `participant.csv_import.rolled_back`.

## Identity Link Review

The Tauri command `request_identity_link` handles a platform identity before live chat adapters exist:
- if the platform/stable id is already linked, it returns `alreadyLinked`;
- if the incoming pseudo matches an existing normalized game name, it creates a pending `identity_link_requests` row and writes `identity.link.requested`;
- if there is already a pending request for the same platform/stable id, it returns `pendingExisting` without writing another event;
- if no participant matches, it creates and links a new participant, writing `participant.registered` and `identity.linked`.

The Tauri command `resolve_identity_link_request` approves or rejects a pending request. Approval inserts a `platform_identities` row and writes `identity.link.approved`; rejection writes `identity.link.rejected`.

Pending requests are included in project exports and count as participant activity, so affected participants are archived instead of hard-deleted.

## Status Changes

The Tauri command `update_participant_status` supports:
- `active`;
- `deregistered`;
- `banned`;
- `archived`.

Status changes are non-destructive. A changed status writes `participant.status.changed` with previous and next status in the event payload. Re-applying the same status returns `unchanged` and does not create a new audit event.

## PseudoInGame Rename

The Tauri command `rename_participant`:
- trims the new display name;
- normalizes it with the same project rules as manual creation;
- refuses empty values;
- blocks the rename if another participant already owns the normalized name;
- allows case/display-only changes for the same participant;
- writes `participant.display_name.changed` with previous and next display/normalized values.

Duplicate attempts return `duplicate` with the conflicting participant and do not create an audit event.

## Deletion Guard

The Tauri command `delete_or_archive_participant` is intentionally conservative:
- participants with related identities, queue entries, events or snapshots are archived instead of hard-deleted;
- already archived participants return `alreadyArchived` without writing another event;
- participants with no related activity are removed from `participants`;
- every real change writes either `participant.archived_for_deletion` or `participant.deleted`.

The UI exposes this through a single retirer action. Storage remains the source of truth for whether the action becomes an archive or a hard delete.

## Current Limits

- Manual creation does not attach platform identities yet, but identity review can link Twitch/YouTube identities.
- CSV import currently uses pasted CSV text in the participant panel. Native file picking remains pending.
- Live chat adapters still need to feed this review flow automatically.
