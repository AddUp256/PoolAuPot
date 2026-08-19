# Security Notes

## Secrets

Twitch, Google/YouTube, OBS, Streamer.bot and Mix It Up secrets must stay local to the installation that created them.

Never store secrets in:
- Git.
- SQLite plaintext.
- Project exports.
- Ordinary backups.
- Logs or diagnostics.
- Sync payloads.

Storage: implemented via the `keyring` crate (`src-tauri/src/secrets.rs`),
exposed as the `store_integration_secret` / `read_integration_secret` /
`delete_integration_secret` Tauri commands (wrapped by
`src/infrastructure/localPersistence.ts`). Secrets are namespaced to
`twitch`, `youtube`, `obs`, `streamerbot`, `mixitup` or `sync` — any other
namespace is rejected — and are written to:
- Windows Credential Manager.
- macOS Keychain.
- Linux Secret Service.

The Rust layer never logs a secret value, and the JS wrappers pass it straight
through to `invoke` without storing it in component state any longer than the
form that collects it needs to. No live Twitch/YouTube/OBS adapter reads or
writes secrets yet (Phase 5/6, still pending); the `sync` namespace *is* in
active use — it stores the sync server URL and the project-scoped access
token issued when redeeming an invitation (see `docs/roadmap.md` Stage C
and `sync-server/README.md`). That access token is itself not a long-term
account credential: it is scoped to one project on one self-hosted server
the organizer controls, and revoking it means deleting it server-side, not
rotating a shared secret.

## OAuth Architecture (Twitch / YouTube)

PoolAuPot never embeds a Twitch application or Google Cloud OAuth client in
the software it distributes — that would mean either shipping a secret that
can't stay secret in publicly distributed code, or forcing every installer
to share one app's rate limits and review status. Instead, each organizer
registers their own Twitch application and Google Cloud OAuth client
(outside this app) and enters the client id (and secret, if their app
registration has one) locally through the credentials UI described above.
This is what makes "anyone can download the software" work: nothing
shared or hardcoded, every installation is independently authorized.

Two decisions this implies, both implemented in `src-tauri/src/oauth.rs`:

- **Flow:** Authorization Code with PKCE (RFC 7636). PKCE removes the need
  for the client secret to be kept confidential to prove the token
  exchange came from the same app instance that started the authorization
  request, which fits a public/native client whose source is readable by
  anyone.
- **Redirect capture:** a custom URI scheme (`poolaupot://...`, registered
  via the `deep-link` Tauri plugin — see `tauri.conf.json`'s
  `plugins.deep-link` and `poolaupot_lib::run`'s `on_open_url` handler),
  not a local loopback HTTP server. Per RFC 8252 ("OAuth 2.0 for Native
  Apps"), this is the recommended approach for installed desktop apps: it
  needs no port to be free, triggers no firewall prompt, and works
  identically for every installer without configuration.

Scopes requested must stay minimal and tournament-relevant (e.g. chat
read/write for the configured channel), not broad account access — this
is a requirement to hold to once the actual Twitch/YouTube adapters are
built, not something `oauth.rs`'s generic URL builder can enforce on its
own since it takes the scope list as a parameter.

Per-tournament isolation (an organizer running several tournaments should
be able to authorize — and revoke — each one's chat integration
independently) is a stated goal but not yet implemented: the credentials
UI and `secrets.rs` are currently global per installation, matching the
rest of the app's UI, which has no project-switching surface yet either.
Scoping secrets per project is straightforward to add (the storage layer
already namespaces by integration) but doing it before there's a UI
concept of "the active tournament" would be speculative. Revisit this
when a project-switcher exists.

`oauth.rs` itself is a generic, provider-agnostic primitive (PKCE
generation, authorization URL building) exposed as
`build_oauth_authorization_request` — it does not hardcode Twitch's or
Google's specific endpoints, scopes, or redirect URI conventions, since
those need to be verified against each provider's actual current
documentation when their adapter is built, not guessed at.

## Integration State

The UI may show non-sensitive chat integration state such as mock mode, disconnected live adapters and missing permission names. It must not show or persist OAuth tokens, refresh tokens, cookies or raw account secrets.

## Local HTTP API (UX-R11)

A minimal HTTP server (`src-tauri/src/local_api.rs`) lets external
automation tools on the same machine (Streamer.bot, Mix It Up, a curl
script) read project state and trigger a small set of operational
actions without going through the Tauri IPC bridge, which only the
desktop window itself can reach.

- **Binding:** `127.0.0.1:4243` only. Never binds `0.0.0.0` or any
  other interface, so it is unreachable from the network — the trust
  boundary is "anything already running on this machine", the same
  boundary every other loopback-only local tool relies on.
- **No authentication.** Deliberate: since the server is unreachable
  from outside the machine, adding a token would only protect against
  other processes already running as the same OS user — who could read
  the token from disk anyway. Revisit if a future version adds a way to
  expose the server beyond loopback (not planned).
- **Endpoints (first pass, deliberately minimal):**
  `GET /api/status`, `GET /api/leaderboard`, `GET /api/current-match`,
  `POST /api/queue/open`, `POST /api/queue/close`, `POST /api/result`.
  `POST /api/draw` returns `501 Not Implemented` honestly — the
  weighted-draw engine (`src/domain/drawEngine.ts`) exists only in the
  frontend's TypeScript, so this endpoint doesn't fabricate a draw it
  can't actually compute.
- **No secrets exposed.** These endpoints only ever return project
  data already visible in the desktop UI (participant names, match
  results, leaderboard standings) — never OAuth tokens, sync access
  tokens, or filesystem paths. `/api/leaderboard` uses a fixed,
  simplified scoring (win/draw/loss points) rather than the frontend's
  configurable tie-breakers, to avoid duplicating that business logic
  in Rust for a first pass.
- **Activity awareness, not authorization.** Every mutating call emits
  a `local-api://command` Tauri event so the desktop window (if open)
  shows the operator that an external tool just acted — see the
  Control Room's activity strip in `src/App.tsx`. This is
  informational, not a permission gate: anything on the machine that
  can reach `127.0.0.1:4243` can already call these endpoints.
- **Tested like `sync-server`:** real integration tests
  (`src-tauri/tests/local_api_integration.rs`) spin up the actual axum
  router against a real temp SQLite database and issue real HTTP
  requests, rather than asserting against mocked responses.

## Logs and Diagnostics

Diagnostic bundles should include version, platform, non-sensitive integration states and errors. They must redact tokens, OAuth refresh data, cookies, local account identifiers and private filesystem paths unless the user explicitly chooses otherwise.

Implemented: `get_diagnostics_bundle` / `export_diagnostics_bundle_to_app_data`
(`src-tauri/src/lib.rs`, UI: `DiagnosticsPanel` in `src/App.tsx`). Redaction
here is structural rather than a scrub step — the `DiagnosticsBundle` struct
is built only from a version string, platform/arch, non-sensitive database
counters (explicitly excluding `DatabaseHealth.path`), and a
configured/not-configured flag per integration namespace. No code path in
its construction ever reads a secret value, token, or filesystem path, so
there is nothing to redact after the fact and nothing to accidentally leave
in. There is currently no "explicitly choose otherwise" opt-in to include
more detail (e.g. the database path) — that would be a deliberate future
addition, not an oversight.

## Imports

CSV and project imports must validate:
- Encoding.
- Column mapping.
- Unexpected formulas or executable payloads.
- Path traversal in bundled project files.
- Duplicate participants and platform identities.

## Sync

Sync should transfer events and conflict metadata, not raw local secrets. Conflict resolution decisions are themselves auditable events.

Implemented: `apply_remote_events` detects a conflict when a remote
mutation-type event targets the same entity as an unsynced local event
(`conflict_entity_key` / `find_conflicting_local_event` in
`storage.rs`), queues it in `sync_conflicts` rather than applying it, and
records a `conflict.detected` event. `resolve_sync_conflict` requires an
explicit human choice (`keepLocal` / `keepRemote`) and records a
`conflict.resolved` event either way — no automatic resolution path
exists. See `docs/roadmap.md` Stage C for the full design and its
current scope (six event types covered, not the full event set).

`sync-server/` (see `docs/roadmap.md` Stage C) never stores an admin
token, invitation code, or access token in plaintext — only a SHA-256
hash (`sync-server/src/auth.rs::hash_token`), with the plaintext
returned to the caller exactly once. All three token checks
(`require_admin`, invitation redemption, `require_project_access`)
compare hashes rather than raw secrets, specifically so a non-constant-
time `==` comparison — which short-circuits on the first differing byte
— cannot leak a timing side channel about the secret itself: finding a
token whose hash matches a target byte sequence incrementally is
infeasible thanks to SHA-256's avalanche property. (`require_admin`
originally compared the raw admin token directly rather than its hash;
fixed during a 2026-08-18 security pass over the Stage B/C network and
auth surfaces.)

An admin can revoke a single organizer's access token
(`GET /admin/projects/:id/access-tokens`,
`POST /admin/projects/:id/access-tokens/:token_id/revoke` — see
`docs/roadmap.md` Stage C) without rotating anyone else's. Revocation
is enforced in exactly one place, `db::authorize_access_token`, which
every authenticated route already calls through
`authorized_access_token_hash` — so it's not possible for a future
route to forget the check the way a per-handler revocation list could
be. The token id these endpoints operate on is a separate, non-secret
column from `token_hash`; the raw bearer token itself is never stored
anywhere, only its hash, and is never returned again after the initial
join response.

Each access token also carries a role (`viewer` / `organizer` / `owner`
— see `docs/roadmap.md` Stage C), and `authorize_access_token` returns
it alongside the project id so every route can enforce its own minimum
role through that same single check. `owner`-role tokens can reach the
same invitation-minting and access-token-management actions as the
admin token, but only for the one project their token is scoped to —
`require_project_access` rejects a mismatched `project_id` before the
role check ever runs, so an owner token for one project cannot be used
to manage a different one. There is deliberately no limit on what role
an owner can grant (including further owners) or whose token an owner
can revoke (including another owner's, or their own) — see the Stage C
roadmap entry for why that's an accepted tradeoff rather than an
oversight.

`/projects/:id/presence` (heartbeat + list, see `docs/roadmap.md` Stage
C) is authenticated like push/pull, not public like the snapshot
endpoints below — it reveals which installations are currently active
on a project, which is organizer-facing coordination information, not
audience-facing content. Both the `POST` (heartbeat) and `GET` (list)
handlers go through the same project-scoped access-token check as
`/events`.

`GET /projects/:id/events/stream` (Stage C, SSE-based real-time sync)
is likewise authenticated with the same project-scoped access token,
not public — it doesn't leak event contents (each notification is a
bare `events` message, carrying no payload), but connecting to it does
confirm to a caller that they hold a valid token for that project, so
it stays behind the same check as everything else on `/projects/:id/*`
other than the deliberately public snapshot endpoints below.

## Public Views (Stage D)

`sync-server`'s `GET /public/projects/:id` and `GET /public/projects/:id/view`
are the one part of that API deliberately reachable with **no** access
token — that's the point of a public view. This is safe only because of
where the allow-listing happens: the desktop app builds the published
snapshot from `LeaderboardRow` (`src/domain/leaderboard.ts`), a shape
that already excludes `participantId` and everything else not needed to
render a public leaderboard, *before* it ever reaches the network. The
server never decides what's safe to expose — it stores and serves
whatever JSON it's given, same trust boundary as `relayed_events`. If a
future public view exposes a different entity, the same rule applies:
build the allow-listed shape client-side, don't ship a broader read model
to the server and filter on the way out.

The static HTML view page (`PUBLIC_SNAPSHOT_VIEW_HTML` in
`sync-server/src/lib.rs`) writes every dynamic value — participant
display names in particular — via `textContent`, never `innerHTML` or
string-interpolated markup, since a snapshot's contents aren't something
the server (or the page rendering it) can vouch for.
