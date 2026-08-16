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

Planned storage:
- Windows Credential Manager.
- macOS Keychain.
- Linux Secret Service or an equivalent secure backend.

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
