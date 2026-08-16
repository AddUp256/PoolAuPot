# Asset Inventory

Local asset folders inspected on 2026-08-15:

- `C:\Users\addup\Documents\EmoteLab\Export`
- `C:\Users\addup\Desktop\Essentiel`

Both folders contain PNG/GIF assets that may be useful for onboarding, feedback states, waiting states or stream-adjacent visual polish.

## Policy

No asset from these folders is ever committed, bundled into the installer, or published. They are not redistributable, so PoolAuPot never ships with them and never copies them into the project SQLite database, exports or the repository. Instead, the app links to them by local file path on the installation that owns them, through the opt-in Local Asset Library feature below. A fresh install or another organizer's machine simply has no local assets linked until they point the app at their own folder.

## Local Asset Library (implemented — settings screen only, not yet wired into feedback moments)

Requirement: an organizer can optionally point PoolAuPot at their own local folder of emotes/stream assets and have the relevant ones show up automatically in the right places in the tool, without redistributing anything.

### Setup flow

1. Off by default (no folder chosen, no links saved). `AssetLibraryPanel` in `src/App.tsx`, under the `#settings` Setup Assistant panel.
2. The organizer picks a root folder through the native file dialog (`@tauri-apps/plugin-dialog`).
3. The app scans that folder (non-recursive) for image files (`.png`, `.gif`, `.webp`) and auto-matches them against the named **slots** (see below) by filename convention: a file named `<slot-id>.png|gif|webp` auto-fills that slot (`scan_local_asset_folder`, Rust-side, tested).
4. The review screen lists every known slot inline: auto-matched slots show a live thumbnail (rendered via `convertFileSrc`) and can be overridden or cleared; unmatched slots show a manual per-slot file picker. Format guidance is shown as static help text above the list rather than per-field (see below).
5. Nothing is copied. Only the absolute file path per slot is stored locally, in `asset_links(project_id, slot_id, file_path, updated_at)` (migration 6). Saving replaces the full set for the project via `update_project_asset_links`, audited as an `asset_links.changed` domain event.
6. At runtime, the app resolves a slot to a file path and renders it via Tauri's asset protocol (`convertFileSrc`). The asset protocol's static `scope` in `tauri.conf.json` is intentionally left empty — the organizer's folder isn't known in advance — and access is granted per-folder at runtime via `allow_asset_folder` (`Scope::allow_directory`), called both when a folder is first chosen and, on load, for every distinct folder backing an already-saved link (the grant is in-memory only and does not survive an app restart).

### Format guidance shown in the picker

- Formats: PNG or WebP for static, GIF for animated.
- Square aspect ratio recommended; target ~112x112 (Twitch emote convention) up to 256x256 for larger feedback states.
- Transparent background recommended for overlay-style placements.
- Soft cap ~2 MB per file (animated GIFs can get large) — the picker warns above this but does not hard-block.

### Slots (initial set — refine against actual UI states during implementation)

Draw against the feedback/waiting states already described in `docs/roadmap.md` (onboarding, feedback states, waiting states, stream-adjacent polish) and the automation media actions in Phase 6. Candidate initial slots:

- `queue.waiting` — participant queue idle/waiting state.
- `draw.result` — draw completion feedback.
- `leaderboard.win` / `leaderboard.loss` — match result feedback.
- `chat.join` / `chat.leave` — chat command confirmation feedback.
- `automation.placeholder` — default media for automation steps that don't have a specific asset assigned yet.

This list is a starting point, not final — the settings screen exists, but none of these 6 slots are actually consumed by the live feedback moments in `src/App.tsx` yet (queue waiting state, draw completion, match win/loss, chat join/leave confirmation, automation default media all still render without checking for a configured asset). That wiring is the next step, one surface at a time, and is the point at which this list should be reconciled against the real UI rather than assumed.

### Follow-ups

- ~~CSP `img-src` for the asset protocol~~ — done: `img-src` now includes `asset: http://asset.localhost` in `tauri.conf.json`, alongside enabling the `tauri` crate's `protocol-asset` feature and `app.security.assetProtocol`.
- `docs/security.md`: local asset paths are not secrets, but the setup step must not follow symlinks outside the chosen root and must reject path traversal in any manifest-driven slot mapping, consistent with the existing import-path-traversal rule for project files. Not yet explicitly enforced — `scan_local_asset_folder` uses `fs::read_dir` (non-recursive, so no deep symlink-following risk today) but this should be revisited if scanning ever becomes recursive.

## Third-Party Assets

If external assets are ever added to the repository itself (icons, illustrations shipped with the app), record source, author, license, retrieval date, attribution text and the repository path in `THIRD_PARTY_ASSETS.md`. This does not apply to the Local Asset Library, which never copies files into the repository or the installer.
