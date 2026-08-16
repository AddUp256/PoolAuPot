# Architecture PoolAuPot

## Intent

PoolAuPot is designed as a local-first desktop application. The first implementation keeps the business rules in TypeScript modules so they can be tested without the UI. The native Tauri layer is present from the start and will progressively host secure storage, SQLite access, filesystem import/export and OS integrations.

## Layers

- Domain: participants, identity links, draw rules, dice rolls, leaderboards, chat commands, automation validation, project readiness, event types.
- Persistence: SQLite migrations, project snapshots, portable exports and project-level configuration including leaderboard and automation rules.
- Sync: event journal exchange, conflict detection and manual resolution queues.
- Integrations: Twitch, YouTube, OBS, Streamer.bot and Mix It Up behind adapters. Chat ingestion starts with a mock adapter that feeds the same parser planned for live messages; OBS automation starts with a mock scene/source catalog, mock effect journal, dispatch preflight, local receipt batches and readiness checklist before any WebSocket connection is trusted.
- API: local commands between the UI and native services.
- UI: setup assistant, administration surfaces, stream dock and public views.
- Security: OS keychain for secrets, redacted logs and export filtering.
- Audit: append-only domain events and reproducible draw/dice metadata.

## Event Journal

The event journal is the shared backbone for local audit, offline operation and future multi-organizer sync. It must store who did what, when, from which installation and against which project/season. Ambiguous conflicts are detected and kept inspectable instead of being silently overwritten.

## Current Technical Stack

- Tauri 2 for the desktop shell.
- React + TypeScript for the UI.
- Vitest for domain tests.
- Rust command surface prepared in `src-tauri`.
- SQLite local persistence in the Tauri layer, with append-only migrations.

## Near-Term Boundaries

The frontend may preview state and call domain helpers, but critical business decisions must move behind a stable service boundary before real data is trusted. Secrets never belong in frontend state, SQLite rows, project exports or diagnostic bundles.

## Local Storage

The SQLite schema stores projects, seasons, participants, platform identities, participation queues, queue entries, matches, automation rules, snapshots and domain events. See [local-storage.md](local-storage.md).
