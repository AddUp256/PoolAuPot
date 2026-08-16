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
`twitch`, `youtube`, `obs`, `streamerbot` or `mixitup` — any other namespace
is rejected — and are written to:
- Windows Credential Manager.
- macOS Keychain.
- Linux Secret Service.

The Rust layer never logs a secret value, and the JS wrappers pass it straight
through to `invoke` without storing it in component state any longer than the
form that collects it needs to. No live adapter reads/writes secrets yet —
this is the storage primitive Phase 5/6 live integrations will use once they
exist.

## Integration State

The UI may show non-sensitive chat integration state such as mock mode, disconnected live adapters and missing permission names. It must not show or persist OAuth tokens, refresh tokens, cookies or raw account secrets.

## Logs and Diagnostics

Diagnostic bundles should include version, platform, non-sensitive integration states and errors. They must redact tokens, OAuth refresh data, cookies, local account identifiers and private filesystem paths unless the user explicitly chooses otherwise.

## Imports

CSV and project imports must validate:
- Encoding.
- Column mapping.
- Unexpected formulas or executable payloads.
- Path traversal in bundled project files.
- Duplicate participants and platform identities.

## Sync

Sync should transfer events and conflict metadata, not raw local secrets. Conflict resolution decisions are themselves auditable events.
