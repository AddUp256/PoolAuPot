# Chat Commands

PoolAuPot now has a small mocked chat-command layer for preparing Twitch and YouTube ingestion without storing platform tokens.

## Supported Commands

- `!inscription [pseudo]`: prepares a participant registration. When no pseudo is provided, the chat display name is used.
- `!register [pseudo]`: English alias for `!inscription`.
- `!join`: marks the viewer as joining the participation queue.
- `!leave`: marks the viewer as leaving the participation queue.

Commands are parsed case-insensitively. Unsupported commands and ordinary chat messages are returned as `unknown` so the UI can ignore them without creating an audit event.

## Mock Adapter

The current adapter in `src/infrastructure/mockChatAdapter.ts` builds synthetic chat messages with:

- a platform (`twitch` or `youtube`);
- a display name;
- a stable platform identity;
- the raw message text;
- a received timestamp.

The React panel uses these messages to parse commands and, when a SQLite project exists, apply them through the Tauri storage layer:

- registrations create or reuse a participant identity, then emit `participant.registered` and `identity.linked` when a new identity is created;
- joins create or reuse a participant identity, create the default open chat queue when needed, then insert an active `queue_entries` row and emit `participation.joined`;
- leaves close the active `queue_entries` row and emit `participation.left`;
- ambiguous same-name identities create a pending identity-link review instead of joining the queue.

In web preview, the panel still behaves as a parser and in-memory audit simulator because Tauri commands are unavailable.

## SQLite Command Surface

- `apply_chat_command`: applies parsed `register`, `join` and `leave` commands atomically.
- `list_project_queue_entries`: returns current and historical queue entries for the project.

Applied chat events include the platform, stable platform identity, source message id and raw text. OAuth tokens and platform secrets are not stored.

## Integration Health

The dock and chat panel evaluate each platform with a small status model:

- `Mock`: local simulator can parse and apply messages, while live OAuth is not connected.
- `Live`: live adapter is connected and every required read permission is present.
- `Permissions`: live adapter is connected but one or more required read permissions are missing.
- `Déconnecté`: live adapter is selected but no usable connection exists.
- `Off`: the source is disabled for the project setup.

Current required live permissions are `chat:read` for Twitch and `youtube.liveChatMessages.readonly` for YouTube.

## Next Live Boundaries

- Keep Twitch and YouTube OAuth secrets in OS secure storage only.
- Route live messages through the same parser before writing participant or queue mutations.
- Add live opt-in adapter tests against Twitch and YouTube without committing credentials.
