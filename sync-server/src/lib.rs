pub mod auth;
pub mod db;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        Html,
    },
    routing::{get, post, put},
    Json, Router,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    convert::Infallible,
    env,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex as StdMutex},
};
use tokio::sync::{broadcast, Mutex};
use tokio_stream::{wrappers::BroadcastStream, Stream, StreamExt};

#[derive(Clone)]
pub struct AppState {
    db: Arc<Mutex<Connection>>,
    admin_token: Arc<str>,
    // One broadcast channel per project, created lazily on first push or
    // first stream subscriber. A plain std Mutex is enough here (never
    // held across an .await) -- this only guards map lookups/inserts, not
    // the database.
    event_channels: Arc<StdMutex<HashMap<String, broadcast::Sender<()>>>>,
}

impl AppState {
    pub fn new(connection: Connection, admin_token: &str) -> Self {
        Self {
            db: Arc::new(Mutex::new(connection)),
            admin_token: Arc::from(admin_token),
            event_channels: Arc::new(StdMutex::new(HashMap::new())),
        }
    }
}

/// Returns the broadcast sender for a project's event-stream notifications,
/// creating its channel on first use. Senders are cheap and kept for the
/// lifetime of the server process rather than cleaned up when subscriber
/// count drops to zero -- projects are created by an admin through a
/// controlled endpoint, not attacker-suppliable, so this can't be used to
/// grow the map unboundedly.
fn project_event_sender(state: &AppState, project_id: &str) -> broadcast::Sender<()> {
    let mut channels = state
        .event_channels
        .lock()
        .expect("event channel map lock should not be poisoned");
    channels
        .entry(project_id.to_string())
        .or_insert_with(|| broadcast::channel(16).0)
        .clone()
}

pub async fn run() {
    let admin_token = env::var("POOLAUPOT_SYNC_ADMIN_TOKEN").unwrap_or_else(|_| {
        let generated = auth::generate_token();
        eprintln!(
            "POOLAUPOT_SYNC_ADMIN_TOKEN not set; generated a token for this run only: {generated}"
        );
        eprintln!("Set POOLAUPOT_SYNC_ADMIN_TOKEN to a fixed secret for a persistent deployment.");
        generated
    });

    let db_path = env::var("POOLAUPOT_SYNC_DB_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/sync.sqlite"));
    let connection = db::open(&db_path).expect("sync database should open");

    let port: u16 = env::var("POOLAUPOT_SYNC_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(8787);

    let app = build_router(AppState::new(connection, &admin_token));

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("sync server should bind its port");
    println!("poolaupot-sync-server listening on {addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("sync server should run");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/admin/projects", post(create_project))
        .route(
            "/admin/projects/{project_id}/invitations",
            post(create_invitation),
        )
        .route(
            "/admin/projects/{project_id}/access-tokens",
            get(list_access_tokens),
        )
        .route(
            "/admin/projects/{project_id}/access-tokens/{token_id}/revoke",
            post(revoke_access_token),
        )
        .route("/projects/{project_id}/join", post(join_project))
        .route(
            "/projects/{project_id}/invitations",
            post(create_project_invitation),
        )
        .route(
            "/projects/{project_id}/access-tokens",
            get(list_project_access_tokens),
        )
        .route(
            "/projects/{project_id}/access-tokens/{token_id}/revoke",
            post(revoke_project_access_token),
        )
        .route(
            "/projects/{project_id}/events",
            post(push_events).get(pull_events),
        )
        .route("/projects/{project_id}/events/stream", get(stream_events))
        .route(
            "/projects/{project_id}/presence",
            post(send_presence_heartbeat).get(get_presence),
        )
        .route(
            "/projects/{project_id}/public-snapshot",
            put(publish_public_snapshot),
        )
        .route("/public/projects/{project_id}", get(get_public_snapshot))
        .route(
            "/public/projects/{project_id}/view",
            get(get_public_snapshot_view),
        )
        .with_state(state)
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "poolaupot-sync-server",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

#[derive(Deserialize)]
struct CreateProjectRequest {
    id: String,
    name: String,
}

async fn create_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateProjectRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    require_admin(&headers, &state)?;

    let connection = state.db.lock().await;
    let timestamp = db::current_timestamp(&connection)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    db::create_project(&connection, &body.id, &body.name, &timestamp)
        .map_err(|error| (StatusCode::CONFLICT, error.to_string()))?;

    Ok(StatusCode::CREATED)
}

#[derive(Deserialize)]
struct CreateInvitationRequest {
    label: String,
    /// Optional so every pre-existing caller (including the CLI/curl
    /// examples in `sync-server/README.md`) keeps working unchanged --
    /// omitting it mints exactly what every invitation used to grant,
    /// before roles existed.
    #[serde(default = "default_role")]
    role: String,
}

fn default_role() -> String {
    "organizer".to_string()
}

#[derive(Serialize)]
struct CreateInvitationResponse {
    code: String,
}

/// Shared by the admin-gated and owner-gated invitation-minting routes --
/// the two differ only in *who* is allowed to call this, not in what
/// minting an invitation does.
async fn mint_invitation(
    state: &AppState,
    project_id: &str,
    body: &CreateInvitationRequest,
) -> Result<Json<CreateInvitationResponse>, (StatusCode, String)> {
    if db::role_rank(&body.role).is_none() {
        return Err((
            StatusCode::BAD_REQUEST,
            format!(
                "unknown role '{}'; expected one of {:?}",
                body.role,
                db::VALID_ROLES
            ),
        ));
    }

    let connection = state.db.lock().await;
    if !db::project_exists(&connection, project_id).unwrap_or(false) {
        return Err((
            StatusCode::NOT_FOUND,
            format!("project {project_id} not found"),
        ));
    }

    let code = auth::generate_token();
    let timestamp = db::current_timestamp(&connection)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    db::create_invitation(
        &connection,
        &auth::hash_token(&code),
        project_id,
        &body.label,
        &body.role,
        &timestamp,
    )
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(Json(CreateInvitationResponse { code }))
}

/// Admin-gated: the server operator can mint an invitation for any
/// project, of any role -- including the very first `owner` invitation a
/// project needs, since nothing else can create one.
async fn create_invitation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Json(body): Json<CreateInvitationRequest>,
) -> Result<Json<CreateInvitationResponse>, (StatusCode, String)> {
    require_admin(&headers, &state)?;
    mint_invitation(&state, &project_id, &body).await
}

/// Owner-gated: once a project has at least one `owner`-role access
/// token, that installation can mint further invitations -- of any role,
/// including more owners -- for its own project, without the server
/// operator's admin token. This is the actual point of the `owner` role:
/// delegating project administration without widening who holds
/// server-wide power over every other project.
async fn create_project_invitation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Json(body): Json<CreateInvitationRequest>,
) -> Result<Json<CreateInvitationResponse>, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "owner").await?;
    mint_invitation(&state, &project_id, &body).await
}

/// Shared listing logic for the admin-gated and owner-gated access-token
/// routes. Lists every token ever issued for a project, including
/// already-revoked ones -- the audit trail for "who currently has
/// access," not just the active set.
async fn fetch_access_tokens(
    state: &AppState,
    project_id: &str,
) -> Result<Json<Vec<db::AccessTokenSummary>>, (StatusCode, String)> {
    let connection = state.db.lock().await;
    let tokens = db::list_access_tokens(&connection, project_id)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(Json(tokens))
}

async fn list_access_tokens(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<db::AccessTokenSummary>>, (StatusCode, String)> {
    require_admin(&headers, &state)?;
    fetch_access_tokens(&state, &project_id).await
}

async fn list_project_access_tokens(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<db::AccessTokenSummary>>, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "owner").await?;
    fetch_access_tokens(&state, &project_id).await
}

/// Shared revocation logic for the admin-gated and owner-gated revoke
/// routes. Revokes one access token by its `id` (from
/// `list_access_tokens`/`fetch_access_tokens`, not the token itself,
/// which this server never exposes once issued) -- the point of this
/// endpoint is that a departed or compromised organizer's access can be
/// cut off without rotating every other installation's token. Takes
/// effect immediately: `db::authorize_access_token`, the one check every
/// authenticated route goes through, excludes revoked tokens.
async fn do_revoke_access_token(
    state: &AppState,
    project_id: &str,
    token_id: &str,
) -> Result<StatusCode, (StatusCode, String)> {
    let connection = state.db.lock().await;
    let timestamp = db::current_timestamp(&connection)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let found = db::revoke_access_token(&connection, project_id, token_id, &timestamp)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    if !found {
        return Err((
            StatusCode::NOT_FOUND,
            "access token not found for this project".to_string(),
        ));
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn revoke_access_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((project_id, token_id)): Path<(String, String)>,
) -> Result<StatusCode, (StatusCode, String)> {
    require_admin(&headers, &state)?;
    do_revoke_access_token(&state, &project_id, &token_id).await
}

/// Owner-gated: a project owner can revoke another token for their own
/// project -- including another owner's, or even their own (there is no
/// protection against an owner locking every owner out of a project; the
/// server operator's admin token can always mint a fresh owner invitation
/// to recover, see `create_invitation`).
async fn revoke_project_access_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((project_id, token_id)): Path<(String, String)>,
) -> Result<StatusCode, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "owner").await?;
    do_revoke_access_token(&state, &project_id, &token_id).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JoinProjectRequest {
    invite_code: String,
    label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JoinProjectResponse {
    access_token: String,
}

async fn join_project(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    Json(body): Json<JoinProjectRequest>,
) -> Result<Json<JoinProjectResponse>, (StatusCode, String)> {
    let connection = state.db.lock().await;
    let code_hash = auth::hash_token(&body.invite_code);

    let invitation = db::find_invitation(&connection, &code_hash)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .ok_or((
            StatusCode::UNAUTHORIZED,
            "invalid invitation code".to_string(),
        ))?;

    if invitation.project_id != project_id {
        return Err((
            StatusCode::UNAUTHORIZED,
            "invitation code is for a different project".to_string(),
        ));
    }
    if invitation.redeemed_at.is_some() {
        return Err((
            StatusCode::GONE,
            "invitation code has already been used".to_string(),
        ));
    }

    let access_token = auth::generate_token();
    let timestamp = db::current_timestamp(&connection)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    db::create_access_token(
        &connection,
        &auth::hash_token(&access_token),
        &project_id,
        &body.label,
        &invitation.role,
        &timestamp,
    )
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    db::mark_invitation_redeemed(&connection, &code_hash, &timestamp)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(Json(JoinProjectResponse { access_token }))
}

#[derive(Deserialize)]
struct PushEventsRequest {
    events: Vec<db::RelayedEvent>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PushEventsResponse {
    accepted_count: usize,
}

async fn push_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Json(body): Json<PushEventsRequest>,
) -> Result<Json<PushEventsResponse>, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "organizer").await?;

    let connection = state.db.lock().await;
    let timestamp = db::current_timestamp(&connection)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let mut accepted_count = 0;

    for event in &body.events {
        if event.project_id != project_id {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("event {} does not belong to project {project_id}", event.id),
            ));
        }
        let inserted = db::insert_event_if_new(&connection, event, &timestamp)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
        if inserted {
            accepted_count += 1;
        }
    }

    if accepted_count > 0 {
        // A send error just means no one is currently subscribed to this
        // project's stream -- not a failure of the push itself.
        let _ = project_event_sender(&state, &project_id).send(());
    }

    Ok(Json(PushEventsResponse { accepted_count }))
}

/// Server-sent-events endpoint for genuine push-based real-time sync (as
/// opposed to `SyncPanel`'s polling-interval modes on the client). Emits an
/// `events` message the moment `push_events` accepts at least one new
/// event for this project; carries no payload -- the client is expected to
/// react by calling `pull_events`, reusing the existing pull/apply path
/// rather than duplicating event data over a second channel. Each
/// connection is torn down and reopened by the client after it reacts to a
/// single notification (see `sync::wait_for_next_event_notification` in
/// `src-tauri`), so this does not need to track "already notified"
/// state per subscriber.
async fn stream_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "viewer").await?;

    let receiver = project_event_sender(&state, &project_id).subscribe();
    let stream = BroadcastStream::new(receiver).filter_map(|notification| {
        // A lagged receiver (too many notifications while disconnected)
        // just means it missed one -- the client's periodic fallback
        // interval covers that case, so we simply skip it here rather
        // than erroring the whole connection.
        notification
            .ok()
            .map(|()| Ok(Event::default().event("events").data("changed")))
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

#[derive(Deserialize)]
struct PullEventsQuery {
    since: Option<String>,
}

async fn pull_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Query(query): Query<PullEventsQuery>,
) -> Result<Json<Vec<db::RelayedEvent>>, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "viewer").await?;

    let connection = state.db.lock().await;
    let events = db::events_since(&connection, &project_id, query.since.as_deref(), 500)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(Json(events))
}

/// Records that the calling installation is currently active. Uses the
/// access token's own row (`access_tokens.last_seen_at`) rather than a
/// separate presence table — one already exists per joined installation,
/// labeled at join time, which is exactly the identity presence needs to
/// report against.
async fn send_presence_heartbeat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let token_hash = authorized_access_token_hash(&headers, &state, &project_id, "viewer").await?;

    let connection = state.db.lock().await;
    let timestamp = db::current_timestamp(&connection)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    db::touch_access_token_last_seen(&connection, &token_hash, &timestamp)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}

/// Unlike the public snapshot, presence is authenticated: it reveals
/// which of a project's organizers are currently active, which is
/// organizer-facing coordination information, not something meant for
/// the public.
async fn get_presence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<db::PresenceEntry>>, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "viewer").await?;

    let connection = state.db.lock().await;
    let entries = db::list_presence(&connection, &project_id)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(Json(entries))
}

/// Publishes (overwrites) the project's public view snapshot. The body is
/// stored as opaque JSON, same trust boundary as `relayed_events` -- this
/// server never interprets its shape, only the desktop app (which builds
/// it) and the static page served by `get_public_snapshot_view` (which
/// fetches it back over the public read endpoint) need to agree on what's
/// inside. Gated by the same project-scoped access token as push/pull:
/// only an installation that has joined the project can publish on its
/// behalf.
async fn publish_public_snapshot(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<StatusCode, (StatusCode, String)> {
    require_project_access(&headers, &state, &project_id, "organizer").await?;

    let connection = state.db.lock().await;
    let timestamp = db::current_timestamp(&connection)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    db::upsert_public_snapshot(&connection, &project_id, &body.to_string(), &timestamp)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}

/// No auth on purpose: this is the one endpoint meant to be reachable by
/// anyone, not just installations that joined the project. Whatever was
/// published is exactly what's returned -- the allow-listing happened on
/// the desktop app's side when it built the snapshot, not here.
async fn get_public_snapshot(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let connection = state.db.lock().await;
    let record = db::find_public_snapshot(&connection, &project_id)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .ok_or((
            StatusCode::NOT_FOUND,
            "no public snapshot has been published for this project".to_string(),
        ))?;

    Ok(Json(record.payload_json))
}

/// Serves a static, project-agnostic HTML page (`PUBLIC_SNAPSHOT_VIEW_HTML`)
/// that fetches `get_public_snapshot` client-side and renders it. Keeping
/// the rendering in static JS rather than server-side templating means
/// this handler — like every other one that touches `payload_json` — never
/// has to parse or trust the snapshot's contents; only the browser
/// receiving its own fetch response does, and every dynamic value it
/// writes goes through `textContent`, never `innerHTML`, since the
/// snapshot's fields (organizer- and participant-supplied display names in
/// particular) are not something this server can vouch for.
async fn get_public_snapshot_view(Path(_project_id): Path<String>) -> Html<&'static str> {
    Html(PUBLIC_SNAPSHOT_VIEW_HTML)
}

const PUBLIC_SNAPSHOT_VIEW_HTML: &str = r#"<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Classement</title>
<style>
  body { font-family: system-ui, sans-serif; background: #0f172a; color: #e2e8f0; margin: 0; padding: 2rem; }
  h1 { margin: 0 0 0.25rem; }
  .meta { color: #94a3b8; font-size: 0.9rem; margin-bottom: 1.5rem; }
  table { border-collapse: collapse; width: 100%; max-width: 640px; }
  th, td { text-align: left; padding: 0.5rem 0.75rem; border-bottom: 1px solid #1e293b; }
  th { color: #94a3b8; font-weight: 600; font-size: 0.85rem; text-transform: uppercase; }
  tbody tr:first-child td { font-weight: 700; }
  .error { color: #fca5a5; }
</style>
</head>
<body>
<h1 id="project-name">Classement</h1>
<p class="meta" id="generated-at"></p>
<table id="leaderboard-table" hidden>
  <thead>
    <tr><th>#</th><th>Participant</th><th>Pts</th><th>V</th><th>N</th><th>D</th><th>%V</th></tr>
  </thead>
  <tbody id="leaderboard-body"></tbody>
</table>
<p id="status"></p>
<script>
(function () {
  var parts = window.location.pathname.split('/').filter(Boolean);
  var projectId = parts[parts.length - 2];
  var apiUrl = '/public/projects/' + encodeURIComponent(projectId);

  fetch(apiUrl)
    .then(function (response) {
      if (!response.ok) {
        throw new Error(
          response.status === 404
            ? "Aucune vue publique n'a encore ete publiee pour ce projet."
            : 'Erreur ' + response.status
        );
      }
      return response.json();
    })
    .then(function (snapshot) {
      var projectName = typeof snapshot.projectName === 'string' ? snapshot.projectName : 'Classement';
      document.getElementById('project-name').textContent = projectName;
      document.title = projectName + ' - Classement';
      if (typeof snapshot.generatedAt === 'string') {
        document.getElementById('generated-at').textContent = 'Mis a jour : ' + snapshot.generatedAt;
      }

      var rows = Array.isArray(snapshot.leaderboard) ? snapshot.leaderboard : [];
      var body = document.getElementById('leaderboard-body');
      rows.forEach(function (row, index) {
        var tr = document.createElement('tr');
        var winRatePercent = Math.round((Number(row.winRate) || 0) * 100);
        var cells = [
          index + 1,
          row.displayName,
          row.points,
          row.wins,
          row.draws,
          row.losses,
          winRatePercent + '%'
        ];
        cells.forEach(function (value) {
          var td = document.createElement('td');
          td.textContent = String(value);
          tr.appendChild(td);
        });
        body.appendChild(tr);
      });
      document.getElementById('leaderboard-table').hidden = false;
    })
    .catch(function (error) {
      var status = document.getElementById('status');
      status.textContent = error.message;
      status.className = 'error';
    });
})();
</script>
</body>
</html>
"#;

/// Compares the presented token against the admin token by hash rather
/// than `==` on the raw secret. A direct string comparison short-circuits
/// on the first differing byte, which leaks a timing side channel an
/// attacker could in principle use to guess the token byte by byte;
/// hashing first defeats that (finding a token whose hash matches a
/// target byte sequence incrementally is infeasible thanks to SHA-256's
/// avalanche property), matching the same reasoning already applied to
/// invitation codes and access tokens elsewhere in this file.
fn require_admin(headers: &HeaderMap, state: &AppState) -> Result<(), (StatusCode, String)> {
    match bearer_token(headers) {
        Some(token) if auth::hash_token(token) == auth::hash_token(state.admin_token.as_ref()) => {
            Ok(())
        }
        _ => Err((
            StatusCode::UNAUTHORIZED,
            "missing or invalid admin token".to_string(),
        )),
    }
}

/// Returns the presented token's hash on success, so callers that also
/// need to look up or update that token's own row (like the presence
/// heartbeat) don't have to re-derive it. `minimum_role` is one of
/// `db::VALID_ROLES` -- every call site in this file passes a literal, so
/// the `expect` on an invalid one is a programming error, not something a
/// caller of this server can trigger.
async fn authorized_access_token_hash(
    headers: &HeaderMap,
    state: &AppState,
    project_id: &str,
    minimum_role: &str,
) -> Result<String, (StatusCode, String)> {
    let token = bearer_token(headers)
        .ok_or((StatusCode::UNAUTHORIZED, "missing bearer token".to_string()))?;
    let token_hash = auth::hash_token(token);

    let connection = state.db.lock().await;
    let authorized = db::authorize_access_token(&connection, &token_hash)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .ok_or((StatusCode::UNAUTHORIZED, "invalid access token".to_string()))?;

    if authorized.project_id != project_id {
        return Err((
            StatusCode::FORBIDDEN,
            "token is not authorized for this project".to_string(),
        ));
    }

    let required_rank =
        db::role_rank(minimum_role).expect("minimum_role literals in this file are always valid");
    let granted_rank = db::role_rank(&authorized.role).unwrap_or(0);
    if granted_rank < required_rank {
        return Err((
            StatusCode::FORBIDDEN,
            format!("this action requires the '{minimum_role}' role or higher"),
        ));
    }

    Ok(token_hash)
}

async fn require_project_access(
    headers: &HeaderMap,
    state: &AppState,
    project_id: &str,
    minimum_role: &str,
) -> Result<(), (StatusCode, String)> {
    authorized_access_token_hash(headers, state, project_id, minimum_role).await?;
    Ok(())
}
