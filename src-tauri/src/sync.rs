use crate::storage::{DomainEventRecord, RemoteEvent};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

pub type SyncResult<T> = Result<T, String>;

fn client() -> SyncResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| error.to_string())
}

fn events_url(base_url: &str, project_id: &str) -> String {
    format!(
        "{}/projects/{project_id}/events",
        base_url.trim_end_matches('/')
    )
}

#[derive(Deserialize)]
struct JoinResponse {
    #[serde(rename = "accessToken")]
    access_token: String,
}

/// Redeems a single-use invitation code against a self-hosted sync server
/// (see `sync-server/`), returning the project-scoped access token. The
/// caller is responsible for storing it (see `secrets.rs`) — this function
/// only performs the network exchange.
pub async fn join(
    base_url: &str,
    project_id: &str,
    invite_code: &str,
    label: &str,
) -> SyncResult<String> {
    let url = format!(
        "{}/projects/{project_id}/join",
        base_url.trim_end_matches('/')
    );
    let response = client()?
        .post(url)
        .json(&serde_json::json!({ "inviteCode": invite_code, "label": label }))
        .send()
        .await
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(describe_error_response(response).await);
    }

    response
        .json::<JoinResponse>()
        .await
        .map(|body| body.access_token)
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WireEvent {
    id: String,
    project_id: String,
    event_type: String,
    season_id: Option<String>,
    actor_id: String,
    installation_id: String,
    occurred_at: String,
    payload_json: serde_json::Value,
}

impl From<&DomainEventRecord> for WireEvent {
    fn from(event: &DomainEventRecord) -> Self {
        WireEvent {
            id: event.id.clone(),
            project_id: event.project_id.clone(),
            event_type: event.event_type.clone(),
            season_id: event.season_id.clone(),
            actor_id: event.actor_id.clone(),
            installation_id: event.installation_id.clone(),
            occurred_at: event.occurred_at.clone(),
            payload_json: event.payload.clone(),
        }
    }
}

#[derive(Deserialize)]
struct PushResponse {
    #[serde(rename = "acceptedCount")]
    accepted_count: usize,
}

/// Pushes a batch of already-local domain events to a sync server. Pushing
/// is idempotent server-side (a known event id is a no-op), so on a partial
/// failure it is always safe to retry the same batch rather than needing to
/// track exactly which events made it through.
pub async fn push_events(
    base_url: &str,
    project_id: &str,
    access_token: &str,
    events: &[DomainEventRecord],
) -> SyncResult<usize> {
    if events.is_empty() {
        return Ok(0);
    }

    let wire_events: Vec<WireEvent> = events.iter().map(WireEvent::from).collect();
    let response = client()?
        .post(events_url(base_url, project_id))
        .bearer_auth(access_token)
        .json(&serde_json::json!({ "events": wire_events }))
        .send()
        .await
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(describe_error_response(response).await);
    }

    response
        .json::<PushResponse>()
        .await
        .map(|body| body.accepted_count)
        .map_err(|error| error.to_string())
}

/// Pulls events for a project from a sync server, optionally after a given
/// event id cursor (see `storage::get_sync_cursor` /
/// `storage::apply_remote_events`, which is where the returned events get
/// applied to local state). `since: None` fetches the full history.
pub async fn pull_events(
    base_url: &str,
    project_id: &str,
    access_token: &str,
    since: Option<&str>,
) -> SyncResult<Vec<RemoteEvent>> {
    let mut url =
        url::Url::parse(&events_url(base_url, project_id)).map_err(|error| error.to_string())?;
    if let Some(cursor) = since {
        url.query_pairs_mut().append_pair("since", cursor);
    }

    let response = client()?
        .get(url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(describe_error_response(response).await);
    }

    response
        .json::<Vec<RemoteEvent>>()
        .await
        .map_err(|error| error.to_string())
}

/// Records that this installation is currently active. No response body
/// — the server just timestamps the calling access token.
pub async fn send_presence_heartbeat(
    base_url: &str,
    project_id: &str,
    access_token: &str,
) -> SyncResult<()> {
    let url = format!(
        "{}/projects/{project_id}/presence",
        base_url.trim_end_matches('/')
    );
    let response = client()?
        .post(url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(describe_error_response(response).await);
    }

    Ok(())
}

/// One row per joined installation of a project, `None` for
/// `last_seen_at` if that installation has never sent a heartbeat.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceEntry {
    pub label: String,
    pub last_seen_at: Option<String>,
}

pub async fn list_presence(
    base_url: &str,
    project_id: &str,
    access_token: &str,
) -> SyncResult<Vec<PresenceEntry>> {
    let url = format!(
        "{}/projects/{project_id}/presence",
        base_url.trim_end_matches('/')
    );
    let response = client()?
        .get(url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(describe_error_response(response).await);
    }

    response
        .json::<Vec<PresenceEntry>>()
        .await
        .map_err(|error| error.to_string())
}

/// Opens the sync server's SSE stream for a project (see
/// `stream_events` in `sync-server/src/lib.rs`) and resolves as soon as a
/// single `events` notification arrives -- i.e. the moment the server has
/// accepted a push of new events from some other installation. Does not
/// hand back the events themselves; the caller is expected to react by
/// calling `pull_events`, reusing the existing pull/apply path instead of
/// duplicating event data over a second channel.
///
/// This function connects, waits for exactly one notification, then
/// returns -- it does not keep the connection open across multiple
/// notifications. Reconnecting per notification is simpler to reason
/// about than a persistent stream (no background-task lifecycle to start,
/// stop, or restart on mode changes) and the reconnect overhead is
/// negligible at the notification frequency this app expects; the caller
/// is expected to call this again in a loop for the next one.
///
/// Errors (server unreachable, connection dropped, stream ended) are
/// returned rather than retried here -- see `SyncPanel`'s realtime-mode
/// listener effect in `src/App.tsx`, which backs off briefly before
/// calling this again after an error, so a temporarily unreachable server
/// doesn't cause a tight reconnect loop.
pub async fn wait_for_next_event_notification(
    base_url: &str,
    project_id: &str,
    access_token: &str,
) -> SyncResult<()> {
    let url = format!(
        "{}/projects/{project_id}/events/stream",
        base_url.trim_end_matches('/')
    );
    let response = client()?
        .get(url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(describe_error_response(response).await);
    }

    let mut stream = response.bytes_stream();
    let mut buffer = String::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| error.to_string())?;
        buffer.push_str(&String::from_utf8_lossy(&chunk));

        // SSE records are terminated by a blank line. Drain each complete
        // record as it arrives; keep-alive comments produce their own
        // records that just don't match and get skipped, so the buffer
        // never grows past one record's worth of pending data.
        while let Some(boundary) = buffer.find("\n\n") {
            let record = buffer[..boundary].to_string();
            buffer.drain(..boundary + 2);
            if record.lines().any(|line| line == "event: events") {
                return Ok(());
            }
        }
    }

    Err("sync server closed the event stream".to_string())
}

/// Publishes (overwrites) a project's public view snapshot on the sync
/// server. `snapshot` is opaque to this function — the caller (a Tauri
/// command, see `lib.rs`) builds it from data the frontend already
/// computed (the leaderboard), keeping the allow-list decision entirely
/// on the desktop side rather than trusting the server to filter
/// anything.
pub async fn publish_public_snapshot(
    base_url: &str,
    project_id: &str,
    access_token: &str,
    snapshot: &serde_json::Value,
) -> SyncResult<()> {
    let url = format!(
        "{}/projects/{project_id}/public-snapshot",
        base_url.trim_end_matches('/')
    );
    let response = client()?
        .put(url)
        .bearer_auth(access_token)
        .json(snapshot)
        .send()
        .await
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(describe_error_response(response).await);
    }

    Ok(())
}

/// The URL an organizer can share for anyone to view the published
/// snapshot in a browser — no access token needed to read it. Pure string
/// construction, no network call.
pub fn public_snapshot_view_url(base_url: &str, project_id: &str) -> String {
    format!(
        "{}/public/projects/{project_id}/view",
        base_url.trim_end_matches('/')
    )
}

async fn describe_error_response(response: reqwest::Response) -> String {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if body.is_empty() {
        format!("sync server returned HTTP {status}")
    } else {
        format!("sync server returned HTTP {status}: {body}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event(id: &str) -> DomainEventRecord {
        DomainEventRecord {
            id: id.to_string(),
            event_type: "participant.registered".to_string(),
            project_id: "project_poolaupot".to_string(),
            season_id: None,
            actor_id: "user_creator".to_string(),
            installation_id: "install_local".to_string(),
            occurred_at: "2026-08-16T21:00:00.000Z".to_string(),
            payload: serde_json::json!({ "displayName": "Nova" }),
            sync_state: "local".to_string(),
            created_at: "2026-08-16T21:00:00.000Z".to_string(),
        }
    }

    #[test]
    fn wire_event_uses_the_server_expected_field_names() {
        let event = sample_event("event_1");
        let wire = WireEvent::from(&event);
        let json = serde_json::to_value(&wire).expect("wire event should serialize");

        assert_eq!(json["id"], "event_1");
        assert_eq!(json["projectId"], "project_poolaupot");
        assert_eq!(json["eventType"], "participant.registered");
        assert_eq!(json["payloadJson"]["displayName"], "Nova");
        // sync_state/created_at are local-only bookkeeping and must not leak
        // onto the wire.
        assert!(json.get("syncState").is_none());
        assert!(json.get("createdAt").is_none());
    }

    #[tokio::test]
    async fn push_events_is_a_no_op_for_an_empty_batch() {
        let pushed = push_events("http://127.0.0.1:1", "project_poolaupot", "token", &[])
            .await
            .expect("empty batch should not require a network call");
        assert_eq!(pushed, 0);
    }

    #[tokio::test]
    async fn push_events_fails_cleanly_when_the_server_is_unreachable() {
        let event = sample_event("event_1");
        // Port 1 is a reserved, never-listening port — this proves the
        // client surfaces a clean error rather than hanging or panicking,
        // without depending on a real server being reachable in CI.
        let result =
            push_events("http://127.0.0.1:1", "project_poolaupot", "token", &[event]).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn pull_events_fails_cleanly_when_the_server_is_unreachable() {
        let result = pull_events("http://127.0.0.1:1", "project_poolaupot", "token", None).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn publish_public_snapshot_fails_cleanly_when_the_server_is_unreachable() {
        let snapshot = serde_json::json!({ "projectName": "x", "leaderboard": [] });
        let result = publish_public_snapshot(
            "http://127.0.0.1:1",
            "project_poolaupot",
            "token",
            &snapshot,
        )
        .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn send_presence_heartbeat_fails_cleanly_when_the_server_is_unreachable() {
        let result =
            send_presence_heartbeat("http://127.0.0.1:1", "project_poolaupot", "token").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn list_presence_fails_cleanly_when_the_server_is_unreachable() {
        let result = list_presence("http://127.0.0.1:1", "project_poolaupot", "token").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn wait_for_next_event_notification_fails_cleanly_when_the_server_is_unreachable() {
        let result =
            wait_for_next_event_notification("http://127.0.0.1:1", "project_poolaupot", "token")
                .await;
        assert!(result.is_err());
    }

    #[test]
    fn presence_entry_uses_the_server_expected_field_names() {
        let entry = PresenceEntry {
            label: "Installation A".to_string(),
            last_seen_at: Some("2026-08-18T10:00:00.000Z".to_string()),
        };
        let json = serde_json::to_value(&entry).expect("presence entry should serialize");
        assert_eq!(json["label"], "Installation A");
        assert_eq!(json["lastSeenAt"], "2026-08-18T10:00:00.000Z");
    }

    #[test]
    fn public_snapshot_view_url_points_at_the_static_view_page() {
        assert_eq!(
            public_snapshot_view_url("http://mon-serveur:8787/", "project_poolaupot"),
            "http://mon-serveur:8787/public/projects/project_poolaupot/view"
        );
    }
}
