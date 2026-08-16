# Leaderboard

PoolAuPot computes leaderboard rows from participants and completed matches.

## Scoring

Default points:
- win: 3
- draw: 1
- loss: 0
- forfeit penalty: -1 applied to the losing participant

Pending and voided matches are ignored.

## Tie-Breakers

Projects store leaderboard settings in `projects.configuration_json` under `leaderboard`.

Default order:

```json
{
  "tieBreakers": ["points", "wins", "winRate", "played", "name"]
}
```

Supported criteria:
- `points`
- `wins`
- `winRate`
- `played`
- `draws`
- `losses`
- `name`

Numeric criteria sort descending except `losses`, which sorts ascending. `name` sorts ascending in French locale. Duplicate criteria are removed and stable fallbacks are appended automatically.

## Still Pending

- Per-season scoring profiles.
- Custom point values from the UI.
- Full leaderboard replay from domain events instead of latest match rows.
