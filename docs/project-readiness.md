# Project Readiness

PoolAuPot now has a local pre-live readiness report. It is the first slice of the future project-wide "Vérifier le projet" workflow.

## Current Checks

`buildProjectReadinessReport` aggregates:

- SQLite persistence and local project availability;
- enabled chat sources and readable mock/live state;
- draw eligibility against the selected draw count;
- leaderboard rows and completed match availability;
- automation readiness.

Each check is classified as:

- `ready`;
- `warning`;
- `pending`;
- `blocked`.

The global report is:

- `ready` when every check is ready;
- `attention` when checks are pending or warning-only;
- `blocked` when at least one critical check blocks live usage.

## UI Surface

The top health strip shows a compact pre-live status.

The setup assistant shows the detailed checklist so an organizer can quickly see what still needs attention before a session.

This report is diagnostic only. It does not mutate project data, open integrations, sync with a server or execute automation.

## Next Boundaries

- Add command-template checks once automatic chat messages are persisted.
- Add conflict and sync checks once multi-organizer sync begins.
- Add project permission checks once roles are implemented.
- Add media file existence checks once local media libraries are persisted.
