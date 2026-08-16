# Asset Inventory

Local asset folders inspected on 2026-08-15:

- `C:\Users\addup\Documents\EmoteLab\Export`
- `C:\Users\addup\Desktop\Essentiel`

Both folders contain PNG/GIF assets that may be useful for onboarding, feedback states, waiting states or stream-adjacent visual polish.

## Policy

No asset from these folders is ever committed, bundled into the installer, or published. They are not redistributable, so PoolAuPot never ships with them and never copies them into the project SQLite database, exports or the repository. Instead, the app links to them by local file path on the installation that owns them, through the opt-in Local Asset Library feature below. A fresh install or another organizer's machine simply has no local assets linked until they point the app at their own folder.

## Local Asset Library (opt-in, not yet implemented)

Requirement: an organizer can optionally point PoolAuPot at their own local folder of emotes/stream assets and have the relevant ones show up automatically in the right places in the tool, without redistributing anything.

### Setup flow

1. Off by default. A settings/setup step offers "Use local stream assets" as an explicit opt-in toggle.
2. If enabled, the organizer picks a root folder through the native file dialog (`@tauri-apps/plugin-dialog`, not yet a dependency — needs adding to `src-tauri/Cargo.toml` and `package.json`).
3. The app scans that folder (non-recursive to start) for image files (`.png`, `.gif`, `.webp`) and tries to auto-match them against a fixed set of named **slots** (see below) by filename convention: a file named `<slot-id>.png|gif|webp` auto-fills that slot.
4. A review screen lists every known slot: auto-matched slots show a preview and can be overridden; unmatched slots show the expected format/size guidance and a manual per-slot file picker.
5. Nothing is copied. Only the absolute file path per slot is stored locally, in a new SQLite table scoped to the project/installation, e.g. `asset_links(project_id, slot_id, file_path, updated_at)`. Re-running the setup step re-scans and re-offers matches without touching slots the organizer already set manually.
6. At runtime, the app resolves a slot to a file path and renders it via Tauri's asset protocol (`convertFileSrc`), never by embedding the file in the bundle.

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

This list is a starting point, not final — it should be reconciled with the actual feedback/waiting surfaces in `src/App.tsx` when this feature is implemented, and extended as new surfaces are added.

### Follow-ups this feature implies

- CSP: `img-src` in `src-tauri/tauri.conf.json` currently allows `'self' data:` only. Rendering local files through `convertFileSrc` requires adding Tauri's asset protocol origin (`asset: http://asset.localhost`) to `img-src` once this feature lands — do not widen the CSP before the feature that needs it exists.
- `docs/security.md`: local asset paths are not secrets, but the setup step must not follow symlinks outside the chosen root and must reject path traversal in any manifest-driven slot mapping, consistent with the existing import-path-traversal rule for project files.

## Third-Party Assets

If external assets are ever added to the repository itself (icons, illustrations shipped with the app), record source, author, license, retrieval date, attribution text and the repository path in `THIRD_PARTY_ASSETS.md`. This does not apply to the Local Asset Library, which never copies files into the repository or the installer.
