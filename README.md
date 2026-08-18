# PoolAuPot

PoolAuPot is a local-first tournament and stream-operations application for projects, seasons, participants, weighted draws, dice rolls, leaderboards and future chat/OBS automation.

The repository starts with a Tauri 2 + React + TypeScript foundation. Business rules live in testable TypeScript modules first, while the native shell is prepared for secure local storage, SQLite, sync and OS integrations.

## Current Scope

- React prototype for the stream dock, setup assistant, draw preview, participants, leaderboard and audit feed.
- Deterministic weighted draw engine with explanations and audit metadata.
- Dice expression engine for simple and advanced expressions such as `2d6`, `4d6kh3`, `2d20kh1`, `6d6>=5` and `1d6!+2`.
- Participant identity normalization utilities.
- SQLite local storage with initial migrations and portable project export.
- Manual participant creation with duplicate detection and audit events.
- Separate test and official draw actions; simple or structured secondary draws persist as SQLite audit events and snapshots, reappear with replay details, export as standalone audit JSON, and reopen read-only for verification.
- SQLite-backed match results, draws, forfeits and voided matches feed the local leaderboard, with persisted tie-breakers, journaled corrections and match-result undo.
- Mocked Twitch/YouTube chat command parsing for `!inscription`, `!join` and `!leave`, with a simulator panel that can apply registrations and queue joins/leaves to SQLite when a local project exists, plus visible mock/live/permission health states.
- Local automation validator, editable SQLite-backed automation rules, mocked OBS scene/source catalog sync, mock execution planner, step-by-step mock runs, mock effect journal, dispatch preflight, mock dispatch receipts and readiness checklist for OBS scenes, sources, variables, media actions, reduced-motion rules and automation loops.
- Project pre-live readiness checklist covering SQLite, chat, draw eligibility, leaderboard and automation state.
- Initial architecture, roadmap, security and asset inventory documents.

## Requirements

- Node.js 22+
- npm 11+
- Rust 1.95+

## Development

```bash
npm install
npm run dev
```

To open the desktop shell:

```bash
npm run tauri dev
```

## Verification

```bash
npm run typecheck
npm test
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path sync-server/Cargo.toml
```

## Sync Server

[`sync-server/`](sync-server/) is a standalone, self-hosted relay for
Phase 7 multi-organizer sync (see [docs/roadmap.md](docs/roadmap.md) Stage
C) — a single Docker container the organizer runs themselves, not a
service this project hosts. The desktop app can join a server, push its
local event log to it, and pull events back down and apply them locally
(currently only `participant.registered` is projected onto the UI; other
event types are recorded for audit completeness only).

## Project Principles

- Local-first data ownership.
- Multi-organizer sync via an auditable event journal.
- No sensitive Twitch, Google, OBS or automation tokens in project files, SQLite, logs or Git.
- UI complexity follows project configuration: unused features should stay out of the way.
- Draws, dice rolls, results and corrections must remain reproducible and auditable.

The full implementation roadmap is tracked in [docs/roadmap.md](docs/roadmap.md).
Draw audit details are tracked in [docs/draws.md](docs/draws.md).
Dice grammar details are tracked in [docs/dice.md](docs/dice.md).
Match result details are tracked in [docs/matches.md](docs/matches.md).
Leaderboard rules are tracked in [docs/leaderboard.md](docs/leaderboard.md).
Chat command details are tracked in [docs/chat-commands.md](docs/chat-commands.md).
Automation details are tracked in [docs/automation.md](docs/automation.md).
Project readiness details are tracked in [docs/project-readiness.md](docs/project-readiness.md).
Cutting a signed release is documented in [docs/release.md](docs/release.md).

## License

MIT — see [LICENSE](LICENSE).
