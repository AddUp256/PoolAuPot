# PoolAuPot Sync Server

A small, self-hosted relay for PoolAuPot's multi-organizer sync (Phase 7).
You — the organizer — run this yourself; nothing about it depends on
PoolAuPot's authors hosting anything, and there is no third-party account
to create for it to work. This matches the app's local-first principle:
sync is opt-in infrastructure you control, not a mandatory cloud service.

## What it does (and does not do)

It relays the desktop app's existing event journal (`domain_events`)
between installations that are working on the same project, so multiple
organizers can co-run a tournament. It does **not** store secrets (Twitch/
OBS/etc. credentials never leave the desktop app — see
`../docs/security.md`), and it does not interpret or validate event
payloads — it stores and forwards opaque JSON, exactly like the local
SQLite journal already does.

The Tauri app now has a real client (`../src-tauri/src/sync.rs`) that can
join a server via invitation code, push local events, and pull events back
down. Applying pulled events locally has a read-model projector for
most event types (participants, matches, leaderboard/normalization
settings, queues, draws, CSV-import rollback). Two are deliberately
recorded-only rather than reflected: `automation.rules.changed` (its
current payload doesn't carry enough to reconstruct a rule) and
asset-link changes (a local absolute filesystem path, meaningful only
on the installation that set it). See `../docs/roadmap.md` Stage C for
the full list and why.

## Running it

```bash
# Generate a secret first — this is the only credential that authorizes
# creating projects and invitations on your server.
openssl rand -base64 32
```

```bash
POOLAUPOT_SYNC_ADMIN_TOKEN=<the secret above> docker compose up -d --build
```

Or without Docker:

```bash
POOLAUPOT_SYNC_ADMIN_TOKEN=<secret> cargo run --release --bin poolaupot-sync-server
```

### Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `POOLAUPOT_SYNC_ADMIN_TOKEN` | randomly generated per run if unset | Bearer token for admin endpoints (create projects/invitations). Set a fixed value for a real deployment — a run-only generated token means every restart invalidates admin access. |
| `POOLAUPOT_SYNC_DB_PATH` | `data/sync.sqlite` | Where the relay's own SQLite file lives. Point this at the mounted volume in production. |
| `POOLAUPOT_SYNC_PORT` | `8787` | Port to listen on. |

Put this behind a reverse proxy (Caddy, nginx, Traefik) for TLS if it's
reachable outside your own machine/LAN — the server itself only speaks
plain HTTP.

## API

All bodies and responses are JSON, camelCase.

| Method | Path | Auth | Purpose |
| --- | --- | --- | --- |
| GET | `/health` | none | Liveness check. |
| POST | `/admin/projects` | admin token | Register a project (`{ id, name }`). |
| POST | `/admin/projects/:id/invitations` | admin token | Mint a single-use invite code (`{ label, role? }` → `{ code }`). `role` is one of `viewer`/`organizer`/`owner`, defaulting to `organizer` if omitted. |
| POST | `/projects/:id/invitations` | access token with `owner` role, for that project | Same as above, but callable by a project owner instead of the server admin — scoped to just their own project. |
| POST | `/projects/:id/join` | none (uses the invite code) | Redeem an invite code for a project-scoped access token (`{ inviteCode, label }` → `{ accessToken }`), carrying the role the invitation was minted with. |
| GET | `/admin/projects/:id/access-tokens` | admin token | List every access token ever issued for the project (`id`, `label`, `role`, `createdAt`, `lastSeenAt`, `revokedAt`), including already-revoked ones. The token itself is never included — only its non-secret `id`. |
| GET | `/projects/:id/access-tokens` | access token with `owner` role, for that project | Same as above, but for a project owner managing their own project. |
| POST | `/admin/projects/:id/access-tokens/:tokenId/revoke` | admin token | Revoke one organizer's access without rotating anyone else's. Idempotent (revoking an already-revoked token keeps its original timestamp); `404` if `tokenId` doesn't match any token for this project. |
| POST | `/projects/:id/access-tokens/:tokenId/revoke` | access token with `owner` role, for that project | Same as above, but for a project owner. |
| POST | `/projects/:id/events` | access token, `organizer` role or higher | Push a batch of events (`{ events: [...] }` → `{ acceptedCount }`). Idempotent: re-pushing an already-known event id is a no-op. |
| GET | `/projects/:id/events?since=<eventId>` | access token, `viewer` role or higher | Pull events after a cursor. Omit `since` for the full history. Ordered by server-assigned sequence, not by timestamp — events pushed in the same batch share one received-at timestamp, so timestamp ordering would be ambiguous. |
| GET | `/projects/:id/events/stream` | access token, `viewer` role or higher | Server-sent-events stream. Emits a bare `events` message the instant a push accepts at least one new event for this project — no payload, just a signal to call `GET /projects/:id/events` again. The connection stays open with periodic keep-alive comments; a client typically reconnects after each notification rather than holding one connection open indefinitely. |
| POST | `/projects/:id/presence` | access token, `viewer` role or higher | Heartbeat: mark the calling installation as currently active. No body, `204 No Content` on success. |
| GET | `/projects/:id/presence` | access token, `viewer` role or higher | List every installation joined to the project with its label and last heartbeat time (`null` if it never sent one), most recently seen first. |
| PUT | `/projects/:id/public-snapshot` | access token, `organizer` role or higher | Publish (overwrite) the project's public view snapshot — an arbitrary JSON body, opaque to this server just like events. |
| GET | `/public/projects/:id` | **none, by design** | Read the currently published snapshot as JSON. 404 if nothing has been published yet. |
| GET | `/public/projects/:id/view` | **none, by design** | A static, project-agnostic HTML page that fetches the JSON endpoint above client-side and renders it as a leaderboard table. Every dynamic value is written via `textContent`, never `innerHTML`, since the snapshot's fields (participant display names in particular) aren't something this server can vouch for. |

Access tokens and invite codes are only ever returned once, in the
response to the call that created them; only their SHA-256 hash is stored.

The two `/public/...` routes are the one part of this server meant to be
reachable by anyone, not just an installation that joined the project —
that's the whole point of a public view (see `../docs/roadmap.md` Stage
D). Nothing else in this API is unauthenticated.

### Roles

Every access token (and the invitation that mints it) carries a role:

- `viewer` — can only read: pull events, read presence, listen on the
  SSE stream.
- `organizer` — everything `viewer` can, plus push events and publish
  the public snapshot. This is the default if `role` is omitted when
  minting an invitation, and is exactly what every access token could
  do before roles existed.
- `owner` — everything `organizer` can, plus mint invitations and
  list/revoke access tokens for its own project (the `/projects/:id/...`
  routes above, as opposed to the `/admin/...` ones), without needing
  the server's one global admin token.

An owner can grant any role, including further owners, and can revoke
any token for its project, including another owner's or its own — there
is no built-in limit on this; the admin token can always recover a
project by minting a fresh owner invitation.

## Testing

```bash
cargo test
```

`tests/api.rs` drives the router directly (no real network socket) against
a temporary SQLite database per test, covering auth enforcement, invite
single-use, cross-project token isolation, event push idempotency, and
cursor pagination.
