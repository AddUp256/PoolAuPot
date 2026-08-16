# Testing Strategy

## Current Automated Tests

- Participant name normalization and identity-link decisions.
- Weighted draw eligibility, deterministic RNG and blocked draw cases.
- Dice expression parsing, advanced modifiers and deterministic audit output.
- Leaderboard ordering.
- Chat command parsing and chat integration health.
- Automation validation, persisted rule storage/export, mocked OBS catalog sync, mock execution planning, mock run decisions, mock effect journals, dispatch preflight, mock dispatch receipts and readiness reports for OBS scenes, sources, variables, media flags and loops.
- Project pre-live readiness checks for SQLite, chat sources, draw eligibility, leaderboard and automation aggregation.

## Next Test Areas

- SQLite migrations and rollback.
- CSV import preview and restoration.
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
