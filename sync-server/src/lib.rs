pub mod auth;
pub mod db;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{env, net::SocketAddr, path::PathBuf, sync::Arc};
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct AppState {
    db: Arc<Mutex<Connection>>,
    admin_token: Arc<str>,
}

impl AppState {
    pub fn new(connection: Connection, admin_token: &str) -> Self {
        Self {
            db: Arc::new(Mutex::new(connection)),
            admin_token: Arc::from(admin_token),
        }
    }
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
        .route("/projects/{project_id}/join", post(join_project))
        .route(
            "/projects/{project_id}/events",
            post(push_events).get(pull_events),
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
}

#[derive(Serialize)]
struct CreateInvitationResponse {
    code: String,
}

async fn create_invitation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<String>,
    Json(body): Json<CreateInvitationRequest>,
) -> Result<Json<CreateInvitationResponse>, (StatusCode, String)> {
    require_admin(&headers, &state)?;

    let connection = state.db.lock().await;
    if !db::project_exists(&connection, &project_id).unwrap_or(false) {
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
        &project_id,
        &body.label,
        &timestamp,
    )
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(Json(CreateInvitationResponse { code }))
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
    require_project_access(&headers, &state, &project_id).await?;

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

    Ok(Json(PushEventsResponse { accepted_count }))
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
    require_project_access(&headers, &state, &project_id).await?;

    let connection = state.db.lock().await;
    let events = db::events_since(&connection, &project_id, query.since.as_deref(), 500)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(Json(events))
}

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

async fn require_project_access(
    headers: &HeaderMap,
    state: &AppState,
    project_id: &str,
) -> Result<(), (StatusCode, String)> {
    let token = bearer_token(headers)
        .ok_or((StatusCode::UNAUTHORIZED, "missing bearer token".to_string()))?;

    let connection = state.db.lock().await;
    let scoped_project = db::project_for_access_token(&connection, &auth::hash_token(token))
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .ok_or((StatusCode::UNAUTHORIZED, "invalid access token".to_string()))?;

    if scoped_project != project_id {
        return Err((
            StatusCode::FORBIDDEN,
            "token is not authorized for this project".to_string(),
        ));
    }

    Ok(())
}
