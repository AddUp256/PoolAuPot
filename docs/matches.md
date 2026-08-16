# Match Results

PoolAuPot persists local matches in SQLite and records result corrections in the event journal.

## Current Behavior

- Seeded local projects create three sample matches.
- `list_project_matches` returns the latest stored match rows with participant display names.
- `record_match_result` supports `win`, `draw`, `forfeit`, `voided` and `pending` result types.
- A forfeit stores both the winner and the forfeiting participant.
- Every changed result writes a `match.result.recorded` event with previous and next winner, status, result type and forfeit participant values.
- `undo_match_result` restores the previous state from the latest `match.result.recorded` event for that match and writes a new audit event with `undoOfEventId`.
- Repeating the same result returns `unchanged` and does not create a duplicate audit event.
- Project export/import includes matches and remains compatible with older exports that do not contain a `matches` section or v4 result-type columns.

## Leaderboard

The React leaderboard uses persisted local participants and completed local matches when a SQLite project exists. Pending and voided matches are excluded from the persisted leaderboard calculation. Draws use draw points, and forfeits apply the configured forfeit penalty to the losing participant.

## Still Pending

- Undo for other reversible operations.
- Full leaderboard replay from domain events instead of latest match rows.
