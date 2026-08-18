//! Integration test for the sync client (src/sync.rs) against the real
//! sync-server relay (../sync-server), not a hand-maintained mock — the
//! two crates live in the same repo specifically so this is possible
//! without the wire protocol drifting between "what the test expects" and
//! "what the real server does".

use poolaupot_lib::storage::DomainEventRecord;
use poolaupot_lib::sync;
use poolaupot_sync_server::{build_router, db, AppState};

const ADMIN_TOKEN: &str = "integration-test-admin-token";

async fn spawn_test_sync_server() -> String {
    let dir = tempfile::tempdir().expect("temp dir should be creatable");
    let db_path = dir.keep().join("sync.sqlite");
    let connection = db::open(&db_path).expect("sync database should open");
    let router = build_router(AppState::new(connection, ADMIN_TOKEN));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let addr = listener
        .local_addr()
        .expect("listener should have a local address");

    tokio::spawn(async move {
        axum::serve(listener, router)
            .await
            .expect("test sync server should run");
    });

    format!("http://{addr}")
}

async fn create_project(base_url: &str, project_id: &str) {
    let response = reqwest::Client::new()
        .post(format!("{base_url}/admin/projects"))
        .bearer_auth(ADMIN_TOKEN)
        .json(&serde_json::json!({ "id": project_id, "name": "Integration test project" }))
        .send()
        .await
        .expect("project creation request should complete");
    assert!(
        response.status().is_success(),
        "project creation should succeed"
    );
}

async fn create_invitation(base_url: &str, project_id: &str, label: &str) -> String {
    let response = reqwest::Client::new()
        .post(format!(
            "{base_url}/admin/projects/{project_id}/invitations"
        ))
        .bearer_auth(ADMIN_TOKEN)
        .json(&serde_json::json!({ "label": label }))
        .send()
        .await
        .expect("invitation request should complete");
    assert!(
        response.status().is_success(),
        "invitation creation should succeed"
    );

    let body: serde_json::Value = response
        .json()
        .await
        .expect("invitation response should be json");
    body["code"]
        .as_str()
        .expect("invitation response should include a code")
        .to_string()
}

async fn create_project_and_invite(base_url: &str, project_id: &str) -> String {
    create_project(base_url, project_id).await;
    create_invitation(base_url, project_id, "Integration test").await
}

fn sample_event(id: &str, project_id: &str) -> DomainEventRecord {
    DomainEventRecord {
        id: id.to_string(),
        event_type: "participant.registered".to_string(),
        project_id: project_id.to_string(),
        season_id: None,
        actor_id: "user_creator".to_string(),
        installation_id: "install_local".to_string(),
        occurred_at: "2026-08-16T21:30:00.000Z".to_string(),
        payload: serde_json::json!({ "displayName": "Nova" }),
        sync_state: "local".to_string(),
        created_at: "2026-08-16T21:30:00.000Z".to_string(),
    }
}

#[tokio::test]
async fn join_and_push_round_trip_against_a_real_sync_server() {
    let base_url = spawn_test_sync_server().await;
    let project_id = "project_poolaupot";
    let invite_code = create_project_and_invite(&base_url, project_id).await;

    let access_token = sync::join(&base_url, project_id, &invite_code, "Installation A")
        .await
        .expect("join should succeed with a valid invitation code");
    assert!(!access_token.is_empty());

    let events = vec![
        sample_event("event_1", project_id),
        sample_event("event_2", project_id),
    ];
    let accepted = sync::push_events(&base_url, project_id, &access_token, &events)
        .await
        .expect("push should succeed with a valid access token");
    assert_eq!(accepted, 2);

    // Re-pushing the same events is idempotent: the server already has them.
    let accepted_again = sync::push_events(&base_url, project_id, &access_token, &events)
        .await
        .expect("re-push should still succeed");
    assert_eq!(accepted_again, 0);
}

#[tokio::test]
async fn join_fails_with_an_invalid_invitation_code() {
    let base_url = spawn_test_sync_server().await;
    let project_id = "project_poolaupot";
    create_project_and_invite(&base_url, project_id).await;

    let result = sync::join(&base_url, project_id, "not-a-real-code", "Installation A").await;
    assert!(result.is_err());
}

fn local_db_path(name: &str) -> std::path::PathBuf {
    let dir = tempfile::tempdir().expect("temp dir should be creatable");
    dir.keep().join(format!("{name}.sqlite"))
}

/// End-to-end proof that push + pull actually move a participant from one
/// installation's local SQLite database to another's, through the real
/// sync-server relay — not just that the HTTP calls succeed in isolation.
#[tokio::test]
async fn a_participant_created_on_one_installation_appears_on_another_after_push_and_pull() {
    let base_url = spawn_test_sync_server().await;
    let project_id = "project_poolaupot";
    let invite_code = create_project_and_invite(&base_url, project_id).await;

    // Both installations start from the same deterministic sample seed, so
    // they agree on the project and its baseline participants before either
    // one syncs anything.
    let path_a = local_db_path("installation-a");
    let path_b = local_db_path("installation-b");
    poolaupot_lib::storage::seed_sample_project(&path_a)
        .expect("seeding installation A should pass");
    poolaupot_lib::storage::seed_sample_project(&path_b)
        .expect("seeding installation B should pass");

    let token_a = sync::join(&base_url, project_id, &invite_code, "Installation A")
        .await
        .expect("installation A should be able to join");

    // Only installation A creates this participant.
    poolaupot_lib::storage::create_manual_participant(&path_a, project_id, "Zephyr")
        .expect("creating a manual participant on installation A should pass");
    assert!(
        !poolaupot_lib::storage::list_project_participants(&path_b, project_id)
            .expect("installation B participants should list")
            .iter()
            .any(|participant| participant.display_name == "Zephyr"),
        "installation B should not have Zephyr before syncing"
    );

    // Push everything installation A hasn't synced yet (the seed events plus
    // Zephyr's registration) to the server.
    let unsynced = poolaupot_lib::storage::unsynced_domain_events(&path_a, project_id)
        .expect("reading installation A's unsynced events should pass");
    assert!(unsynced
        .iter()
        .any(|event| event.event_type == "participant.registered"));
    sync::push_events(&base_url, project_id, &token_a, &unsynced)
        .await
        .expect("pushing installation A's events should pass");

    // A second, independent installation joins with its own invitation (the
    // project already exists) and pulls the full history (no cursor yet).
    let invite_code_b = create_invitation(&base_url, project_id, "Installation B invite").await;
    let token_b = sync::join(&base_url, project_id, &invite_code_b, "Installation B")
        .await
        .expect("installation B should be able to join");

    let cursor = poolaupot_lib::storage::get_sync_cursor(&path_b, project_id)
        .expect("reading installation B's cursor should pass");
    assert_eq!(cursor, None, "installation B has never pulled before");

    let pulled = sync::pull_events(&base_url, project_id, &token_b, cursor.as_deref())
        .await
        .expect("pulling into installation B should pass");
    let summary = poolaupot_lib::storage::apply_remote_events(&path_b, project_id, &pulled)
        .expect("applying the pulled events to installation B should pass");
    assert!(
        summary.applied_count >= 1,
        "at least Zephyr's registration should have a projector"
    );

    let participants_on_b = poolaupot_lib::storage::list_project_participants(&path_b, project_id)
        .expect("installation B participants should list");
    assert!(
        participants_on_b
            .iter()
            .any(|participant| participant.display_name == "Zephyr"),
        "installation B should have Zephyr after pulling and applying"
    );

    // The cursor advanced, so pulling again with it yields nothing new.
    let new_cursor = poolaupot_lib::storage::get_sync_cursor(&path_b, project_id)
        .expect("reading installation B's cursor should pass")
        .expect("installation B should have a cursor after applying events");
    let pulled_again = sync::pull_events(&base_url, project_id, &token_b, Some(&new_cursor))
        .await
        .expect("pulling again with the advanced cursor should pass");
    assert!(pulled_again.is_empty());
}

#[tokio::test]
async fn push_fails_with_an_access_token_from_a_different_project() {
    let base_url = spawn_test_sync_server().await;
    let invite_code_a = create_project_and_invite(&base_url, "project_a").await;
    create_project_and_invite(&base_url, "project_b").await;

    let token_for_a = sync::join(&base_url, "project_a", &invite_code_a, "Installation A")
        .await
        .expect("join to project_a should succeed");

    let events = vec![sample_event("event_1", "project_b")];
    let result = sync::push_events(&base_url, "project_b", &token_for_a, &events).await;
    assert!(result.is_err());
}

/// End-to-end proof for Stage D: an organizer's installation publishes a
/// leaderboard snapshot, and anyone — not just installations that joined
/// the project — can read it back with no access token at all, at the
/// exact URL public_snapshot_view_url() constructs.
#[tokio::test]
async fn a_published_public_snapshot_is_readable_by_anyone_with_no_access_token() {
    let base_url = spawn_test_sync_server().await;
    let project_id = "project_poolaupot";
    let invite_code = create_project_and_invite(&base_url, project_id).await;
    let token = sync::join(&base_url, project_id, &invite_code, "Installation A")
        .await
        .expect("join should succeed");

    let snapshot = serde_json::json!({
        "projectName": "PoolAuPot",
        "generatedAt": "2026-08-19T09:00:00.000Z",
        "leaderboard": [
            { "displayName": "Nova", "played": 1, "wins": 1, "draws": 0, "losses": 0, "points": 3, "winRate": 1.0 }
        ]
    });

    sync::publish_public_snapshot(&base_url, project_id, &token, &snapshot)
        .await
        .expect("publishing the snapshot should succeed");

    let view_url = sync::public_snapshot_view_url(&base_url, project_id);
    assert_eq!(
        view_url,
        format!("{base_url}/public/projects/{project_id}/view")
    );

    // Read it back over plain HTTP with no Authorization header at all --
    // the point of "public".
    let read_url = format!("{base_url}/public/projects/{project_id}");
    let response = reqwest::Client::new()
        .get(&read_url)
        .send()
        .await
        .expect("public read request should complete");
    assert!(response.status().is_success());
    let body: serde_json::Value = response.json().await.expect("response should be json");
    assert_eq!(body, snapshot);

    // The static view page itself is also reachable with no token.
    let view_response = reqwest::Client::new()
        .get(&view_url)
        .send()
        .await
        .expect("view page request should complete");
    assert!(view_response.status().is_success());
}

/// End-to-end proof for presence/liveness: two installations join the same
/// project, only one sends a heartbeat, and both installations (using
/// either one's access token, since presence is authenticated but
/// project-wide) see it listed ahead of the one that never checked in.
#[tokio::test]
async fn a_heartbeat_makes_an_installation_show_up_ahead_of_one_that_never_sent_one() {
    let base_url = spawn_test_sync_server().await;
    let project_id = "project_poolaupot";
    let invite_code_a = create_project_and_invite(&base_url, project_id).await;
    let token_a = sync::join(&base_url, project_id, &invite_code_a, "Installation A")
        .await
        .expect("installation A should be able to join");

    let invite_code_b = create_invitation(&base_url, project_id, "Installation B invite").await;
    let token_b = sync::join(&base_url, project_id, &invite_code_b, "Installation B")
        .await
        .expect("installation B should be able to join");

    let before = sync::list_presence(&base_url, project_id, &token_b)
        .await
        .expect("listing presence before any heartbeat should succeed");
    assert_eq!(before.len(), 2);
    assert!(before.iter().all(|entry| entry.last_seen_at.is_none()));

    sync::send_presence_heartbeat(&base_url, project_id, &token_a)
        .await
        .expect("installation A's heartbeat should succeed");

    let after = sync::list_presence(&base_url, project_id, &token_b)
        .await
        .expect("listing presence after the heartbeat should succeed");
    assert_eq!(after.len(), 2);
    assert_eq!(after[0].label, "Installation A");
    assert!(after[0].last_seen_at.is_some());
    assert_eq!(after[1].label, "Installation B");
    assert!(after[1].last_seen_at.is_none());
}

/// End-to-end proof of genuine push-based real-time sync over a real
/// spawned server (real TCP, not the in-process tower calls sync-server's
/// own tests use): a task blocked in `wait_for_next_event_notification`
/// resolves because another installation pushed, not because of a poll.
#[tokio::test]
async fn a_remote_push_wakes_a_pending_wait_for_notification_over_a_real_server() {
    let base_url = spawn_test_sync_server().await;
    let project_id = "project_poolaupot";
    let invite_code = create_project_and_invite(&base_url, project_id).await;
    let token = sync::join(&base_url, project_id, &invite_code, "Installation A")
        .await
        .expect("join should succeed");

    let wait_base_url = base_url.clone();
    let wait_project_id = project_id.to_string();
    let wait_token = token.clone();
    let wait_task = tokio::spawn(async move {
        sync::wait_for_next_event_notification(&wait_base_url, &wait_project_id, &wait_token).await
    });

    // There is an unavoidable gap, over a real network connection, between
    // "wait task spawned" and "its SSE subscription is registered on the
    // server". Rather than bridge it with a fixed sleep, push a
    // brand-new event on every retry until the wait task reports
    // completion: each push is genuinely new (so it always triggers a
    // fresh notify), and the wait task only ever picks up the first one
    // that lands after it has subscribed, so this cannot produce a false
    // pass -- it can only take a few retries before succeeding.
    let mut attempt = 0;
    let push_loop = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            attempt += 1;
            let event = sample_event(&format!("event_{attempt}"), project_id);
            sync::push_events(&base_url, project_id, &token, &[event])
                .await
                .expect("push should succeed");
            if wait_task.is_finished() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await;
    assert!(
        push_loop.is_ok(),
        "the waiting task should have received a notification before the test timeout"
    );

    wait_task
        .await
        .expect("wait task should not panic")
        .expect("waiting for the notification should succeed");
}
