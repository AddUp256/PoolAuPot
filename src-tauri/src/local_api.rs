//! UX-R11: a minimal local HTTP API so external automation tools
//! (Streamer.bot, Mix It Up, a curl script) can read project state and
//! trigger a handful of operational actions without going through the
//! Tauri IPC bridge, which only the desktop window itself can reach.
//!
//! Deliberately minimal on this first pass (see
//! docs/ux-corrective-roadmap.md UX-R11): bound to 127.0.0.1 only, never
//! exposed to the network, no authentication (loopback-only is the
//! trust boundary -- documented in docs/security.md). `/api/draw`
//! honestly returns 501: the draw engine is TypeScript-only
//! (src/domain/drawEngine.ts) with no Rust equivalent, so this endpoint
//! doesn't pretend to run a draw it can't actually compute.
//!
//! Every mutating endpoint calls an injected `on_command` callback so
//! the desktop window (if open) can show the operator that an external
//! tool just did something -- the closest honest approximation of
//! "conflict detected and proposed to the user" (mission §43) without
//! building a full distributed conflict-resolution protocol for a
//! first pass. This module deliberately has no `tauri` dependency at
//! all (unlike storage.rs, which needs `AppHandle` for path resolution)
//! so it -- and `tests/local_api_integration.rs` -- can be exercised as
//! a plain HTTP service; wiring the callback to a real Tauri event
//! emitter happens in lib.rs's `run()`, not here.

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::storage::{self, StorageError};

pub const LOCAL_API_PORT: u16 = 4243;

pub type CommandCallback = Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;

/// `on_command` is `None` in integration tests, which build a real
/// `Router` (via `build_router`) against a real temp SQLite database but
/// have no Tauri event emitter to notify -- see
/// tests/local_api_integration.rs. The HTTP behavior itself is
/// unaffected either way.
#[derive(Clone)]
pub struct LocalApiState {
    pub database_path: PathBuf,
    pub on_command: Option<CommandCallback>,
    /// UX-R13 PANIC control: when true, every mutating endpoint refuses the
    /// request with 503 instead of touching the database. Read endpoints
    /// (status/leaderboard/current-match) keep working while paused, since
    /// PANIC's purpose is "stop external tools from changing anything",
    /// not "go dark". Shared (not cloned-and-forgotten) with lib.rs's
    /// `activate_panic_mode`/`deactivate_panic_mode` Tauri commands via the
    /// same `Arc<AtomicBool>`, so toggling it from the desktop UI takes
    /// effect on the already-running server immediately.
    pub paused: Arc<AtomicBool>,
}

struct ApiError(StatusCode, String);

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        let status = match &error {
            StorageError::NotFound(_) => StatusCode::NOT_FOUND,
            StorageError::InvalidInput(_) => StatusCode::BAD_REQUEST,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError(status, error.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

/// Binds and serves the router on the given listener. Callers (lib.rs
/// for the real app, tests/local_api_integration.rs for tests) own the
/// async runtime and the listener setup -- this function just runs the
/// server to completion (which in practice means "until the process
/// exits", since nothing calls shutdown).
pub async fn serve(listener: tokio::net::TcpListener, state: LocalApiState) -> std::io::Result<()> {
    axum::serve(listener, build_router(state)).await
}

pub fn build_router(state: LocalApiState) -> Router {
    Router::new()
        .route("/api/status", get(get_status))
        .route("/api/leaderboard", get(get_leaderboard))
        .route("/api/current-match", get(get_current_match))
        .route("/api/queue/open", post(post_queue_open))
        .route("/api/queue/close", post(post_queue_close))
        .route("/api/result", post(post_result))
        .route("/api/draw", post(post_draw))
        .with_state(state)
}

fn resolve_project_id(
    database_path: &std::path::Path,
    requested: Option<&str>,
) -> Result<String, ApiError> {
    if let Some(project_id) = requested {
        return Ok(project_id.to_string());
    }

    let projects = storage::list_projects(database_path)?;
    projects
        .into_iter()
        .max_by(|a, b| a.updated_at.cmp(&b.updated_at))
        .map(|project| project.id)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "no local project found".to_string()))
}

fn emit_command_event(state: &LocalApiState, endpoint: &str, payload: serde_json::Value) {
    if let Some(callback) = &state.on_command {
        callback(endpoint, payload);
    }
}

/// UX-R13 PANIC gate for mutating endpoints. Checked first (before any
/// database access) so a paused server never partially applies a write.
fn ensure_not_paused(state: &LocalApiState) -> Result<(), ApiError> {
    if state.paused.load(Ordering::SeqCst) {
        return Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "external automations are paused (PANIC mode) -- resume from the desktop app's Control Room".to_string(),
        ));
    }

    Ok(())
}

#[derive(Deserialize)]
struct ProjectQuery {
    #[serde(rename = "projectId")]
    project_id: Option<String>,
}

async fn get_status(
    State(state): State<LocalApiState>,
    Query(query): Query<ProjectQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let project_id = resolve_project_id(&state.database_path, query.project_id.as_deref())?;
    let projects = storage::list_projects(&state.database_path)?;
    let project = projects
        .into_iter()
        .find(|project| project.id == project_id)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("project {project_id}")))?;

    Ok(Json(json!({
        "projectId": project.id,
        "projectName": project.name,
        "participantCount": project.participant_count,
        "eventCount": project.event_count,
        "syncMode": project.sync_mode
    })))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeaderboardRow {
    participant_id: String,
    display_name: String,
    played: i64,
    wins: i64,
    draws: i64,
    losses: i64,
    points: i64,
}

/// Deliberately simplified: fixed scoring (win=3, draw=1, loss=0,
/// matching the frontend's own defaultLeaderboardRules in
/// src/domain/leaderboard.ts), no configurable tie-breakers. A richer
/// computation would duplicate business logic that today lives only in
/// TypeScript -- porting it exactly is future work, not this first pass.
async fn get_leaderboard(
    State(state): State<LocalApiState>,
    Query(query): Query<ProjectQuery>,
) -> Result<Json<Vec<LeaderboardRow>>, ApiError> {
    let project_id = resolve_project_id(&state.database_path, query.project_id.as_deref())?;
    let participants = storage::list_project_participants(&state.database_path, &project_id)?;
    let matches = storage::list_project_matches(&state.database_path, &project_id)?;

    let mut rows: HashMap<String, LeaderboardRow> = participants
        .into_iter()
        .map(|participant| {
            (
                participant.id.clone(),
                LeaderboardRow {
                    participant_id: participant.id,
                    display_name: participant.display_name,
                    played: 0,
                    wins: 0,
                    draws: 0,
                    losses: 0,
                    points: 0,
                },
            )
        })
        .collect();

    for game_match in matches.into_iter().filter(|m| m.status == "completed") {
        let is_draw = game_match.result_type == "draw";
        for (participant_id, is_winner) in [
            (
                game_match.participant_a_id.clone(),
                game_match.winner_id.as_deref() == Some(game_match.participant_a_id.as_str()),
            ),
            (
                game_match.participant_b_id.clone(),
                game_match.winner_id.as_deref() == Some(game_match.participant_b_id.as_str()),
            ),
        ] {
            if let Some(row) = rows.get_mut(&participant_id) {
                row.played += 1;
                if is_draw {
                    row.draws += 1;
                    row.points += 1;
                } else if is_winner {
                    row.wins += 1;
                    row.points += 3;
                } else {
                    row.losses += 1;
                }
            }
        }
    }

    let mut sorted: Vec<LeaderboardRow> = rows.into_values().collect();
    sorted.sort_by(|a, b| b.points.cmp(&a.points).then(b.wins.cmp(&a.wins)));

    Ok(Json(sorted))
}

async fn get_current_match(
    State(state): State<LocalApiState>,
    Query(query): Query<ProjectQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let project_id = resolve_project_id(&state.database_path, query.project_id.as_deref())?;
    let matches = storage::list_project_matches(&state.database_path, &project_id)?;
    let current = matches.into_iter().find(|m| m.status == "pending");

    match current {
        Some(game_match) => Ok(Json(json!({
            "matchId": game_match.id,
            "participantADisplayName": game_match.participant_a_display_name,
            "participantBDisplayName": game_match.participant_b_display_name,
            "status": game_match.status
        }))),
        None => Ok(Json(json!(null))),
    }
}

#[derive(Deserialize)]
struct QueueActionBody {
    #[serde(rename = "projectId")]
    project_id: Option<String>,
}

async fn post_queue_open(
    State(state): State<LocalApiState>,
    body: Option<Json<QueueActionBody>>,
) -> Result<Json<storage::QueueStateSummary>, ApiError> {
    ensure_not_paused(&state)?;
    let requested = body.as_ref().and_then(|b| b.project_id.as_deref());
    let project_id = resolve_project_id(&state.database_path, requested)?;
    let result = storage::open_participation_queue(&state.database_path, &project_id)?;
    emit_command_event(&state, "queue/open", json!({ "projectId": project_id }));
    Ok(Json(result))
}

async fn post_queue_close(
    State(state): State<LocalApiState>,
    body: Option<Json<QueueActionBody>>,
) -> Result<Json<storage::QueueStateSummary>, ApiError> {
    ensure_not_paused(&state)?;
    let requested = body.as_ref().and_then(|b| b.project_id.as_deref());
    let project_id = resolve_project_id(&state.database_path, requested)?;
    let result = storage::close_participation_queue(&state.database_path, &project_id)?;
    emit_command_event(&state, "queue/close", json!({ "projectId": project_id }));
    Ok(Json(result))
}

#[derive(Deserialize)]
struct ResultBody {
    #[serde(rename = "projectId")]
    project_id: Option<String>,
    #[serde(rename = "matchId")]
    match_id: String,
    #[serde(rename = "resultType")]
    result_type: Option<String>,
    #[serde(rename = "winnerId")]
    winner_id: Option<String>,
    #[serde(rename = "forfeitParticipantId")]
    forfeit_participant_id: Option<String>,
}

async fn post_result(
    State(state): State<LocalApiState>,
    Json(body): Json<ResultBody>,
) -> Result<Json<storage::RecordMatchResultSummary>, ApiError> {
    ensure_not_paused(&state)?;
    let project_id = resolve_project_id(&state.database_path, body.project_id.as_deref())?;
    let result = storage::record_match_result(
        &state.database_path,
        &project_id,
        &body.match_id,
        body.result_type,
        body.winner_id,
        body.forfeit_participant_id,
    )?;
    emit_command_event(
        &state,
        "result",
        json!({ "projectId": project_id, "matchId": body.match_id }),
    );
    Ok(Json(result))
}

/// Honestly unimplemented: the weighted-draw engine
/// (src/domain/drawEngine.ts) exists only in TypeScript. Faking a
/// server-side draw here would mean either duplicating that logic in
/// Rust (real risk of the two drifting apart) or silently no-op'ing,
/// neither of which this phase signs up for. Returns 501 with a message
/// explaining why, rather than a fabricated success.
async fn post_draw() -> impl IntoResponse {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({
            "error": "server-side draw execution is not implemented -- the draw engine only exists in the desktop app's TypeScript frontend today. Run the draw from the Control Room instead."
        })),
    )
}
