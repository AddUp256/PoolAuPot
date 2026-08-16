# Draws and Audit

PoolAuPot separates draw simulation from official draw recording.

## In-Memory Draw Runs

The TypeScript draw engine still owns preview and execution rules:
- eligibility explanations;
- weighted candidate order;
- deterministic seeded random selection;
- blocked draw reasons.

These runs update the local UI audit feed immediately.

Test draws use a dedicated `draw.tested` UI event and do not write SQLite audit rows. Blocked runs use `draw.blocked` in the UI feed.

## Structured Secondary Draws

The draw engine also supports structured plans made of named blocks.

Current presets:
- `Principal + remplaçant`: two participants for the main table, then one replacement.
- `Feature + bonus`: two participants for a feature match, then one bonus stream slot.
- `Podium`: first, second and third choice blocks.

Structured draws reuse the same eligibility and weight preview as simple draws. Selection is global without replacement: a participant selected in an earlier block is removed before the next block is drawn.

Structured audit payloads keep the flattened `selectedParticipantIds` for compatibility and add `structuredPlan.blocks` for block-level replay.

## Official Draw Persistence

Completed official draws can now be recorded by the Tauri/Rust storage layer with `record_official_draw`.

For each completed draw, SQLite receives:
- one `domain_events` row with `event_type = draw.completed`;
- one `snapshots` row with `reason = draw.official`;
- a cross-reference between the event payload and snapshot payload;
- the full draw audit payload, including seed and selected participant ids.

Blocked draws are not persisted by this command. The storage layer rejects official draw audits that do not include a seed or that select zero participants.

## Official Draw History

The app can now read recent official draw audits back from SQLite with `list_official_draw_audits`.

The draw panel displays the latest persisted official draws after startup or refresh:
- selected participant ids mapped back to known participant names;
- the persisted seed or snapshot suffix;
- the local creation timestamp.

Selecting an official draw opens its replay summary:
- seed, eligible candidate count and total eligible weight;
- structured blocks when the original audit used a structured plan;
- selected participants first;
- saved candidate weights, weight breakdowns and exclusion messages from the original audit.

## Portable Audit Export

The selected official draw can be exported as a standalone JSON file with `export_official_draw_audit_to_app_data`.

File suffix:

```text
.poolaupot.draw-audit.json
```

Export format:

```json
{
  "format": "poolaupot.official-draw-audit.export",
  "formatVersion": 1,
  "containsSecrets": false,
  "snapshotId": "snapshot_...",
  "eventId": "event_...",
  "selectedParticipantIds": [],
  "audit": {}
}
```

The export keeps the full draw audit and excludes OAuth tokens, OBS credentials, local logs and other integration secrets.

## Read-Only Audit Opening

Exported audit files can be listed and opened from the app data `exports` directory without importing a project backup.

Opening an audit export:
- validates the `.poolaupot.draw-audit.json` suffix;
- validates format name, format version and `containsSecrets: false`;
- checks that the exported selected participant ids match the embedded audit payload;
- shows the same replay detail panel with a read-only badge.

## Current Limits

- The first UI path records completed draws against the first local project.
- The dock and draw panel now expose separate test and official actions.
- Structured secondary draws, audit history, candidate-level details, standalone audit export and read-only audit opening are available; full application-state restoration remains planned for the rest of Phase 3.
