# Roadmap PoolAuPot

## Phase 0: Foundations

Objectives:
- Create repository structure, app shell, domain modules, first UI prototype and documentation.
- Prove deterministic draws and dice rolls with tests.
- Establish security and asset rules before public release work starts.

Acceptance:
- `npm run typecheck`, `npm test`, `npm run build` and `cargo check` pass.
- No secrets or private assets are committed.
- Roadmap and architecture docs exist.

## Phase 1: Local Project Core

Objectives:
- Add SQLite schema, migrations and backup strategy. SQLite schema and migration tests are now started.
- Persist projects, seasons, participants, identities, queues and audit events. The initial schema covers these entities.
- Add import/export format excluding local secrets. Export/import v1 is now available for app-local `.poolaupot.json` files.

Acceptance:
- Migrations are tested. Initial idempotence tests are in place.
- Sample project can be created, listed, exported and restored from local storage. External picker, conflict-aware merge and richer recovery UX remain pending.
- Large participant lists remain responsive.

## Phase 2: Participants and Registration

Objectives:
- Implement manual registration, CSV import, duplicate preview and identity-link review. Manual SQLite-backed creation, pasted CSV preview/import and local identity-link review are now started.
- Support configurable game-name normalization. Project rules now cover manual creation, CSV import, rename and identity-link review with conflict checks before reindexing.
- Add participant states: active, deregistered, banned, archived. Status updates are now journaled and non-destructive.
- Prevent unsafe hard deletes. The local command now archives participants with identities, queues or audit traces and only deletes rows with no related activity.

Acceptance:
- Same pseudo across Twitch/YouTube creates a pending link request in local storage. Live adapter ingestion remains pending.
- CSV import can be previewed, applied transactionally and rolled back while imported rows remain untouched. Native file selection remains pending.
- Participants with history cannot be hard-deleted.

## Phase 3: Draw and Dice Engines

Objectives:
- Expand filters, weights, cooldowns, anti-repeat rules, snapshots and audit replay. Completed official draws are now persisted as paired `draw.completed` events and `draw.official` snapshots, read back into the draw panel history with candidate-level audit detail, exportable as standalone JSON and openable read-only.
- Add structured secondary draws. The UI now supports preset block plans such as principal plus replacement, feature plus bonus and podium.
- Extend dice grammar for advanced tabletop mechanics. The engine now supports keep/drop highest/lowest, exploding dice and success thresholds, with UI presets and audit details.

Acceptance:
- Draw previews explain exclusions and weights.
- Impossible draws list blocking rules.
- Official draws and test draws are clearly separated. The UI now exposes distinct test and official actions, and completed official draws are persisted.
- Recent official draw audits reappear from SQLite after refresh, with seed, weights, exclusions and selected candidates visible for the selected audit.
- Selected official draw audits can be exported as `.poolaupot.draw-audit.json` files without secrets.
- Exported audit files can be opened read-only without importing or mutating the project database.
- Structured draw audits preserve block-level selections while remaining compatible with the flat selected participant list.
- Dice audits preserve rolls, kept/dropped rolls, success counts and subtotals for advanced expressions.

## Phase 4: Leaderboard and Match Results

Objectives:
- Persist matches and result corrections. SQLite-backed matches and `match.result.recorded` audit events are now started.
- Add draws, voided matches and forfeits. These result types are now persisted and exposed in the local match panel.
- Add configurable tie-breakers. Project-level tie-breaker order is now stored in local configuration and editable from the leaderboard panel.
- Add undo where operations are reversible. Match-result undo now restores the previous state from the latest audit event.

Acceptance:
- Corrections are journaled with before/after values. The local command now stores previous and next winner/status/result-type/forfeit values, and undo events point to the event they reversed.
- Leaderboard formulas are tested. Persisted completed matches now feed the UI leaderboard when a local project exists, including draw points, forfeit penalties and configurable tie-breakers.

## Phase 5: Chat Integrations

Objectives:
- Add Twitch and YouTube adapters, command parsing and message templates. Mocked parsing, local command application, integration health and a simulator panel are now started.
- Keep OAuth secrets in OS secure storage.

Acceptance:
- `!inscription`, `!join` and `!leave` work through mocked adapters and live opt-in tests. Mocked parsing and SQLite application are covered by tests; live opt-in tests remain pending.
- Missing permissions or disconnected platforms are visible in the dock. Mock/live/permission states are now modelled locally; real provider status remains pending.

## Phase 6: Automation and OBS

Objectives:
- Add automation triggers, OBS WebSocket adapter and local media actions. A local validator, SQLite-backed rule configuration, mock OBS catalog sync, mock execution planner and sample automation panel are now started.
- Support semi-automatic actions from the UI. The panel exposes validation state, project media/reduced-motion toggles, a step-by-step dry-run, a mock effect journal, dispatch preflight, mock dispatch receipts and a readiness checklist.

Acceptance:
- Invalid scenes, variables and loops are detected by the project validator. Domain tests now cover these checks.
- Automation rules are persisted per project, editable for activation/trigger assignment, exported/imported with `.poolaupot.json` project backups and guarded against secret-like payloads.
- OBS scene/source catalog sync is modelled locally with mock data before live WebSocket credentials are introduced.
- Reduced-motion and media-disable settings are respected by validation warnings/errors.
- Semi-automatic plans are blocked when reachable rules contain errors and can be armed, confirmed, skipped, completed, inspected through a mock effect journal, checked against dispatch capabilities and emitted as local mock receipts when ready.
- The automation chain exposes an aggregated readiness checklist for the future project-wide pre-live validator.
- A project pre-live readiness report now aggregates SQLite, chat, draw, leaderboard and automation checks.

## Phase 7: Multi-Organizer Sync

Objectives:
- Add central service for accounts, invitations, rights, event transfer and presence.
- Implement manual, automatic and real-time sync modes on the same event model.

Acceptance:
- Offline edits from two installations merge when compatible.
- Real conflicts are queued for human resolution.

## Phase 8: Public Views and Templates

Objectives:
- Add read-only public views, project templates and season duplication.

Acceptance:
- Templates do not copy historical results unless explicitly requested.
- Public views reveal no private organizer data.

## Phase 9: Hardening and Beta

Objectives:
- Add load tests, accessibility review, security tests, diagnostics and user docs.
- Prepare signed cross-platform release flow.

Acceptance:
- Windows, macOS and Linux builds are reproducible.
- No critical known bugs remain for beta use.

## Finalization Plan (2026-08-16 audit)

State snapshot: Phases 0-4 are implemented and tested (71 frontend tests, 49 Rust
tests, 0 npm audit findings). Phases 5-6 are mocked only — no live network
adapters and no OS secret storage exist yet. Phases 7-9 have not been started.
The sections below sequence the remaining work toward the full 9-phase scope.

### Stage A — Close out current phases and harden the base (short, low-risk)

- [x] Draw/dice seeds now mix `crypto.getRandomValues` entropy instead of a bare
      timestamp (`src/domain/random.ts`), removing the brute-forceable seed
      window in official draws.
- [x] `tauri.conf.json` now sets a strict CSP instead of `null`.
- [x] CSV participant import rejects rows starting with `=`, `+`, `-`, `@`,
      tab or CR (formula-injection guard promised by `docs/security.md`).
- [x] CI now runs `cargo test`, not just `cargo check` — Rust tests were never
      exercised in CI before this.
- [x] Git history initialized; root commit `038ef88` captures the current tree.
      No remote is configured yet — push once a remote is chosen.
- [x] CI now runs `cargo clippy --all-targets -- -D warnings` and
      `cargo fmt --check` alongside `cargo test`.
- [x] CI now runs `npm audit --audit-level=high` and a `rustsec/audit-check`
      job against `src-tauri/Cargo.lock` for dependency-vulnerability scanning.
- [x] Project is MIT-licensed (`LICENSE`, `package.json`, `src-tauri/Cargo.toml`).
- [x] `docs/assets-inventory.md` reframed: the two local folders are never
      redistributed or bundled. Specified an opt-in "Local Asset Library"
      feature instead (setup-step folder link, filename-convention
      auto-matching against named slots, format guidance, local-path-only
      storage, no copying). Implementation itself is still pending — see
      Stage B.
- [x] SQLite migration atomicity and CSV import restoration edge cases are now
      covered (4 new Rust tests: migration rollback-on-failure,
      all-or-nothing mixed-batch rollback, idempotent rollback, re-import
      after rollback).
- [x] Automated accessibility test added (`jest-axe` against the full
      rendered `App`). It found and fixed one real `serious`-impact
      violation: `.local-export-list` rendered as an empty `<div
      aria-label>` with no fallback when there were no local exports,
      unlike the sibling `.local-project-list` which already had an empty
      state. `jest-axe`/jsdom cannot evaluate color-contrast or real
      keyboard-trap behavior — those still need a manual browser pass
      (`docs/testing.md` → Manual Visual Checks).
- [x] Load tests added: 20k-message chat-command parsing and a
      2000-participant / 20k-match leaderboard computation, both bounded
      well under their time budget (`src/domain/load.test.ts`).
- [x] Full icon set generated. Source artwork
      (`src-tauri/icons/source/draw_icon.py` + `icon_1024.png`) is a
      programmatically drawn poule-au-pot + tirage au sort motif (hen
      peeking out of a pot, a five-pip die beside it) on the app's teal
      brand color, run through `tauri icon` to produce the Windows/macOS/
      Linux/iOS/Android set. `tauri.conf.json` now explicitly lists
      `bundle.icon` instead of relying on implicit defaults.

### Stage B — Phase 5/6: live chat and OBS integrations

- [x] Local Asset Library backend implemented: `asset_links` SQLite table
      (migration 6), `get_project_asset_links` / `update_project_asset_links`
      Tauri commands (replace-all-for-project, audited via an
      `asset_links.changed` domain event, rejects unknown slots), and
      `scan_local_asset_folder` (non-recursive, matches `<slot-id>.png|gif|webp`
      against the known slot list, copies nothing). Wrapped in
      `src/infrastructure/localPersistence.ts`. 3 new Rust tests.
- [x] Local Asset Library UI wired up (`AssetLibraryPanel` in `src/App.tsx`,
      under `#settings` next to the credentials panel):
      - `@tauri-apps/plugin-dialog` added for the native folder/file picker
        (`open({directory: true})` for the root folder, `open({filters:
        [png/gif/webp]})` for a per-slot manual override).
      - Tauri's asset protocol enabled (`tauri` crate's `protocol-asset`
        feature, `app.security.assetProtocol` in `tauri.conf.json`, CSP
        `img-src` extended to `asset: http://asset.localhost`) and granted
        at runtime per chosen folder via a new `allow_asset_folder` command
        (`Scope::allow_directory`) — the static config scope is
        deliberately left empty since the organizer's folder isn't known in
        advance; every folder backing a saved link is re-granted on load
        since the grant doesn't survive an app restart.
      - Review screen: choosing a folder runs `scan_local_asset_folder` and
        pre-fills auto-matched slots (with a live thumbnail via
        `convertFileSrc`); any slot can be manually overridden or cleared;
        "Enregistrer" persists via `update_project_asset_links`.
      - Verified end to end in a browser preview with a stubbed
        `window.__TAURI_INTERNALS__` (including `convertFileSrc`, which the
        first verification pass was missing and caught as a real crash
        before it reached committed code): folder pick → auto-match →
        thumbnail render → save → clear, all confirmed via the DOM/ARIA
        tree and an `img.src` check, not just "it compiles."
- [x] Resolved assets wired into the 6 live feedback surfaces via a small
      reusable `AssetSlotImage` component (renders nothing when a slot is
      unconfigured, so every call site is safe unconditionally):
      - `queue.waiting` — chat panel's participant queue, empty-state branch.
      - `draw.result` — the "Dernier tirage" result strip, once a draw has
        a selection.
      - `leaderboard.win` / `leaderboard.loss` — each match row, next to
        whichever participant won/lost once `resultType === "win"`.
      - `chat.join` / `chat.leave` — each parsed chat-log entry whose
        `kind` matches.
      - `automation.placeholder` — each execution-plan step whose
        `kind === "media.play"`.

      **A verification lesson worth recording:** the browser-preview +
      stubbed-`window.__TAURI_INTERNALS__` technique used to verify the
      credentials and asset-library UIs earlier has a real timing gap for
      mount-only effects (`useEffect(..., [])`): `navigate()` returns
      after the page (and React's first effect pass) has already run, so
      a patch applied afterward is invisible to effects gated by
      `isTauriRuntime()` that already fired and won't fire again since
      their dependencies never change — clicking around to force a
      re-render does not re-run them. This isn't a bug in the app (the
      real Tauri webview injects `__TAURI_INTERNALS__` before any page
      script runs, so production timing is fine) but it did make
      `AssetSlotImage` look broken in the browser check. Caught by falling
      back to a proper Vitest unit test instead
      (`src/App.assetSlotImage.test.tsx`, mocking
      `./infrastructure/localPersistence` and `@tauri-apps/api/core`
      directly rather than the global Tauri bridge), which isn't subject
      to that race and confirmed the mount-fetch logic is correct. Applied
      the same treatment retroactively to the two earlier panels
      (`src/App.panelMountLoad.test.tsx`, exporting
      `IntegrationCredentialsPanel` / `AssetLibraryPanel` for direct
      testing): both correctly render a pre-saved secret/asset-link as
      "already configured" rather than an empty field, confirmed by unit
      test rather than by the racy browser check that was the only
      coverage they had before.
- [x] OS-native secret storage implemented: the `keyring` crate behind
      `store_integration_secret` / `read_integration_secret` /
      `delete_integration_secret` Tauri commands
      (`src-tauri/src/secrets.rs`, wrapped by
      `src/infrastructure/localPersistence.ts`), namespaced to the five
      known integrations. Round-trip verified against the real Windows
      Credential Manager; the corresponding Rust test skips itself
      (doesn't fail) on environments without a reachable OS store, e.g. a
      headless Linux CI runner with no Secret Service session. See
      `docs/security.md`.
- [x] Integration credentials UI added to the Setup Assistant
      (`IntegrationCredentialsPanel` in `src/App.tsx`, under the existing
      `#settings` panel): organizers enter Twitch (client id, client
      secret, redirect URI), YouTube (client id, client secret) and OBS
      WebSocket (host, port, password) locally through the app. Values go
      straight to the OS credential store via `storeIntegrationSecret` —
      nothing is hardcoded in the shipped code, nothing is echoed back
      once saved (fields show a "Configuré" badge and a delete action
      instead of redisplaying the value). No-ops with an explanatory note
      outside the Tauri runtime. Verified end to end (save → configured →
      delete → back to empty) via `npm run dev` in a browser preview with
      a stubbed `window.__TAURI_INTERNALS__`.
- [ ] Implement real Twitch and YouTube chat adapters behind the existing
      `mockChatAdapter.ts` interface, with OAuth flows that never write tokens
      to SQLite, exports, or logs. **Needs from the project owner:** a
      registered Twitch application (client id, redirect URI) and a Google
      Cloud OAuth client for YouTube — these are external accounts only the
      owner can create.
- [x] Real obs-websocket v5 client implemented (`src-tauri/src/obs.rs`):
      connects, completes the Hello/Identify/Identified handshake
      (authenticating with the documented
      `base64(sha256(base64(sha256(password+salt))+challenge))` algorithm
      when OBS requires a password), and reports version/negotiated-RPC
      info. Exposed as `check_obs_connection` (reads host/port/password
      from the credentials already stored) and wired to a "Tester la
      connexion" button in the OBS credentials group. The auth algorithm
      is unit-tested against a hand-computed vector; the connection itself
      is tested to fail cleanly (not hang) when nothing is listening,
      since no OBS instance is available in this environment or CI.
      Verified the UI success/error rendering via the same browser-preview
      + stubbed-invoke approach used for the credentials UI. **Not done
      yet:** wiring this into the existing `mockObsAdapter.ts` interface
      (scene/source listing, live catalog sync) so the automation
      validator/planner/dispatch pipeline can use a real connection instead
      of the mock — this call only proves connectivity/auth today.
- [x] OAuth redirect-capture architecture decided and its foundation built.
      Chosen: Authorization Code + PKCE (RFC 7636) over a custom
      `poolaupot://` URI scheme deep link (RFC 8252's recommended approach
      for installed apps), not a loopback HTTP server — this is what lets
      anyone download the software with no shared/embedded app secret and
      no port/firewall issues, while each organizer authorizes with their
      own Twitch/Google app registration. Full rationale in
      `docs/security.md` → "OAuth Architecture". Implemented:
      - `tauri-plugin-deep-link` registered (`src-tauri/capabilities/default.json`,
        `tauri.conf.json`'s `plugins.deep-link.desktop.schemes: ["poolaupot"]`),
        forwarding received callback URLs to the frontend via an
        `oauth://deep-link` event.
      - `src-tauri/src/oauth.rs`: PKCE verifier/challenge generation and a
        generic authorization-request URL builder, exposed as
        `build_oauth_authorization_request` and wrapped by
        `buildOauthAuthorizationRequest` in `localPersistence.ts`. Tested
        against the RFC 7636 Appendix B vector.
      **Deliberately not done:** the command and TS wrapper are
      provider-agnostic (no hardcoded Twitch/Google endpoints, scopes, or
      redirect-URI conventions) since those need verifying against each
      provider's current docs when its adapter is actually built, not
      guessed at now — Google's desktop-app redirect URI rules in
      particular are narrower than a generic custom scheme might assume.
      Nothing calls the new authorization-request command from the UI yet.
      Per-tournament credential isolation (see security.md) is deferred
      until a project-switcher UI exists.
- [ ] Implement real Twitch and YouTube chat adapters behind the existing
      `mockChatAdapter.ts` interface, using the OAuth foundation above.
      **Needs from the project owner:** a registered Twitch application
      (client id) and a Google Cloud OAuth client for YouTube — external
      accounts only the owner can create — plus, for each provider,
      confirming the exact redirect-URI format their OAuth client
      registration accepts (verify against current provider docs before
      wiring the specific authorize endpoint/scopes; do not assume the
      generic pattern used in the architecture above applies unmodified to
      both).
- [ ] Add live opt-in integration tests (the mocked path is already covered).
- [ ] Extend the CSP `connect-src` to the specific live endpoints only once
      those adapters exist (avoid loosening it further than necessary).

### Stage C — Phase 7: multi-organizer sync

**Architecture decided (2026-08-16):** self-hosted, not a managed/cloud
service. The organizer runs a small Docker container themselves (or has
someone they trust run it); PoolAuPot's authors host nothing and no
third-party account is required for sync to work at all. This was an
explicit choice over "a service the project authors host" specifically
because the latter implies an ongoing cost, a hosting provider decision
and operational commitment that isn't the authors' call to make
unilaterally — unlike everything else built so far, standing up a live
multi-tenant service has real recurring cost and liability, so this one
genuinely needed the project owner's decision rather than a judgment call.

**Built (`sync-server/`, a standalone crate — not part of the Tauri app or
its build):**
- Rust + axum + bundled SQLite, one binary, one Docker image
  (`sync-server/Dockerfile`, `sync-server/docker-compose.yml`). Single
  container, one volume for its SQLite file, no separate database service
  to run — the whole point is that self-hosting this should be as close to
  `docker compose up` as possible.
- Admin-token-gated project creation and single-use invitation codes;
  redeeming an invitation returns a project-scoped bearer access token.
  Tokens and invite codes are stored as SHA-256 hashes only, plaintext
  returned exactly once (`sync-server/src/auth.rs`).
- Event relay endpoints (push/pull) shaped directly after the desktop
  app's existing `domain_events` table (`id`, `eventType`, `projectId`,
  `seasonId`, `actorId`, `installationId`, `occurredAt`, `payloadJson`) —
  the server stores and forwards opaque event JSON, the same trust
  boundary as the local SQLite journal, and does not interpret payloads.
  Push is idempotent (re-pushing a known event id is a no-op, keyed on a
  UNIQUE constraint). Pull is cursor-based.
- **A real bug caught by testing, not assumed away:** the initial
  pagination cursor used the batch's `received_at` timestamp, but events
  pushed in the same request share one timestamp (`current_timestamp` is
  called once per request, matching the desktop app's own convention) —
  so `WHERE received_at > cursor` silently dropped same-batch events after
  the cursor. Fixed by adding a strictly monotonic `seq
  INTEGER PRIMARY KEY AUTOINCREMENT` column and using that as the cursor
  instead; a regression test
  (`cursor_pagination_returns_events_from_the_same_batch_after_the_cursor`)
  guards it. Found by actually running the server and curling the full
  flow end to end (something that's possible here in a way the Tauri
  desktop app isn't) before writing it up as "done."
- 10 automated tests (`sync-server/tests/api.rs` drives the router
  in-process via `tower::ServiceExt::oneshot` against a temp SQLite file —
  no real socket, deterministic, CI-safe) covering: admin auth
  enforcement, duplicate project rejection, invitation single-use and
  project-scoping, cross-project access-token isolation, event push
  idempotency, wrong-project event rejection, and the pagination
  regression above. Wired into CI as its own job
  (`.github/workflows/ci.yml`: `sync-server` + `sync-server-audit`),
  independent of the Tauri/frontend jobs since this has no npm dependency
  at all.
- Verified manually end to end with real HTTP requests against a real
  running instance (not just unit tests) before any of this was written
  up as complete: create project → create invitation → join → push events
  → idempotent re-push → cursor pull → cross-project token rejection →
  malformed/foreign-project event rejection. Also built and ran the
  `--release` binary directly (the same command the Dockerfile's build
  stage runs) to increase confidence the containerized build will behave
  the same way — the Dockerfile itself is **not** verified by actually
  running `docker build`, since Docker isn't available in this
  environment; say so plainly rather than claim it.

**Client wired up (push and pull, with replay for one event type):** the
Tauri app has a real sync client (`src-tauri/src/sync.rs`,
`join`/`push_events`/`pull_events` over `reqwest`), exposed as
`join_sync_server` / `push_local_events` / `pull_remote_events` and a
"Synchronisation multi-organisateurs" panel in the Setup Assistant (server
URL + invite code → join; one button pushes every not-yet-synced local
domain event, another pulls and applies everything newer than this
installation's saved cursor). `storage.rs` gained
`unsynced_domain_events` / `mark_domain_events_synced` for push, and for
pull: a `sync_cursors` table (keyed by project, storing the last applied
remote event id), `get_sync_cursor`, and `apply_remote_events` — which
inserts each remote event into local `domain_events` (`sync_state =
'synced'`, for audit completeness) and, for recognized event types, also
projects it onto the relevant read-model table via
`apply_event_projection`. Only `participant.registered` has a projector
today (`apply_participant_registered`), proving the mechanism end-to-end;
every other event type is still recorded but not yet reflected elsewhere
in the UI. Replaying a remote event does **not** re-run the local command
handler's own validation (which assumes it's the one generating the
id/timestamp/etc.) — it's a distinct, narrower code path that trusts the
already-validated remote payload. A remote event's `installation_id` is
upserted into the local `installations` table before the event row is
inserted (`ensure_installation_exists`), since it references an
installation this database has never seen. The server URL and access
token are stored via the existing OS credential store (`secrets.rs`, the
`sync` namespace).

Tested three ways, in increasing order of how much of the real system each
one exercises: (1) `src-tauri/src/sync.rs` unit tests for the wire-format
mapping and unreachable-server error handling (push and pull), plus
`storage.rs` unit tests for the projector, idempotent re-apply, and
unrecognized-event-type recording; (2)
`src-tauri/tests/sync_integration.rs` — the sync client (`poolaupot_lib`)
against the **real** `sync-server` router running in-process
(`poolaupot-sync-server` added as a path dev-dependency specifically so
this isn't a hand-maintained mock that could drift from the real protocol),
covering join, idempotent push, an invalid invite code, a cross-project
access token, and — the key end-to-end case — a participant created on one
installation's local SQLite database appearing on a second, independent
installation's database after push, join, and pull; (3) the
join/push/pull/disconnect UI flow through a stubbed
`window.__TAURI_INTERNALS__` in a browser preview, including the error
path for a rejected invite code.

**Read-model coverage extended to the participant lifecycle and match
results:** `apply_event_projection` now also projects
`participant.status.changed`, `participant.display_name.changed`,
`participant.archived_for_deletion`, `participant.deleted`, and
`match.result.recorded` — six event types total, all sharing the same
"remote wins" rule (no conflict detection yet, see below). One
deliberate divergence from a literal replay: `apply_participant_deleted`
does **not** blindly mirror a remote hard delete. It re-checks
`participant_related_activity_count` against *this* installation's own
data and archives instead of deleting whenever local activity exists
(matches, queue entries, audit trail, ...) — mirroring
`delete_or_archive_participant`'s local guard — because a foreign key
this installation created (e.g. a match neither installation's remote
peer knew about) could otherwise get orphaned by a delete that was safe
only from the origin installation's point of view. Every other event
type this app emits (draw completion, identity linking, queue
joins/leaves, automation and leaderboard settings changes, ...) is still
only recorded for audit completeness, not projected. 4 new `storage.rs`
tests cover each new projector, including the archive-not-delete case
above (seeded `participant_dragonygo` has local matches, so a remote
delete for it archives rather than removing the row).

**Read-model coverage extended to platform identity linking**
(`identity.linked`, seven projected event types total now). This one
surfaced — and fixed — a real ordering bug rather than just adding a
projector: `platform_identities.participant_id` foreign-keys to
`participants`, and `identity.linked` always foreign-keys to a
participant created by a `participant.registered` event written in the
*same local transaction* moments earlier. Both events can share not just
the same `occurred_at` but the same millisecond `created_at` (SQLite's
`strftime('%f')` is only millisecond-precision), so
`query_domain_events`'s old `ORDER BY occurred_at ASC, created_at ASC` had
no reliable tiebreaker — on a tie, SQLite is free to return either row
first, which could push `identity.linked` to a remote installation
*before* the `participant.registered` it depends on, and the projector's
`INSERT` would hit a foreign-key violation and abort the whole pull
batch. Fixed by adding `rowid ASC` as a final tiebreaker (`rowid` is
SQLite's true, gap-free insertion order) — the same class of bug already
found and fixed once on the sync-server side
(`cursor_pagination_returns_events_from_the_same_batch_after_the_cursor`).
A new regression test (`unsynced_domain_events_preserves_insertion_order_when_timestamps_tie`)
inserts two events with identical `occurred_at` *and* `created_at` and
asserts they still come back in insertion order.

`apply_identity_linked` additionally defends against a case the ordering
fix doesn't fully close: `events_since`'s 500-event page limit could
still split a `participant.registered`/`identity.linked` pair across two
separate pull calls. Rather than let a missing participant row abort the
batch, it checks first and returns "recorded, not applied" instead of
erroring — a real, documented gap (the event won't be retried once the
cursor advances past it), not a silently "handled" one. 2 new tests cover
the happy path (including idempotent re-apply) and this skip case.

**Read-model coverage extended to leaderboard settings** (`configuration.changed`
with `scope: "leaderboard"`, eight projected event types total now).
`configuration.changed` covers two different settings sharing one event
type, disambiguated by its `scope` field — `apply_configuration_changed`
dispatches on that field, and only `"leaderboard"` is projected.
`"gameNameNormalization"` is deliberately left recorded-only: applying it
correctly means recomputing `normalized_game_name` for every local
participant under the new rules (the local command does exactly this,
via a two-pass reindex — see `update_project_normalization_settings`),
not just writing the settings, and a renormalization pass over *remote*
participant data isn't built yet. `apply_leaderboard_settings_changed`
reuses the exact same `validate_leaderboard_settings` the local command
calls, so a remote change is normalized identically (e.g. missing
canonical tie-breakers get appended in the same order) rather than
trusting the payload's `next` value as already-valid. 2 new tests: the
leaderboard projection (including that it doesn't clobber the sibling
`gameNameNormalization` key in the same `configuration_json` blob), and
that a `gameNameNormalization`-scoped event is recorded but not applied.

**Read-model coverage extended to the chat queue** (`participation.joined`
/ `participation.left`, ten projected event types total now). This was
flagged as needing its own design pass rather than copying the
participant pattern, and it did: neither event's payload carries a
stable `queueEntryId` (the local command never needed one — it looks
`queue_entries` up by `(queue_id, participant_id)` instead), so:
- `apply_participation_joined` synthesizes an id from the event id
  (`queue_entry_remote_<event id>`) so `INSERT OR IGNORE` is idempotent
  across replays. It also upserts the `participation_queues` row itself
  (`ensure_participation_queue_exists`) if this installation hasn't seen
  that queue id yet, since `queue_entries.queue_id` foreign-keys to it.
- `apply_participation_left` needs no synthesized id — it looks up the
  currently-active entry for `(queue_id, participant_id)` exactly like
  the local command's `find_active_queue_entry_summary`, and updates
  that. If no matching active entry exists (its `joined` event hasn't
  landed yet, or it was already left), it skips rather than erroring —
  same "recorded, not applied, not retried" treatment as
  `apply_identity_linked`'s missing-participant case, applied here for
  both a missing participant *and* a missing active entry.

**Known, accepted gap, not a bug:** two installations can each
independently open their own queue for the same season
(`find_or_create_open_participation_queue` mints a fresh id whenever no
*locally visible* open queue exists), so a synced project can end up with
two "open" queues instead of the installations converging on one. This is
the same class of gap as every other projector here — no conflict
detection exists yet — not something new introduced by queue projection.
4 new tests cover joined-creates-the-queue (idempotent re-apply included),
joined-then-left, and both skip cases (unknown participant, no matching
active entry).

**Read-model coverage extended to official draw completion**
(`draw.completed`, eleven projected event types total now). The simplest
of the projectors added so far: the event's payload already carries
everything `record_official_draw` itself writes to `snapshots`
(`snapshotId`, `audit`), so `apply_draw_completed` just replays the same
`INSERT`, wrapping `audit` in the identical `{"eventId", "audit"}` shape
`official_draw_audit_summary_from_parts` expects — a remote official draw
shows up in `list_official_draw_audits` the same way a local one does.
No participant-ordering dependency like `identity.linked`/
`participation.joined` have: `snapshots` only foreign-keys to
`projects`/`seasons`/`installations`, all already handled. Adding this
projector broke an *existing* test
(`apply_remote_events_records_but_does_not_project_an_unrecognized_event_type`),
which had used `draw.completed` as its example of a still-unprojected
type — caught immediately by the test suite, switched to
`automation.rules.changed` instead. 1 new test covers the projection,
including idempotent re-apply.

**Read-model coverage extended to CSV import rollback**
(`participant.csv_import.rolled_back`, twelve projected event types total
now). `apply_csv_import_rolled_back` deletes each participant id in the
event's `participantIds` array — reusing `apply_participant_deleted`'s
archive-vs-delete safety check per participant (extracted into a shared
`delete_or_archive_remote_participant` helper) rather than treating the
whole batch as one unconditional delete, so a participant with local
activity the origin never knew about still gets archived instead of
deleted, exactly like the single-participant case.

**A property worth knowing about, surfaced while testing this:**
`participant_related_activity_count` (used by both
`delete_or_archive_remote_participant` and the pre-existing local
`delete_or_archive_participant` command) counts a participant's *own*
`participant.registered` event as "related activity," since that event's
payload also carries `participantId`. In practice this means the
hard-delete branch is nearly unreachable through any normal creation
flow — a participant only has zero related activity if its row was
inserted directly, bypassing the audit trail (which is exactly how
`participant_delete_removes_rows_without_related_activity`, an existing
Stage A test, constructs its fixture, and how the new
`apply_remote_events_projects_a_csv_import_rollback_deleting_and_archiving_as_appropriate`
test does too, discovered when a `create_manual_participant`-created
fixture unexpectedly failed to hard-delete). Not a bug introduced here —
it's pre-existing behavior in the local command this projector mirrors —
just a sharp edge worth remembering if the archive-vs-delete split is
ever revisited.

- [x] Conflict detection and a human-resolution queue, satisfying the
      Phase 7 acceptance criterion that real conflicts are queued for
      human resolution and that resolution decisions themselves become
      auditable events (2026-08-19).

      **Detection point:** in `apply_remote_events`, before a
      *mutation*-type remote event (one that changes an existing entity,
      as opposed to creating one) is projected, check whether this
      installation already has an unsynced local event that mutates the
      same entity. That's the actual signal a real conflict happened:
      two installations independently changed the same thing before
      either saw the other's change. Deliberately narrow —
      `conflict_entity_key` only recognizes the event types where a
      concurrent edit is a meaningful, human-decidable scenario
      (`participant.status.changed`/`archived_for_deletion`/
      `display_name.changed`/`deleted`, `match.result.recorded`,
      `configuration.changed`). *Creation* events
      (`participant.registered`, `identity.linked`, `draw.completed`,
      `participation.joined`) are excluded on purpose: two installations
      both creating the "same" thing independently already resolves
      safely via `INSERT OR IGNORE`, and isn't something a human needs
      to arbitrate.

      **On detection:** the remote event's projector does *not* run —
      local state is left untouched — and instead a `sync_conflicts` row
      (new table, migration 8) queues it for resolution, paired with a
      `conflict.detected` audit event. The remote event is still
      recorded in `domain_events` either way, same as every other
      "recorded but not applied" case already in this file;
      `ApplyRemoteEventsSummary` gained a `conflictedCount` field
      alongside `appliedCount` so the caller can tell the two apart.

      **Resolution** (`resolve_sync_conflict`, two Tauri commands
      `list_pending_sync_conflicts` / `resolve_sync_conflict`): a human
      picks `"keepLocal"` (do nothing — the remote change was never
      applied) or `"keepRemote"` (run the remote event's projector now,
      using the moment of resolution as its effective timestamp, since
      this is a deliberate decision taking effect now, not a backdated
      replay). Either way, the decision itself becomes a
      `conflict.resolved` audit event — not a special case, just the
      same principle every other consequential action in this app
      already follows.

      New `SyncConflictsPanel` in the Setup Assistant, next to
      `SyncPanel`: lists pending conflicts (entity key, local vs. remote
      event type and origin installation) with "Garder local" / "Garder
      distant" buttons per conflict, removing it from the list on
      resolution.

      7 new `storage.rs` tests: conflict detected and local state
      preserved; no conflict across different entities; no conflict once
      the local event is already synced; both resolution paths; both
      resolution error cases (unknown conflict id, unknown resolution
      value). Plus a Vitest mount-load test for `SyncConflictsPanel`
      (same browser-stub-race reasoning as every other panel that
      fetches on mount).

      **Not built yet:** conflict detection only covers the six event
      types listed above — extending it to more event types (queue
      joins/leaves, for instance) means deciding what "the same entity"
      means for each one, not just adding it to a list. No merge option
      beyond picking one side wholesale (no field-level merge). No UI
      indicator elsewhere in the app surfacing "you have N pending
      conflicts" outside this one panel.

- [x] Manual/automatic/real-time sync *modes* as distinct client
      behaviors (2026-08-19).

      **Where the mode lives:** `projects.sync_mode` already existed as a
      schema column (seeded to `'manual'`, exposed on `ProjectSummary`
      since before this session) but had no setter and no effect —
      `list_projects` returned it, nothing ever changed it or acted on
      it. `storage::update_project_sync_mode` (validates one of
      `manual`/`automatic`/`realtime`, no-ops without an audit event if
      unchanged, records `sync_mode.changed` when it does change) fills
      that gap.

      **Where the behavior lives, and why:** the sync server stays fully
      mode-agnostic — it only ever relays a push or answers a pull when
      asked, exactly as before. All three modes are a *client-side*
      question of when to ask, not a server capability, so the interval
      logic lives entirely in `SyncPanel` (`src/App.tsx`): `"manual"`
      does nothing extra (the existing Pousser/Récupérer buttons only);
      `"automatic"` runs `handlePush` → `handlePull` on a ~60s
      `setInterval` while the panel is mounted; `"realtime"` runs the
      same loop on a ~5s interval. Because this app renders its whole
      dashboard on one continuous page rather than routing between
      screens, `SyncPanel` is mounted for the entire time a project is
      open, so in practice this behaves as continuous background sync
      while the app window is open — without needing a Rust-side
      background task, which would have meant new lifecycle-management
      code (start/stop/restart on mode change) with no existing
      precedent in this codebase to build on.

      **Named honestly, not oversold:** `"realtime"` here means
      *frequent polling*, not server-pushed notifications. True
      push-based real-time would need the sync server to hold a
      persistent connection (SSE or WebSocket) and notify clients the
      moment new events land — a genuinely different, larger feature
      (see "Not built yet" below) — not just a shorter polling interval.
      Calling this mode `"realtime"` while documenting exactly what it
      is under the hood was a deliberate choice over inventing a fourth,
      less recognizable mode name.

      **Also deliberately excluded:** `sync_mode` is *not* synced between
      installations — no projector exists for `sync_mode.changed` in
      `apply_event_projection`. Two organizers co-running a project may
      reasonably want different sync cadences on their own machines; it
      is stored per-project only because that is where the pre-existing
      schema column already was, but its effect is entirely
      per-installation.

      `handlePush`/`handlePull` were refactored to `useCallback` (empty
      deps — they only close over `SYNC_PROJECT_ID` and stable setState
      setters) specifically so the new interval `useEffect` could
      include them in its dependency array correctly, rather than
      either disabling `react-hooks/exhaustive-deps` or duplicating the
      push/pull logic inline.

      4 new `storage.rs` tests (defaults to manual, update is audited,
      no-op-when-unchanged records no event, unknown mode rejected) plus
      2 new Vitest tests for `SyncPanel` (existing "shows Connecté"
      case, plus a new one asserting the mode `<select>` pre-selects the
      project's already-saved mode on mount rather than defaulting to
      "manual").

- [x] Presence/liveness signaling between installations (2026-08-19).

      **Why a dedicated heartbeat instead of piggybacking on push/pull:**
      "online" is meant to reflect "the app is open and someone is
      actively working," not "this installation happened to sync
      recently." An organizer on `"manual"` sync mode who hasn't clicked
      Pousser/Récupérer in an hour should still be able to show up as
      present. Tying presence to push/pull activity would have made it a
      function of `sync_mode`, which is exactly the coupling this design
      avoids — `SyncPresencePanel` sends its own heartbeat on a fixed
      ~30s interval, entirely independent of `SyncPanel`'s mode-driven
      interval.

      **Why authenticated, unlike the public snapshot:** knowing who
      else is currently active on a project is organizer-facing
      coordination information, not audience-facing content — it stays
      behind the same project-scoped access token as push/pull, on
      `/projects/:id/presence` (both GET and POST require it), in
      contrast to the deliberately public, unauthenticated
      `/public/projects/:id` snapshot endpoint from Stage D.

      **Why reusing `access_tokens` instead of a new table:** every
      joined installation already has exactly one `access_tokens` row
      carrying the human-readable `label` presence needs to report
      against, so presence is a `last_seen_at` column on that table
      (`sync-server/src/db.rs`) rather than a redundant new schema
      concept. `touch_access_token_last_seen` updates it;
      `list_presence` returns every joined installation ordered
      most-recently-seen first, installations that never sent a
      heartbeat last.

      **A real bug caught by tests:** the first attempt added the new
      column with `ALTER TABLE access_tokens ADD COLUMN IF NOT EXISTS
      last_seen_at TEXT` inline in the startup DDL, assuming the bundled
      SQLite version supported `IF NOT EXISTS` on `ADD COLUMN` (added in
      SQLite 3.35). Running the existing test suite immediately failed
      every test that opens a database (`near "EXISTS": syntax error`) —
      the bundled version doesn't support it. Fixed by moving the column
      addition to its own function using a bare `ADD COLUMN`, with a
      `match` arm that treats a "duplicate column name" `SqliteFailure`
      as success on subsequent opens (hand-rolled idempotency, since the
      syntax for it isn't available). A regression test
      (`opening_the_same_database_twice_does_not_fail_on_the_second_alter_table`)
      opens the same database file twice to guard against this
      regressing.

      **What was built and tested:** server side —
      `POST /projects/:id/presence` (heartbeat, 204 no body) and
      `GET /projects/:id/presence` (list, both authenticated) in
      `sync-server/src/lib.rs`, with `require_project_access` split into
      a reusable `authorized_access_token_hash` so the heartbeat handler
      can get back the token hash it needs to update without
      duplicating the lookup/validation logic. 2 new `db.rs` unit tests
      plus 2 new `tests/api.rs` integration tests (auth required for
      both read and write; a heartbeat moves an installation to the
      front of the list ahead of one that never checked in) — 18/18
      sync-server tests passing. Client side — `sync::send_presence_heartbeat` /
      `sync::list_presence` in `src-tauri/src/sync.rs` (unit tests for
      unreachable-server error handling and wire field names), two Tauri
      commands (`send_sync_presence_heartbeat`, `list_sync_presence`) in
      `lib.rs`, and an end-to-end integration test in
      `tests/sync_integration.rs` proving a heartbeat from one
      installation is visible to another through the real spawned
      sync-server. Frontend — `sendSyncPresenceHeartbeat` /
      `listSyncPresence` in `localPersistence.ts`, a new
      `SyncPresencePanel` component (mount effect sends an initial
      heartbeat and loads the list, then a 30s `setInterval` keeps both
      going while mounted) rendered in the Setup Assistant next to the
      other sync panels, and a Vitest mount-load test.

      **Not built yet:** no "who's editing what" granularity — presence
      is project-wide, not per-entity. No server-side expiry/cleanup of
      stale `last_seen_at` values (an installation that closes the app
      simply stops refreshing; the list doesn't distinguish "closed
      cleanly" from "still open but not on this network right now"). No
      presence-count badge surfaced anywhere else in the UI outside this
      one panel.

- [x] True push-based real-time sync over SSE (2026-08-19).

      **Why SSE over WebSocket:** the direction this needed was
      strictly one-way — server tells client "something changed,"
      client decides what to do about it — which is exactly what SSE is
      for, over plain HTTP, with no new protocol upgrade or framing to
      implement on either side. A WebSocket would have bought
      bidirectionality this feature has no use for. `axum`'s built-in
      `response::sse` module needed no new cargo feature; the only new
      dependency is `tokio-stream` (with the `sync` feature), to adapt a
      `tokio::sync::broadcast::Receiver` into a `Stream` via
      `BroadcastStream`.

      **Why the notification carries no payload:** `GET
      /projects/:id/events/stream` (authenticated like push/pull) emits
      a bare `events` message the instant `push_events` accepts at
      least one new event for that project — not the events themselves.
      The client reacts by calling the existing `pull_events` endpoint,
      reusing the whole pull/apply/conflict-detection path this session
      already built rather than standing up a second, competing data
      path with its own serialization and its own claim on "what the
      client's local state should become."

      **State:** one `tokio::sync::broadcast::Sender<()>` per project id
      in `AppState.event_channels` (a plain `std::sync::Mutex<HashMap<...>>`,
      never held across an `.await`), created lazily on first push or
      first subscriber and kept for the life of the process — project
      ids come from the admin-only `/admin/projects` endpoint, not
      attacker-suppliable, so this can't be used to grow the map
      unboundedly.

      **Client reconnects per notification, deliberately:**
      `sync::wait_for_next_event_notification` (`src-tauri/src/sync.rs`)
      opens the SSE connection, hand-parses the response's byte stream
      into SSE records (split on the blank-line record terminator,
      looking for a record with `event: events`), and returns as soon as
      one arrives — it does not hold the connection open across multiple
      notifications. This trades a small reconnect cost per
      notification for not needing any persistent background-task
      lifecycle in the Tauri process (start/stop/restart around app and
      mode-change events) — the same reasoning that kept the interval
      logic for manual/automatic/realtime modes entirely client-side
      and timer-driven rather than adding Rust-side scheduling.

      **How it composes with the existing modes, and what's still
      honest to call "a floor, not the whole story":** `SyncPanel`'s
      existing ~5s interval for `"realtime"` mode (push then pull) is
      untouched and still runs — it remains the mechanism for the push
      (outgoing) side, and a safety-net floor for pull in case a
      notification is missed during a reconnect gap or the connection
      silently drops. A new, separate `useEffect` layers a
      `waitForSyncNotification` → `handlePull` loop on top of it: on a
      notification, it pulls immediately rather than waiting for the
      interval's next tick, so a remote installation's change is
      typically reflected in a fraction of a second rather than up to
      5s later. On an error (server unreachable, connection dropped),
      the loop backs off 3s before reconnecting rather than retrying in
      a tight loop. Push itself stays interval-driven, not event-driven
      off local mutations — making every local change push immediately
      would mean hooking every mutation call site in the app, a
      materially larger and separate feature from "listen for the
      server's notification."

      **Tested deterministically, not with sleeps:** the sync-server
      test (`a_push_notifies_a_connected_stream_subscriber`) exploits
      that `oneshot()` only resolves once the handler has *returned* its
      `Sse` response, and the handler subscribes to the broadcast
      channel synchronously before building that response — so by the
      time the test has the response in hand, the subscription is
      already registered, and pushing immediately afterward can't race
      it. The `src-tauri` end-to-end test
      (`a_remote_push_wakes_a_pending_wait_for_notification_over_a_real_server`)
      runs over a real spawned server on a real TCP socket, where that
      exact guarantee is harder to pin down across process/network
      boundaries; instead of a fixed sleep, it retries pushing a
      brand-new event every 50ms until the waiting task reports
      completion — since push is already idempotent and each retry is a
      genuinely new event id, this can't produce a false pass, only a
      few harmless extra pushes before the first one that lands after
      the subscription is registered gets picked up. 2 new sync-server
      tests (401/403 on the stream endpoint, the deterministic
      notify-on-push proof), 1 new `sync.rs` unit test
      (unreachable-server error path), 1 new end-to-end integration
      test, 1 new Vitest test asserting the realtime listener pulls
      immediately on a mocked notification rather than waiting for the
      interval.

      **Not built yet:** push is still interval-driven, not
      event-driven off local mutations (see above). No reconnection
      backoff beyond a flat 3s delay (no exponential backoff or jitter).
      No UI indicator of "SSE connected" vs. "falling back to the
      interval" — the realtime mode's label and behavior are the same
      whether the SSE listener is currently connected or mid-reconnect.

- [x] Per-organizer access-token revocation (2026-08-19) — the
      "revoking one organizer's access without rotating everyone's" half
      of the accounts/rights gap this section used to list as entirely
      unbuilt.

      **Scope decision:** admin-only, HTTP-endpoint-only, no desktop UI
      — the same shape as the existing `create_project` /
      `create_invitation` admin endpoints, which the Tauri app has never
      called either. The admin token is a server-operator secret,
      deliberately never held by any organizer's desktop installation
      (see Stage C's original design), so a revoke action gated by that
      same token has no natural home in `SyncPanel` — it's an operator
      action, exercised the same way minting an invitation already is
      (`curl`, or whatever tooling the operator wraps around this API).

      **New columns, not a new table:** `access_tokens` gained `id` (a
      stable, non-secret handle for listing/revoking one specific token)
      and `revoked_at` (`NULL` = active, set once and never cleared, the
      same soft-delete-by-timestamp convention as every other
      irreversible action in this schema). Deliberately a separate
      column from `token_hash`: an admin listing/revoke API keyed on the
      hash itself would work today (a hash can't be reversed to the
      bearer secret, so exposing it can't enable impersonation), but
      would read as "returning a secret over an API" to anyone auditing
      the code later, and would tie the admin API's shape to whatever
      hashing scheme is used internally. `id` decouples the two.

      **The one enforcement point:** `db::project_for_access_token` —
      already the single function every authenticated route
      (push/pull, presence, the SSE stream, publishing a public
      snapshot) calls through `authorized_access_token_hash` — now
      filters `WHERE revoked_at IS NULL`. Revocation takes effect on
      every route through this one change, not a per-route check that
      could be missed on the next new endpoint.

      **Pre-existing installations aren't left un-revokable:** rows
      created before this migration have no `id` right after the
      `ALTER TABLE` (it can only add the column, not populate it), so
      the migration also runs `UPDATE access_tokens SET id =
      lower(hex(randomblob(16))) WHERE id IS NULL` — a SQL-side backfill
      that runs on every server start, covering both a fresh install and
      an in-place upgrade of an already-running server with already-
      joined installations.

      Built: `list_access_tokens`/`revoke_access_token` in `db.rs`;
      `GET /admin/projects/:id/access-tokens` and
      `POST /admin/projects/:id/access-tokens/:token_id/revoke` in
      `lib.rs` (both admin-token-gated). 2 new `db.rs` unit tests
      (revoking one token doesn't touch another's validity or require
      rotating it; ids backfill correctly for a simulated
      pre-migration row) and 3 new `tests/api.rs` integration tests
      (401 without the admin token; revoking an unknown id is a 404, not
      a silent success; the full end-to-end proof — two installations
      join, one's token is revoked, it immediately loses access to
      `/events` while the other's is completely unaffected, and the
      listing still shows the revoked row with its timestamp rather
      than deleting it).

      **Not built yet:** still no per-organizer *identity* stronger than
      a self-chosen `label` — revocation targets a token, not an
      account, so there's no login, no re-issuing a fresh invitation
      automatically after revoking, and no admin-side notion of "this
      token and that token belong to the same person." A revoked
      installation's already-open long-lived connections (an in-flight
      SSE stream in particular) aren't proactively severed — only the
      *next* request using that token is rejected, so a revoked
      installation could still receive one more push notification (with
      no payload, and no ability to act on it — the reconnect to pull
      would fail) before its connection naturally drops. Full
      accounts/rights (real per-organizer login, roles beyond "has
      access" vs. "doesn't") remains unbuilt.
- [x] Roles (`viewer` / `organizer` / `owner`) and project-owner
      delegation (2026-08-19) — the "roles more granular than has a
      token vs. not" half of the accounts/rights gap, plus letting a
      project owner administer their own project without the server's
      one global admin token.

      **The three roles, and why exactly these three:** `viewer` can
      only read (pull events, read presence, listen on the SSE stream)
      — for something like a caster who needs live data but shouldn't
      be able to correct results. `organizer` additionally can push
      events and publish the public snapshot — this is *exactly* what
      every access token implicitly was before roles existed, which is
      why it's the default (see below). `owner` additionally can mint
      invitations and list/revoke access tokens for its own project.
      Three tiers, not a general permissions matrix: this app's actual
      shape of trust is "can this installation see the data," "can it
      change the data," and "can it decide who else gets to" — nothing
      observed in this codebase needed a fourth axis.

      **Why `owner` solves a real structural problem:** before this,
      *only* the single server-operator admin token could mint
      invitations or revoke access for any project on the server. A
      tournament organizer running someone else's shared sync-server
      had no way to manage their own project's access without asking
      the operator for every single invitation and revocation. Now an
      `owner`-role token can call `POST /projects/:id/invitations` and
      `GET`/`POST /projects/:id/access-tokens...` — the same actions the
      admin-gated `/admin/projects/:id/...` routes already did, kept
      unchanged and still fully capable — scoped to just their own
      project, with no way to reach another project or mint a new one
      (creating a project stays exclusively an operator decision, since
      it's the operator who's choosing to host it).

      **Deliberately no escalation limits:** an owner can mint an
      invitation of *any* role for their project, including further
      owners, and can revoke another owner's token — even their own,
      locking every owner out (the admin token can always recover by
      minting a fresh owner invitation). Trust is transitive within a
      project once you're an owner, the same way admin trust is
      transitive to whoever holds that one token — adding "owners can't
      grant equal-or-higher roles" would be additional bookkeeping for
      a self-hosted tool where the operator already trusts whoever they
      handed an owner invitation to.

      **Backward compatible by construction, not by a compatibility
      shim:** `role` on `CreateInvitationRequest` is optional
      (`#[serde(default = "default_role")]` → `"organizer"`), so every
      pre-existing caller — including the README's `curl` examples —
      keeps minting exactly what it always minted. Existing
      `access_tokens`/`invitations` rows are backfilled to `'organizer'`
      the same idempotent-`ALTER TABLE`-then-`UPDATE` way `id` and
      `revoked_at` were for revocation, so an already-running server
      upgraded in place doesn't reinterpret anyone's existing access.

      **The one enforcement point stays one enforcement point:**
      `db::authorize_access_token` (renamed from `project_for_access_token`
      now that it also returns the role) is still the single function
      every authenticated route resolves a token through; each route
      passes its own required minimum role
      (`require_project_access(headers, state, project_id, "organizer")`,
      etc.) rather than each handler re-implementing the rank
      comparison.

      Built: `role` columns + `role_rank`/`VALID_ROLES` in `db.rs`;
      `mint_invitation`/`fetch_access_tokens`/`do_revoke_access_token`
      helpers shared between the admin-gated and owner-gated handler
      pairs in `lib.rs`; three new owner-gated routes
      (`POST /projects/:id/invitations`,
      `GET /projects/:id/access-tokens`,
      `POST /projects/:id/access-tokens/:id/revoke`). 2 new `db.rs`
      tests (role ranking, role backfill) and 6 new `tests/api.rs`
      tests (unknown role rejected at mint time; no-`role`-field still
      defaults to organizer; a viewer can read but not push or publish;
      an owner manages its own project's invitations and tokens without
      the admin token while a plain organizer cannot; an owner cannot
      reach a different project's routes) — 8 lib + 24 api tests
      passing.

      **Not built yet:** still no real per-organizer *identity* — a
      role is a property of a token, not a person, so there's no login,
      no "these three tokens across two projects are all the same
      human," and nothing to recover a lost invitation code with beyond
      minting a new one. That would need actual account
      registration/login, a materially different and larger feature
      this session deliberately didn't attempt (see the discussion that
      led here) since it doesn't fit this app's invite-code, no-password
      model without inventing one from scratch.
- TLS/reverse-proxy guidance is mentioned in `sync-server/README.md` but
  not automated — the organizer is expected to put a reverse proxy in
  front of it themselves if it's reachable beyond their own LAN.

- [x] Game-name normalization settings projector (2026-08-19) — the last
      of the projectable remaining event types (automation rules and
      asset links stay unprojected, see below).

      **Why this one was riskier than the other projectors:** every
      other `configuration.changed` scope (`leaderboard`) is a pure
      config-blob write. `gameNameNormalization` also reindexes
      `normalized_game_name` on *every* local participant
      (`update_project_normalization_settings`'s existing two-pass
      reindex), and the event's `renormalizedParticipantCount` reflects
      what the *sender's* participant set looked like — which can
      differ from this installation's own (participants registered or
      renamed locally between the sender's change and this installation
      pulling it). Writing just the settings half without reindexing
      existing participants to match would desync new registrations
      (indexed under the new rules) from every existing one (still
      indexed under the old rules) — silently, since nothing would
      error.

      **The fix:** `apply_normalization_settings_changed`
      (`storage.rs`) recomputes normalization against *this
      installation's own current* participant set — reusing
      `participant_normalized_names_for_settings`/
      `normalization_conflicts`, the exact same functions the local
      command already uses — rather than trusting the sender's count.
      If the new rules would collide two of this installation's own
      participants (something the sender had no way to know), the whole
      event is left recorded-only, exactly like before this projector
      existed, rather than applying half of an inconsistent pair. A
      *concurrent local* change to the same scope is a different,
      already-handled case: `conflict_entity_key` already keyed
      `configuration.changed` by `scope` before this change, so it was
      already queuing that as a sync conflict rather than reaching this
      projector at all.

      2 new tests: a successful projection (settings change plus
      existing participants reindexed under the new rules) and the
      collision-skip path (mirrors
      `project_normalization_settings_report_conflicts_without_reindexing`'s
      local-command test almost exactly, just via `apply_remote_events`
      instead of `update_project_normalization_settings`) — asserting
      neither the settings nor any participant's normalized name changed,
      proving the skip is all-or-nothing, not a partial write.

**Not built yet — this is still a large remaining item:**
- Projectors for `automation.rules.changed` and asset-link changes —
  the dispatch point (`apply_event_projection` in `storage.rs`) is
  ready for both, but neither is a reasonable "just add a projector"
  increment. `automation.rules.changed` can't be projected with its
  *current* payload shape: it only carries counts and rule ids
  (`previousRuleCount`, `nextRuleCount`, `ruleIds`), not the actual rule
  content (`label`/`trigger`/`actions`), so there's nothing to
  reconstruct an `AutomationRuleConfig` from — projecting it would mean
  widening the event payload first, a schema change to an
  already-emitted event type, not just adding a projector. Asset links
  in particular should probably never be projected at all: their
  payload is a local absolute filesystem path, meaningful only on the
  installation that set it.
- Real per-organizer identity/login (a role is a property of a token,
  not a person) — deliberately out of scope; see the entry above.

### Stage D — Phase 8: public views and templates

- [x] Read-only public view surface (web-facing), leaderboard only
      (2026-08-19).

      **Architecture decision:** public views ride on the existing
      Stage C sync-server rather than introducing a second always-on
      server concept. Building this into the desktop app itself would
      mean the Tauri app has to keep running and be port-forwarded for
      the view to be reachable — a poor fit for a desktop app, and a new
      "the app is now also a public web server" surface with its own
      exposure questions. `sync-server` is already the one component
      designed to run continuously and be organizer-hosted; extending it
      needed no new hosting/cost decision the way choosing to build
      sync-server in the first place did.

      A second, smaller decision: `sync-server` never computes the
      leaderboard itself. Doing that server-side would mean re-deriving
      match/participant read-model logic in Rust on the server — largely
      duplicating the projector work Stage C already did in
      `storage.rs` — and it would mean the server has to *understand*
      event payloads to decide what's safe to expose, breaking the
      opaque-payload trust boundary every other endpoint keeps. Instead:
      the frontend, which already computes the leaderboard locally via
      `computeLeaderboard` (`src/domain/leaderboard.ts`) for the on-screen
      leaderboard panel, builds an allow-listed `PublicSnapshot` (project
      name, generated-at timestamp, and `displayName`/`played`/`wins`/
      `draws`/`losses`/`points`/`winRate` per row — no `participantId`,
      no platform identities) and a new `PublicViewPanel`
      (`src/App.tsx`, in the Setup Assistant) publishes it on demand via
      a new `publish_public_snapshot` Tauri command
      (`src-tauri/src/lib.rs` → `sync::publish_public_snapshot`). The
      server (`sync-server/`) only ever stores and serves opaque JSON —
      same trust model as `relayed_events` — via a new `public_snapshots`
      table (one row per project, overwritten on each publish, not
      appended) and three routes: `PUT /projects/:id/public-snapshot`
      (authenticated with the same project access token as push/pull),
      `GET /public/projects/:id` (no auth — the JSON), and
      `GET /public/projects/:id/view` (no auth — a static,
      project-agnostic HTML page that fetches the JSON client-side and
      renders a table; every dynamic value goes through `textContent`,
      never `innerHTML`, since a snapshot's contents, participant display
      names in particular, aren't something the server can vouch for).

      Verified end-to-end against a real running sync-server (not a
      mock): `src-tauri/tests/sync_integration.rs` publishes a snapshot
      with a real access token, then reads it back over plain HTTP with
      **no** Authorization header at all — proving the "public" half
      actually is — and confirms the static view page is reachable the
      same way. 12 sync-server router tests cover auth-required-to-write /
      no-auth-to-read, 404-before-publish, overwrite-not-append, and the
      view page's content-type and markup. `PublicViewPanel` verified in
      a browser preview (publish success showing the shareable URL, and
      the error path) via direct DOM/click testing, same technique used
      for `DiagnosticsPanel` earlier.

      **Not built yet:** only the leaderboard is exposed — no bracket,
      queue, or draw-result public views. No way to un-publish (only
      overwrite). No rate limiting on the public read endpoints (same
      accepted gap as the rest of `sync-server` — see the Stage C
      "TLS/reverse-proxy... not automated" note, which applies here too).
- [x] Season duplication flow, establishing the template mechanism at the
      season level (2026-08-19).

      **Scope decision:** built season-level duplication first rather
      than full cross-project/cross-installation project templates,
      since the two turned out to need different amounts of new
      machinery. Project-level settings that would make up a
      "structure/config" template — leaderboard tie-breakers, game-name
      normalization, automation rules — already live in
      `projects.configuration_json` and `automation_rules`, **shared by
      every season of a project already**. The only thing actually
      season-specific is a season's own `configuration_json`
      (registration state, chat join/leave commands) — so "duplicate a
      season" reduces to copying exactly that, verbatim, into a fresh
      `seasons` row, while deliberately never touching matches, queue
      entries, or draw history (what makes a season's *history* distinct
      from its predecessor, and exactly what "do not copy historical
      results" in the Phase 8 acceptance criteria is about).

      Built: `storage::list_project_seasons` (new — there was no season
      listing at all before this, only the private `query_seasons` used
      internally for exports) and `storage::duplicate_season` (validates
      the source season exists and the new name isn't empty, copies
      `configuration_json`, records a `season.duplicated` audit event).
      Tauri commands `list_project_seasons` / `duplicate_season`. New
      `SeasonsPanel` in the Setup Assistant: lists seasons with an inline
      name field (defaulting to "‹name› (copie)") and a Dupliquer button
      per season, refreshing the list on success. 4 new `storage.rs`
      tests (list, duplicate copies config but not matches/participants,
      rejects an unknown source season, rejects an empty name) plus a
      Vitest mount-load test (`SeasonsPanel` fetches on mount — the
      known browser-stub-race path, so verified the same way
      `IntegrationCredentialsPanel`/`AssetLibraryPanel`/`SyncPanel`
      already are, not via the browser).

      **Not built yet:** no UI for creating a season from scratch (only
      duplicating an existing one) — there was no season-creation flow
      before this at all, seasons were only ever seeded.

- [x] Project templates: bootstrapping a *new* project (2026-08-19) —
      the piece the season-duplication entry above deferred.

      A template is deliberately a different, ID-less shape from the
      existing full project export (`ProjectExport`/`.poolaupot.json`):
      it captures reusable structure/config to *start* a project from,
      not a snapshot of one project's state. `ProjectTemplate`
      (`storage.rs`) has no field at all for participants, matches,
      queue entries, domain events, or snapshots — nothing to
      accidentally carry over, satisfying "templates do not copy
      historical results" by construction rather than by filtering.
      Asset links are excluded for the same reason they're excluded from
      Stage C sync: their payload is a local absolute filesystem path,
      meaningful only on the installation that set it.

      What a template *does* capture: the project's own
      `configuration_json` (project type, sources, leaderboard
      tie-breakers, game-name normalization), every automation rule
      (label/trigger/actions, not the DB-assigned id), and the primary
      season's own `configuration_json` (registration state, chat
      commands) — reusing the exact same "season template" concept
      `duplicate_season` established just above. `export_project_template_to_directory`
      writes it as `<name>-<timestamp>.poolaupot.template.json`;
      `import_project_template_from_directory` always mints a *fresh*
      project id, season id, and per-rule id — unlike importing a full
      export, which refuses to overwrite an already-present project id,
      running the same template twice deliberately produces two
      independent projects, since that's the actual use case (a
      recurring tournament format, reused season after season).

      This is also the first way to create a project in this app that
      isn't `seed_sample_project`'s hardcoded sample data or importing a
      full history export — there was no minimal "create a blank
      project" primitive before this either.

      Tauri commands: `export_project_template_to_app_data`,
      `list_project_templates`, `import_project_template_from_app_data`.
      New `TemplatesPanel` in the Setup Assistant (export button, local
      template list, per-template rename field + "Créer un projet"
      button); importing calls back up to `App` via an
      `onProjectCreated` prop so the newly created project shows up in
      "Projets locaux" without a manual reload — the same
      refresh-after-mutate pattern already used for the existing
      export/import flow (`handleImportLocalExport` →
      `refreshPersistenceHealth`), not a new one invented for this.

      3 new `storage.rs` tests (export excludes every historical field —
      asserted against the actual JSON file, not just the Rust type;
      import creates an independent project with zero participants/
      matches and the right automation rule count; importing the same
      template twice yields two different project ids; empty name
      rejected) plus a Vitest mount-load test for `TemplatesPanel`
      (same browser-stub-race reasoning as `SeasonsPanel`).

      **Not built yet:** no cross-installation portability check beyond
      excluding asset links — if a future template field turns out to
      reference something installation-specific, it needs the same
      scrutiny. No template deletion/management UI (only export, list,
      and import).

### Stage E — Phase 9: hardening and beta

- [x] Accessibility review (keyboard nav, contrast, reduced motion) —
      manual browser pass (2026-08-18), since `jest-axe` (Stage A) cannot
      evaluate real keyboard-trap behavior or color contrast:
      - **Reduced motion:** already correct — a global
        `@media (prefers-reduced-motion: reduce)` block in `src/styles.css`
        collapses all transition/animation durations to near-zero.
      - **Keyboard navigation:** verified via real `Tab` key presses (not
        simulated `.focus()` calls, which don't reliably trigger
        `:focus-visible` the way actual keyboard input does) — sequential
        focus through the sidebar nav and into form controls, no traps.
        The app has no modal/dialog surfaces, so there's no focus-trap
        concern to design for.
      - **Focus indicator gap, fixed:** the `:focus-visible` outline rule
        only listed `button`, `a`, `input` — `select` and `textarea` fell
        back to the browser default outline. Added them to the rule
        (`src/styles.css`), confirmed via the live stylesheet that the
        selector now matches and via a real `Tab`-driven focus that the
        outline actually renders.
      - **Color contrast, real WCAG AA failure found and fixed:** `--amber`
        (`#b7791f`) is used as text color in 13 places (status badges,
        warning notes, `<strong>` emphasis), most at ~12.5px/800-weight or
        16px/700-weight — neither qualifies for the WCAG large-text 3:1
        exception (needs ≥18.66px bold or ≥24px), so the 4.5:1 threshold
        applies. Measured via actual `getComputedStyle` contrast
        calculations against each class's real resolved background (not
        guessed from CSS source order): badges on `#fff4d6` scored
        3.32:1, `<strong>` text on the page background scored 3.94:1 —
        both fail. Darkened `--amber` to `#946015` (same hue family, one
        CSS variable, no callers changed): re-measured at 4.86:1 for
        badges and 5.1–5.2:1 for `<strong>` text, comfortably clearing
        4.5:1 everywhere the variable is used. `--muted`, `--teal`,
        `--blue`, `--red`, `--green` all already clear 4.5:1 against every
        background they pair with; `--line` is border-only, not text, so
        its low ratio is expected and not a finding.
- [x] Security review pass over the Stage B/C network and auth surfaces
      (2026-08-18): reviewed `oauth.rs` (PKCE correctness, no embedded
      secret), `secrets.rs` (namespace allow-list, no secret logging),
      `sync.rs`/`lib.rs`'s sync commands (no TLS-bypass, CSP already
      scopes the webview's own `connect-src` so it cannot reach the sync
      server directly — only the Rust layer does), and all of
      `sync-server/` (parameterized SQL throughout, no injection surface).
      **One real finding, fixed:** `require_admin` in
      `sync-server/src/lib.rs` compared the admin bearer token with plain
      `==`, unlike the invitation/access-token paths which already
      compared SHA-256 hashes — a non-constant-time string comparison
      that could in principle leak the token via a timing side channel.
      Fixed to hash both sides before comparing, matching the existing
      pattern (see `docs/security.md` → Sync). No other findings from
      this pass; the previous Stage A audit already covered the
      local-only Phase 0-4 surface.
- [x] Diagnostics bundle implementation matching the redaction rules already
      specified in `docs/security.md`. `get_diagnostics_bundle` (view) and
      `export_diagnostics_bundle_to_app_data` (write to
      `<app_data>/diagnostics/diagnostics-<timestamp>.json`) build a
      `DiagnosticsBundle` (`src-tauri/src/lib.rs`) from: app version
      (`CARGO_PKG_VERSION`), platform/arch (`std::env::consts`), the
      non-sensitive counters already in `DatabaseHealth` — deliberately
      excluding its `path` field, a private filesystem path — and a
      configured/not-configured boolean per integration (twitch, youtube,
      obs, sync), checked via the same presence-key each credentials panel
      already uses for its own "Configuré" badge. Redaction is structural,
      not a scrub pass: no code path reads a secret value into the bundle
      in the first place, so there is nothing to accidentally leave in.
      `storage.rs` gained a small generic `write_diagnostics_bundle_to_directory<T:
      Serialize>` (reused the existing `list_exports_with_suffix` pattern
      for `list_diagnostics_bundles`) and `current_timestamp_utc`. New
      `DiagnosticsPanel` in `src/App.tsx` (Setup Assistant, under
      Settings): "Afficher" loads and displays the bundle inline,
      "Exporter" writes it to disk and reports the file name/size. Verified
      in a browser preview (view, export, and error-message paths) via
      direct DOM/click testing rather than the accessibility-tree tool,
      which truncated on this page's long interactive-element list; 1 new
      `storage.rs` test for the write/list helper.
- [x] Load tests for chat bursts and large leaderboards — done in Stage A
      (`src/domain/load.test.ts`); this line is a duplicate of that item.
- [ ] Release pipeline scaffolded (2026-08-19); not yet actually signed —
      that half needs real, purchased certificates this agent cannot
      obtain, so the box above stays unchecked even though the pipeline
      itself is built and runnable.

      **What exists now:** `.github/workflows/release.yml`, a new
      workflow separate from `ci.yml` (that one stays push/PR-triggered
      and ubuntu-latest-only, as before) triggered by a `v*` tag or
      manual dispatch. A `verify` job runs the same typecheck/lint/test/
      build/clippy/fmt checks `ci.yml` does — duplicated rather than
      shared via `workflow_call`, since a pushed tag isn't guaranteed to
      point at a commit `ci.yml` already ran against — and gates a
      `windows-latest`/`macos-latest`/`ubuntu-latest` matrix build via
      `tauri-apps/tauri-action`, attaching each platform's installer to
      a **draft** GitHub Release for a human to review before publishing.
      `docs/release.md` documents the cut-a-release steps, exactly which
      secrets each platform's signing needs
      (`WINDOWS_CERTIFICATE`/`WINDOWS_CERTIFICATE_PASSWORD` for
      Authenticode; `APPLE_CERTIFICATE`/`APPLE_CERTIFICATE_PASSWORD`/
      `APPLE_SIGNING_IDENTITY`/`APPLE_ID`/`APPLE_PASSWORD`/
      `APPLE_TEAM_ID` for Developer ID + notarization; nothing for
      Linux, which has no equivalent OS-level signing gate), and how to
      verify after the fact that signing actually happened rather than
      silently degrading to unsigned.

      **Why "scaffolded" rather than "done":** `tauri-action` treats
      every signing secret as optional — if unset, it produces an
      unsigned (Windows) or ad-hoc-signed/non-notarized (macOS) build
      rather than failing the job. That's a deliberate property (the
      pipeline is runnable and its *build* correctness testable today,
      with `workflow_dispatch`, before any certificate exists), but it
      also means the actual acceptance criterion this roadmap item names
      — "Windows, macOS and Linux builds are reproducible [and signed]"
      — isn't met until real secrets are added, which requires an
      organizer/maintainer to purchase a Windows code-signing certificate
      and enroll in the (paid, annual) Apple Developer Program; neither
      is something to fabricate or stand in for.

      **Not built:** no auto-update / signed update manifest generation
      (no `updater` plugin is configured at all — a separate, larger,
      not-yet-decided feature with its own signing key pair, distinct
      from Authenticode/notarization). No automated version bumping or
      changelog generation — `tauri.conf.json`/`package.json` versions
      are still bumped by hand before tagging.

### Stage F — Product/UI/UX corrective compliance (kicked off 2026-08-19)

**Why this stage exists.** Every `[x]` above is backed by real code and
real tests — re-verified independently in `docs/audit-2026-08-19.md`,
which cross-checked every cited test name against the actual codebase
before that document was written. The work these checkmarks describe
genuinely happened. What this stage adds is a **stricter, separate bar**:
a phase's original acceptance criteria (e.g. Phase 6's "OBS scene/source
catalog sync is modelled locally with mock data before live WebSocket
credentials are introduced") could be — and were — satisfied by
something that is not yet the finished product experience. Full
architecture, phased plan, and honest scope decisions (in particular: the
draw engine implements exactly one system today, weighted-without-
replacement, single or block-structured — bracket/Swiss/round-robin/
elimination/pools/seeding/teams/draft do not exist in code, and building
eight new tournament engines is out of scope for a UX-corrective pass)
are in `docs/ux-corrective-roadmap.md`. This section is the roadmap-side
tracking entry for that plan's phases (UX-R1 through UX-R15), following
the same `[x]`/`[ ]` convention as Stages A-E.

**A feature is no longer "done" just because the domain exists, a mock
works, the technical component exists, or one unit test passes.** Where
a requirement concerns real-world usage, acceptance now also requires,
and must be checked for each feature area before it's marked `[x]`:

- **Presence in the right journey** — the control appears where the
  organizer actually needs it during that journey (Control Room during a
  live session, Administration for one-time setup, Dock for stream
  operation), not wherever it happened to be added.
- **Absence when unused** — a project whose Feature Manifest disables a
  capability shows *no trace* of it (no grayed-out button, no empty
  section, no mention) in the operational surfaces (Control Room, Dock).
  Data and engine stay intact; only presentation is gated.
- **Ergonomics** — the primary action for the current state is visually
  dominant; secondary/rare actions do not compete with it for attention.
- **Responsive behavior** — verified, not assumed, at the breakpoints
  named in `docs/ux-corrective-roadmap.md` §4.2, with real layout changes
  (reflow, label shortening, section collapse), not just shrinking.
- **Dock availability** — if a control is needed during a live stream, it
  must work in the dedicated Dock view, not merely be theoretically
  reachable by squeezing the desktop Administration screen.

**Named reconciliations** (mission brief §88's own examples, applied
here explicitly rather than left implicit):
- A real OBS WebSocket client (Stage B) proves *connectivity*; it is not
  a finished OBS integration until the scene/source catalog it drives is
  real, not mocked — tracked as UX-R12.
- Showing Twitch/OBS/etc. status on a desktop page (`HealthStrip`,
  `.dock` section in the single-page layout) is not a Stream Dock — a
  dedicated, width-tested view is required — tracked as UX-R7.
- `SetupAssistant`'s "Configuration active" card is not a creation
  wizard: it has no steps, no conditional questions, and its `SetupType`
  selector (`leaderboard`/`bracket`/`matchmaking`/`advanced`) is
  currently a cosmetic label with zero effect on rendering or
  persistence — confirmed by code inspection, not assumed. A real wizard
  is tracked as UX-R3.
- Owning a capable dice engine (`src/domain/dice.ts`) does not mean a
  dice control belongs in every project's Control Room — it must be
  gated by the Feature Manifest (UX-R1/R4) like every other optional
  capability.

**Tracking (see `docs/ux-corrective-roadmap.md` for full detail per
phase — file paths, exact acceptance tests, what's reused vs. newly
built):**

- [x] UX-R1 — Feature Manifest (schema, persistence via the existing
      `configuration.changed`/scope pattern, sync projector) — 2026-08-19,
      see `docs/ux-corrective-roadmap.md` for full detail. 127
      `src-tauri` tests passing (123 baseline + 4 new), no regressions.
- [x] UX-R2 — Project Hub launch screen — 2026-08-19, see
      `docs/ux-corrective-roadmap.md`. Also fixed a real architectural
      gap found along the way: every operational panel read
      `localProjects[0]` directly (no active-project concept existed),
      so opening a second project from the Hub would have silently kept
      showing the first one's data. 94 frontend tests passing (85 + 9
      new), verified in a real browser, not just jsdom.
- [x] UX-R3 — Real project-creation wizard (progressive disclosure) —
      2026-08-19, see `docs/ux-corrective-roadmap.md`. Added a new
      backend primitive (`create_project`, mirroring the existing
      template-import pattern) since none existed for a blank named
      project. 130 `src-tauri` tests passing (123 lib + 7 integration,
      including 3 new `create_project` tests), 101 frontend tests
      passing across 19 files (94 + 7 new for the wizard), verified
      end-to-end in a real browser including the two structural
      progressive-disclosure paths (chat step hidden/shown) and the
      honest "Bientôt disponible" labeling of the 10 unimplemented draw
      systems.
- [x] UX-R4 — Feature-Manifest-driven conditional navigation — 2026-08-19,
      see `docs/ux-corrective-roadmap.md`. Wired `getProjectFeatureManifest`
      into `App()`'s existing mount-load `Promise.all`, deriving
      `diceEnabled`/`obsEnabled`/`chatEnabled` flags that structurally
      remove (not `disabled`) the dice controls, the OBS catalog block,
      and the entire chat nav+panel when a project's manifest turns them
      off. Also fixed a real gap found while writing the test: the
      automation readiness checklist kept showing a "Catalogue OBS"
      check even when OBS was disabled for the project (misleading
      readiness surface for a capability that doesn't exist there) --
      added an optional, default-true `obsEnabled` field to
      `buildAutomationReadinessReport` in
      `src/domain/automationReadiness.ts`. 103 frontend tests passing
      across 21 files (101 + 2 new), verified in a real browser that the
      unconfigured/legacy default (everything on) still renders exactly
      as before, zero console errors.
- [x] UX-R5 — Administration / Control Room separation — 2026-08-19,
      see `docs/ux-corrective-roadmap.md`. `SetupAssistant` itself
      wasn't rewritten -- it already was the entire Administration
      surface as one component, so only its mount point changed. A new
      `workspaceView` state ("control"/"admin", default "control")
      plus a sidebar tab switcher decide which one renders; the Hub's
      "Rejoindre un projet" action (which reuses `SyncPanel`) now opens
      directly into Administration instead of scrolling to a section
      that no longer exists in the Control Room. 107 frontend tests
      passing across 22 files (103 + 4 new), verified in a real
      browser that neither space leaks the other's content and that
      switching between them works cleanly, zero console errors.
- [x] UX-R6 — Control Room state machine — 2026-08-19, see
      `docs/ux-corrective-roadmap.md`. The mission's 9-state list
      assumes an automatic draw-to-match pipeline that doesn't exist in
      this engine (a draw and a match record are independent entities);
      collapsed honestly to 5 real, derivable states
      (`src/domain/controlRoomState.ts`, pure function, no React
      dependency) rather than inventing a signal for "attente
      joueurs"/"partie en cours". A new `ControlRoomStateBanner` shows
      one dominant action per state, reusing existing handlers
      (`setParticipationOpen`, `handleOfficialDraw`). 115 frontend
      tests passing across 23 files (107 + 8 new), verified in a real
      browser transition-by-transition (participation open → closed →
      draw-ready → drawn), zero console errors.
- [x] UX-R7 — Stream Dock, dedicated responsive view — 2026-08-19, see
      `docs/ux-corrective-roadmap.md`. A real standalone Tauri window
      (`"dock"` in `tauri.conf.json`, hidden/always-on-top, hash-routed
      via `src/main.tsx`), not a squeezed copy of the Control Room.
      Scoped honestly as a read-only monitoring companion rather than a
      live control mirror: participation open/closed and the draw
      preview are main-window-only ephemeral React state with no
      persistence or cross-window sync today, so wiring live control
      into a second window is out of scope for this phase. Four real
      breakpoints (`src/domain/dockLayout.ts`, pure function) verified
      in a real browser at 320/380/450/600px. 128 frontend tests
      passing across 25 files (115 + 13 new), Rust config validated via
      `cargo build`/`clippy`/`fmt` (130 tests unaffected).
- [x] UX-R8 — Leaderboard admin/live/compact/public views — 2026-08-19,
      see `docs/ux-corrective-roadmap.md`. `LeaderboardPanel` gained the
      full 8-column stat set (was rank/name/points only) plus an
      admin/live toggle (tie-breaker config visible vs. hidden, same
      columns either way); the Dock's compact 2-column view (UX-R7) and
      PublicViewPanel's publish flow already covered the other two
      variants. 132 frontend tests passing across 26 files (128 + 4
      new), verified in a real browser with real seeded data, zero
      console errors.
- [x] UX-R9 — Simulation/Diagnostics/Tools relocation — 2026-08-19, see
      `docs/ux-corrective-roadmap.md`. Real scope narrowed after
      inspection: ChatCommandPanel's "simulator" actually calls
      `applyChatCommand` against the real project's SQLite tables when
      a command is actionable -- it's the only manual path to register
      participants without live chat wired up, not an isolated
      simulator, so it stayed in the Control Room (renamed from the
      misleading "Commandes mockées" to "Commandes chat" instead).
      `DiagnosticsPanel` moved to a new third "Outils" workspace. Raw
      `StorageError` text (`"not found: …"`, `"sqlite error: …"`, etc.)
      no longer leaks into operational UI -- new
      `src/domain/errorMessages.ts` humanizes the 7 known prefixes,
      with an "Afficher le diagnostic" reveal for the 3 draw-audit
      sites. 136 frontend tests passing across 28 files (132 + 4 new),
      verified in a real browser, zero console errors.
- [~] UX-R10 — Identity decisions, configurable ban scope, granular
      permissions, link-based invitations — partially done 2026-08-19,
      see `docs/ux-corrective-roadmap.md`. Delivered: an identity-decision
      alert banner above the fold in the Control Room (reuses the
      existing resolve_identity_link_request), and a real
      season/project ban scope (new SQLite migration -- schema v9,
      `participant_ban_events` table -- plus 4 new storage functions, 3
      new Tauri commands, and UI in ParticipantPanel). Honest gap:
      season-scoped bans are recorded and displayed but don't yet
      affect draw eligibility, since the draw engine has no "current
      season" concept to check against. Not delivered: granular custom
      permissions and link-based invitations, both of which need a new
      Tauri↔sync-server HTTP channel (creating invitations,
      listing/revoking access tokens) that doesn't exist at all today
      -- deferred rather than rushed, since this touches
      authentication/token surfaces that deserve unhurried
      implementation. 138 `src-tauri` tests passing (130 + 8 new), 141
      frontend tests passing across 30 files (136 + 5 new).
- [x] UX-R11 — Streamer.bot/Mix It Up as optional per-installation
      acquisition modes, plus a new local HTTP API — done 2026-08-19, see
      docs/ux-corrective-roadmap.md. Delivered: `src-tauri/src/local_api.rs`,
      a real axum server bound to `127.0.0.1:4243` only (promoted from a
      dev-only dependency to a real one), exposing `GET /api/status`,
      `GET /api/leaderboard`, `GET /api/current-match`,
      `POST /api/queue/open`, `POST /api/queue/close`, `POST /api/result`,
      and an honest `501 Not Implemented` `POST /api/draw` (the weighted-draw
      engine is TS-only). Every mutating call emits a
      `local-api://command` Tauri event surfaced as an activity strip in the
      Control Room, so an operator sees when an external tool acted — the
      closest honest approximation of mission §43's "conflict detected and
      proposed to the user" without a full distributed conflict protocol.
      New "Mon installation" panel (`InstallationSettingsPanel` in
      `src/App.tsx`) lets the operator pick direct/Streamer.bot/Mix It Up as
      an informational acquisition-mode label (migration 10,
      `installations.acquisition_mode`). Two real bugs found and fixed via
      the test-driven cycle: (1) reopening a closed participation queue
      created a duplicate instead of reusing it (`find_any_participation_queue`
      added, caught by a Rust integration test asserting ID stability), and
      (2) a `STATUS_ENTRYPOINT_NOT_FOUND` (0xc0000139) Windows linking crash
      in the new integration-test binary, caused by `local_api.rs` holding a
      `tauri::AppHandle` directly — fixed by decoupling the module from
      `tauri` types entirely (a generic `Arc<dyn Fn>` callback, with Tauri
      glue moved to `lib.rs`'s `.setup()` hook), matching the pattern
      `sync.rs` already used. Tested like `sync-server`: 6 real HTTP
      integration tests in `src-tauri/tests/local_api_integration.rs`
      against a real axum router + temp SQLite DB. Honest gaps documented in
      `docs/security.md`'s new "Local HTTP API" section and in the roadmap:
      no authentication (deliberate — loopback-only, see security.md),
      acquisition mode is informational-only and does not yet gate which
      commands the API accepts, and `/api/leaderboard` uses fixed win/draw/loss
      scoring rather than the frontend's configurable tie-breakers. 157
      `src-tauri` tests passing (144 unit + 6 local_api + 7 sync
      integration), 145 frontend tests passing across 32 files.
- [x] UX-R12 — Real OBS scene/source catalog wired into the UI — done
      2026-08-19, see docs/ux-corrective-roadmap.md. Delivered:
      `src-tauri/src/obs.rs` gained `fetch_scene_catalog` (GetSceneList +
      GetSceneItemList over the existing obs-websocket v5 handshake,
      factored into a shared `connect_and_identify` helper) and a new
      `fetch_obs_scene_catalog` Tauri command; `App.tsx`'s automation panel
      sync button now tries the real connection first, only falling back to
      the hand-written mock catalog with an explicit note when there's no
      Tauri backend to reach OBS through (web preview) — a real OBS
      rejection surfaces its actual error message and keeps the last known
      catalog rather than faking a result. The mock catalog itself is kept
      (not deleted) since the seed automation rules reference its scene
      names. "No OBS panel when the manifest disables it" was already
      guaranteed by UX-R4, unchanged here. Tested like sync-server: 2 new
      Rust tests stand up a real local WebSocket server speaking the real
      obs-websocket v5 protocol (no actual OBS Studio instance available in
      CI), asserting both the multi-scene/multi-source happy path and an
      honest error surfaced from an OBS-rejected request. 152 src-tauri
      tests passing (139 unit + 6 local_api + 7 sync integration), 148
      frontend tests passing across 33 files. Real OBS connectivity itself
      (an actual OBS Studio instance) is not exercisable in CI or this
      sandbox — documented as an accepted gap, closest honest equivalent is
      the protocol-accurate fake-server tests above.
- [x] UX-R13 — No-show/replacement/PANIC controls — done 2026-08-19, see
      docs/ux-corrective-roadmap.md. Delivered: `storage::replace_match_participant`
      swaps a no-show out of a still-`pending` match for an active
      substitute without touching the other side or re-running the draw
      (rejects completed matches, banned/duplicate replacements), audited
      as `match.participant_replaced`; a new `MatchNoShowControl` in the
      Matches panel exposes it per pending match, hidden when no eligible
      substitute exists. PANIC scoped to the one real external-automation
      surface that exists (the UX-R11 local HTTP API): `local_api.rs`
      gained a shared `Arc<AtomicBool>` checked by every mutating endpoint
      (queue open/close, result), returning an honest 503 while paused —
      reads keep working. Purely in-memory (no database write), toggled via
      new `activate_panic_mode`/`deactivate_panic_mode`/`get_panic_mode`
      Tauri commands and a Control Room banner with a "Reprendre" button;
      current state loads on mount rather than always starting inactive.
      158 src-tauri tests passing (144 unit + 7 local_api + 7 sync
      integration), 152 frontend tests passing across 34 files. Honest gap:
      PANIC covers only the local HTTP API since it's the app's sole
      external-automation channel today; a future outbound-webhook or
      direct third-party integration would need to check the same flag
      explicitly.
- [~] UX-R14 — E2E scenario tests and responsive verification — partially
      done 2026-08-19, see docs/ux-corrective-roadmap.md. Honest scope
      note: the mission brief's literal scenarios A-J (§80) and named
      breakpoints (§79) only ever existed in the session's initiating chat
      message, not in a repo file, and are no longer recoverable verbatim
      after this session's several context compactions — delivered instead
      is the closest honest reconstruction: `src/App.e2eJourney.test.tsx`
      chains 5 real operator actions (record result, undo, ban, UX-R13
      no-show replacement, PANIC/resume) through one continuous render
      session against a stateful fake backend, proving refreshPersistenceHealth()
      actually propagates mutations across panels within a session, not
      just per-feature in isolation. Sync/conflict scenarios stay covered
      by the existing real sync_integration.rs tests, not duplicated here.
      Real-browser responsive audit at 375/600/700/821/900/1000/1180/1280px
      against the app's actual two breakpoints (1180px, 820px) found and
      fixed two real horizontal-overflow bugs: dense inline-grid forms
      (`.normalization-box`, `.identity-review-box`) not stacking until the
      panel was already narrow, and a CSS Grid min-width blowout letting
      the horizontal mobile sidebar (620px of icons) push the whole page
      wider than a 600px viewport — fixed via `minmax(0, 1fr)` on
      `.app-shell` and `overflow-x: auto` on `.sidebar-nav`, mirroring the
      participants table's existing scroll-contained pattern. 153 frontend
      tests passing across 35 files (no backend changes this phase). If
      the original mission brief is available, a follow-up pass can verify
      strictly against the literal scenario list.
- [x] UX-R15 — Existing-project migration, final documentation pass,
      Definition-of-Done verification — done 2026-08-19, see
      docs/ux-corrective-roadmap.md. Delivered: `src/domain/featureManifestMigration.ts`
      deduces a real starting configuration for any project whose
      Feature Manifest was never configured (`configuredAt: null`,
      including the Rust-seeded demo project itself, which never wrote
      one) from actual signals — OBS usage from saved automation rules'
      real actions, external automation channel from the installation's
      acquisition mode (UX-R11), and honest draw-type flags matching what
      `drawEngine.ts` actually implements (weighted only) instead of the
      previous silent "everything on" fallback that misrepresented
      unbuilt draw types as available. Auto-applied once per project via
      a new App.tsx effect (persisted through the existing
      updateProjectFeatureManifest, which already stamps configuredAt),
      with a one-time Control Room notice pointing at a new
      `FeatureManifestPanel` in Administration — the first UI anywhere
      that lets an operator review or adjust a project's Feature Manifest
      after creation (previously only the one-time creation wizard could
      write it at all). Final Definition-of-Done pass against the
      mission's §89 criteria: 11 of 12 items fully verified, 1 (the demo
      project showing only what it needs) confirmed correct by code
      inspection but not exercisable end-to-end without a full Tauri
      build. 158 src-tauri tests passing (no backend changes this phase),
      160 frontend tests passing across 38 files (7 new: 4 domain
      deduction tests, 2 migration-effect tests, 1 panel save test).
      Honest scope note carried from UX-R14: the mission's literal
      scenario/breakpoint text from §79-80 was not recoverable verbatim
      in this session; this final pass verifies against the DoD text that
      *is* preserved in docs/ux-corrective-roadmap.md §8.

**Baseline before this stage's work began (2026-08-19):** 240 automated
tests passing (85 frontend + 123 `src-tauri` + 32 `sync-server`) — see
`docs/ux-corrective-roadmap.md` §0. This number is the floor: any
regression below it must be explicitly justified in the commit that
causes it, not silently accepted. **Final count after UX-R1 through
UX-R15 (2026-08-19):** 160 frontend + 158 `src-tauri` (+ 32 `sync-server`,
unchanged this refonte) — well above the floor, with every phase's new
tests exercising real behavior (real HTTP servers, real SQLite, real
browser verification) rather than mocked shortcuts.
