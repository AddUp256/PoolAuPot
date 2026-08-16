# Testing Strategy

## Current Automated Tests

- Participant name normalization and identity-link decisions.
- Weighted draw eligibility, deterministic RNG and blocked draw cases.
- Dice expression parsing, advanced modifiers and deterministic audit output.
- Leaderboard ordering.
- Chat command parsing and chat integration health.
- Automation validation, persisted rule storage/export, mocked OBS catalog sync, mock execution planning, mock run decisions, mock effect journals, dispatch preflight, mock dispatch receipts and readiness reports for OBS scenes, sources, variables, media flags and loops.
- Project pre-live readiness checks for SQLite, chat sources, draw eligibility, leaderboard and automation aggregation.
- SQLite migration atomicity: a failing migration set rolls back fully, including steps that already succeeded within the same batch.
- CSV import preview and restoration: formula-prefixed rows are rejected, rollback is all-or-nothing across a mixed batch, rollback is idempotent, and a project can be re-imported after rollback.

## Next Test Areas

- Sync merge/conflict cases.
- Live OBS/chat adapters with mocks.
- Accessibility checks for keyboard focus, contrast and reduced motion.
- Load tests for chat bursts and large leaderboards.

## Manual Visual Checks

Validate the app at:
- 1920 x 1080.
- 1366 x 768.
- Narrow dock layouts.
- Small mobile-width windows for responsive behavior.
