//! Integration tests for the local HTTP API (UX-R11) against the real
//! axum router and a real (temp-file) SQLite database -- same
//! philosophy as tests/sync_integration.rs: exercise the actual wire
//! behavior with real HTTP requests rather than calling storage
//! functions directly and hoping the routing/serialization layer
//! matches.

use poolaupot_lib::local_api::LocalApiState;
use poolaupot_lib::storage;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

async fn spawn_test_api() -> (String, std::path::PathBuf, Arc<AtomicBool>) {
    let dir = tempfile::tempdir().expect("temp dir should be creatable");
    let db_path = dir.keep().join("local_api_test.sqlite3");
    storage::seed_sample_project(&db_path).expect("sample project should seed");

    let paused = Arc::new(AtomicBool::new(false));
    let state = LocalApiState {
        database_path: db_path.clone(),
        on_command: None,
        paused: paused.clone(),
    };

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let addr = listener
        .local_addr()
        .expect("listener should have a local address");

    tokio::spawn(async move {
        poolaupot_lib::local_api::serve(listener, state)
            .await
            .expect("test local API server should run");
    });

    (format!("http://{addr}"), db_path, paused)
}

#[tokio::test]
async fn status_reports_the_seeded_project() {
    let (base_url, _db_path, _paused) = spawn_test_api().await;

    let response = reqwest::get(format!("{base_url}/api/status"))
        .await
        .expect("status request should complete");
    assert!(response.status().is_success());

    let body: serde_json::Value = response.json().await.expect("response should be json");
    assert_eq!(body["projectId"], "project_poolaupot");
    assert!(body["participantCount"].as_i64().unwrap() > 0);
}

#[tokio::test]
async fn leaderboard_reflects_a_completed_match_result() {
    let (base_url, db_path, _paused) = spawn_test_api().await;

    // match_002 (Mistral vs. Iris) is the seeded project's one pending
    // match -- record a real result for it through the same storage
    // function the Tauri command uses, then confirm the local API's
    // leaderboard reflects it.
    storage::record_match_result(
        &db_path,
        "project_poolaupot",
        "match_002",
        Some("win".to_string()),
        Some("participant_mistral".to_string()),
        None,
    )
    .expect("recording a result should pass");

    let response = reqwest::get(format!("{base_url}/api/leaderboard"))
        .await
        .expect("leaderboard request should complete");
    assert!(response.status().is_success());

    let body: Vec<serde_json::Value> = response.json().await.expect("response should be json");
    let mistral = body
        .iter()
        .find(|row| row["participantId"] == "participant_mistral")
        .expect("Mistral should be in the leaderboard");
    assert_eq!(mistral["wins"], 1);
    assert_eq!(mistral["points"], 3);
}

#[tokio::test]
async fn current_match_returns_the_first_pending_match() {
    let (base_url, _db_path, _paused) = spawn_test_api().await;

    let response = reqwest::get(format!("{base_url}/api/current-match"))
        .await
        .expect("current-match request should complete");
    assert!(response.status().is_success());

    let body: serde_json::Value = response.json().await.expect("response should be json");
    assert_eq!(body["status"], "pending");
}

#[tokio::test]
async fn opening_and_closing_the_queue_persists_real_state() {
    let (base_url, _db_path, _paused) = spawn_test_api().await;
    let client = reqwest::Client::new();

    let opened = client
        .post(format!("{base_url}/api/queue/open"))
        .json(&serde_json::json!({}))
        .send()
        .await
        .expect("open request should complete");
    assert!(opened.status().is_success());
    let opened_body: serde_json::Value = opened.json().await.expect("response should be json");
    assert_eq!(opened_body["state"], "open");

    let closed = client
        .post(format!("{base_url}/api/queue/close"))
        .json(&serde_json::json!({}))
        .send()
        .await
        .expect("close request should complete");
    assert!(closed.status().is_success());
    let closed_body: serde_json::Value = closed.json().await.expect("response should be json");
    assert_eq!(closed_body["state"], "closed");
    assert_eq!(closed_body["queueId"], opened_body["queueId"]);
}

#[tokio::test]
async fn result_endpoint_rejects_an_unknown_match_id() {
    let (base_url, _db_path, _paused) = spawn_test_api().await;

    let response = reqwest::Client::new()
        .post(format!("{base_url}/api/result"))
        .json(&serde_json::json!({ "matchId": "match_does_not_exist", "resultType": "win" }))
        .send()
        .await
        .expect("result request should complete");

    assert_eq!(response.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn draw_endpoint_honestly_reports_it_is_not_implemented_server_side() {
    let (base_url, _db_path, _paused) = spawn_test_api().await;

    let response = reqwest::Client::new()
        .post(format!("{base_url}/api/draw"))
        .send()
        .await
        .expect("draw request should complete");

    assert_eq!(response.status(), reqwest::StatusCode::NOT_IMPLEMENTED);
}

#[tokio::test]
async fn panic_mode_rejects_mutating_requests_but_keeps_reads_working() {
    let (base_url, _db_path, paused) = spawn_test_api().await;
    let client = reqwest::Client::new();

    paused.store(true, std::sync::atomic::Ordering::SeqCst);

    let open_attempt = client
        .post(format!("{base_url}/api/queue/open"))
        .json(&serde_json::json!({}))
        .send()
        .await
        .expect("open request should complete");
    assert_eq!(
        open_attempt.status(),
        reqwest::StatusCode::SERVICE_UNAVAILABLE
    );

    // Reads still work while paused -- PANIC stops external tools from
    // changing anything, it doesn't take the whole API down.
    let status = reqwest::get(format!("{base_url}/api/status"))
        .await
        .expect("status request should complete");
    assert!(status.status().is_success());

    paused.store(false, std::sync::atomic::Ordering::SeqCst);

    let open_after_resume = client
        .post(format!("{base_url}/api/queue/open"))
        .json(&serde_json::json!({}))
        .send()
        .await
        .expect("open request should complete");
    assert!(open_after_resume.status().is_success());
}
