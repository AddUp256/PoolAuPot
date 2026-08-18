use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use poolaupot_sync_server::{build_router, db, AppState};
use serde_json::{json, Value};
use std::time::Duration;
use tokio_stream::StreamExt as _;
use tower::ServiceExt;

const ADMIN_TOKEN: &str = "test-admin-token";

fn test_app() -> axum::Router {
    let dir = tempfile::tempdir().expect("temp dir should be creatable");
    let db_path = dir.keep().join("sync.sqlite");
    let connection = db::open(&db_path).expect("test database should open");
    build_router(AppState::new(connection, ADMIN_TOKEN))
}

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }

    let request = if let Some(payload) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(payload.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("request should complete");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body should read")
        .to_bytes();

    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes)))
    };

    (status, value)
}

async fn create_project(app: &axum::Router, id: &str) {
    let (status, _) = send(
        app,
        "POST",
        "/admin/projects",
        Some(ADMIN_TOKEN),
        Some(json!({ "id": id, "name": "Test project" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

async fn invite_and_join(app: &axum::Router, project_id: &str) -> String {
    let (status, body) = send(
        app,
        "POST",
        &format!("/admin/projects/{project_id}/invitations"),
        Some(ADMIN_TOKEN),
        Some(json!({ "label": "Co-organizer" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let code = body["code"].as_str().unwrap().to_string();

    let (status, body) = send(
        app,
        "POST",
        &format!("/projects/{project_id}/join"),
        None,
        Some(json!({ "inviteCode": code, "label": "Installation A" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    body["accessToken"].as_str().unwrap().to_string()
}

/// Mints an invitation with an explicit role via the admin endpoint and
/// redeems it, returning the resulting access token.
async fn invite_and_join_with_role(
    app: &axum::Router,
    project_id: &str,
    label: &str,
    role: &str,
) -> String {
    let (status, body) = send(
        app,
        "POST",
        &format!("/admin/projects/{project_id}/invitations"),
        Some(ADMIN_TOKEN),
        Some(json!({ "label": label, "role": role })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let code = body["code"].as_str().unwrap().to_string();

    let (status, body) = send(
        app,
        "POST",
        &format!("/projects/{project_id}/join"),
        None,
        Some(json!({ "inviteCode": code, "label": label })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    body["accessToken"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn health_check_reports_ok() {
    let app = test_app();
    let (status, body) = send(&app, "GET", "/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn project_creation_requires_the_admin_token() {
    let app = test_app();

    let (status, _) = send(
        &app,
        "POST",
        "/admin/projects",
        None,
        Some(json!({ "id": "p1", "name": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(
        &app,
        "POST",
        "/admin/projects",
        Some("wrong-token"),
        Some(json!({ "id": "p1", "name": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn duplicate_project_id_is_rejected() {
    let app = test_app();
    create_project(&app, "p1").await;

    let (status, _) = send(
        &app,
        "POST",
        "/admin/projects",
        Some(ADMIN_TOKEN),
        Some(json!({ "id": "p1", "name": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn invitation_codes_are_single_use_and_project_scoped() {
    let app = test_app();
    create_project(&app, "p1").await;
    create_project(&app, "p2").await;

    let (status, body) = send(
        &app,
        "POST",
        "/admin/projects/p1/invitations",
        Some(ADMIN_TOKEN),
        Some(json!({ "label": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let code = body["code"].as_str().unwrap().to_string();

    // Wrong project in the URL for a code minted for p1.
    let (status, _) = send(
        &app,
        "POST",
        "/projects/p2/join",
        None,
        Some(json!({ "inviteCode": code, "label": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Correct project succeeds once...
    let (status, _) = send(
        &app,
        "POST",
        "/projects/p1/join",
        None,
        Some(json!({ "inviteCode": code, "label": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // ...and is rejected on reuse.
    let (status, _) = send(
        &app,
        "POST",
        "/projects/p1/join",
        None,
        Some(json!({ "inviteCode": code, "label": "y" })),
    )
    .await;
    assert_eq!(status, StatusCode::GONE);
}

#[tokio::test]
async fn access_tokens_are_scoped_to_a_single_project() {
    let app = test_app();
    create_project(&app, "p1").await;
    create_project(&app, "p2").await;
    let token_for_p1 = invite_and_join(&app, "p1").await;

    let (status, _) = send(
        &app,
        "GET",
        "/projects/p2/events",
        Some(&token_for_p1),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &app,
        "GET",
        "/projects/p1/events",
        Some(&token_for_p1),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn event_push_and_pull_round_trip_and_are_idempotent() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token = invite_and_join(&app, "p1").await;

    let event = json!({
        "id": "event_1",
        "projectId": "p1",
        "eventType": "participant.registered",
        "seasonId": null,
        "actorId": "user_creator",
        "installationId": "install_a",
        "occurredAt": "2026-08-16T21:10:00.000Z",
        "payloadJson": { "displayName": "Nova" }
    });

    let (status, body) = send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&token),
        Some(json!({ "events": [event.clone()] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["acceptedCount"], 1);

    // Pushing the exact same event again should be a no-op, not a duplicate.
    let (status, body) = send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&token),
        Some(json!({ "events": [event] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["acceptedCount"], 0);

    let (status, body) = send(&app, "GET", "/projects/p1/events", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["id"], "event_1");
}

#[tokio::test]
async fn pushing_an_event_for_another_project_is_rejected() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token = invite_and_join(&app, "p1").await;

    let (status, _) = send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&token),
        Some(json!({
            "events": [{
                "id": "event_1",
                "projectId": "different-project",
                "eventType": "x",
                "seasonId": null,
                "actorId": "a",
                "installationId": "i",
                "occurredAt": "now",
                "payloadJson": {}
            }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Regression test: events pushed in the same batch share one `received_at`
/// timestamp (current_timestamp is called once per request), so pagination
/// must use the monotonic `seq` cursor, not `received_at`, or same-batch
/// events after the cursor are silently skipped.
#[tokio::test]
async fn cursor_pagination_returns_events_from_the_same_batch_after_the_cursor() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token = invite_and_join(&app, "p1").await;

    let make_event = |id: &str| {
        json!({
            "id": id,
            "projectId": "p1",
            "eventType": "x",
            "seasonId": null,
            "actorId": "a",
            "installationId": "i",
            "occurredAt": "2026-08-16T21:10:00.000Z",
            "payloadJson": {}
        })
    };

    let (status, body) = send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&token),
        Some(json!({ "events": [make_event("event_1"), make_event("event_2")] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["acceptedCount"], 2);

    let (status, body) = send(
        &app,
        "GET",
        "/projects/p1/events?since=event_1",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let events = body.as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["id"], "event_2");
}

#[tokio::test]
async fn publish_public_snapshot_requires_a_valid_project_access_token() {
    let app = test_app();
    create_project(&app, "p1").await;
    create_project(&app, "p2").await;
    let token_for_p1 = invite_and_join(&app, "p1").await;

    let snapshot = json!({ "projectName": "Test", "generatedAt": "now", "leaderboard": [] });

    let (status, _) = send(
        &app,
        "PUT",
        "/projects/p1/public-snapshot",
        None,
        Some(snapshot.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(
        &app,
        "PUT",
        "/projects/p2/public-snapshot",
        Some(&token_for_p1),
        Some(snapshot),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn public_snapshot_returns_404_before_anything_is_published() {
    let app = test_app();
    create_project(&app, "p1").await;

    let (status, _) = send(&app, "GET", "/public/projects/p1", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn publish_and_fetch_public_snapshot_round_trip_with_no_auth_on_the_read_side() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token = invite_and_join(&app, "p1").await;

    let snapshot = json!({
        "projectName": "PoolAuPot",
        "generatedAt": "2026-08-19T09:00:00.000Z",
        "leaderboard": [
            { "displayName": "Nova", "played": 3, "wins": 2, "draws": 0, "losses": 1, "points": 6, "winRate": 0.6666666666666666 }
        ]
    });

    let (status, _) = send(
        &app,
        "PUT",
        "/projects/p1/public-snapshot",
        Some(&token),
        Some(snapshot.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // No bearer token at all -- this is the public, unauthenticated read.
    let (status, body) = send(&app, "GET", "/public/projects/p1", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, snapshot);

    // Publishing again overwrites rather than appending.
    let updated = json!({ "projectName": "PoolAuPot", "generatedAt": "later", "leaderboard": [] });
    let (status, _) = send(
        &app,
        "PUT",
        "/projects/p1/public-snapshot",
        Some(&token),
        Some(updated.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, body) = send(&app, "GET", "/public/projects/p1", None, None).await;
    assert_eq!(body, updated);
}

#[tokio::test]
async fn public_snapshot_view_serves_a_static_html_page() {
    let app = test_app();

    let request = Request::builder()
        .method("GET")
        .uri("/public/projects/p1/view")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.expect("request should complete");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(content_type.starts_with("text/html"));

    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body should read")
        .to_bytes();
    let html = String::from_utf8_lossy(&bytes);
    // The page is static and project-agnostic -- it fetches
    // /public/projects/<id> client-side rather than being templated
    // server-side, so it doesn't need a real project to serve correctly.
    assert!(html.contains("leaderboard-table"));
    assert!(html.contains("/public/projects/"));
}

#[tokio::test]
async fn presence_requires_a_valid_project_access_token_for_both_read_and_write() {
    let app = test_app();
    create_project(&app, "p1").await;
    create_project(&app, "p2").await;
    let token_for_p1 = invite_and_join(&app, "p1").await;

    let (status, _) = send(&app, "POST", "/projects/p1/presence", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(&app, "GET", "/projects/p1/presence", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // A token valid for a different project is rejected, not just a
    // missing one.
    let (status, _) = send(
        &app,
        "POST",
        "/projects/p2/presence",
        Some(&token_for_p1),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_heartbeat_makes_an_installation_show_up_in_presence_ahead_of_one_that_never_sent_one() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token_a = invite_and_join(&app, "p1").await;

    // A second installation joins but never sends a heartbeat.
    let code_b = {
        let (status, body) = send(
            &app,
            "POST",
            "/admin/projects/p1/invitations",
            Some(ADMIN_TOKEN),
            Some(json!({ "label": "Installation B" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        body["code"].as_str().unwrap().to_string()
    };
    let (status, body) = send(
        &app,
        "POST",
        "/projects/p1/join",
        None,
        Some(json!({ "inviteCode": code_b, "label": "Installation B" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token_b = body["accessToken"].as_str().unwrap().to_string();

    // Before any heartbeat, both installations are listed with no
    // lastSeenAt rather than being absent.
    let (status, body) = send(&app, "GET", "/projects/p1/presence", Some(&token_b), None).await;
    assert_eq!(status, StatusCode::OK);
    let entries = body.as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|entry| entry["lastSeenAt"].is_null()));

    let (status, _) = send(&app, "POST", "/projects/p1/presence", Some(&token_a), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, body) = send(&app, "GET", "/projects/p1/presence", Some(&token_b), None).await;
    let entries = body.as_array().unwrap();
    assert_eq!(entries.len(), 2);
    // The one that just sent a heartbeat sorts first.
    assert_eq!(entries[0]["label"], "Installation A");
    assert!(entries[0]["lastSeenAt"].is_string());
    assert_eq!(entries[1]["label"], "Installation B");
    assert!(entries[1]["lastSeenAt"].is_null());
}

#[tokio::test]
async fn access_token_management_requires_the_admin_token() {
    let app = test_app();
    create_project(&app, "p1").await;

    let (status, _) = send(&app, "GET", "/admin/projects/p1/access-tokens", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(
        &app,
        "POST",
        "/admin/projects/p1/access-tokens/some-id/revoke",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn revoking_an_unknown_access_token_id_is_reported_as_not_found() {
    let app = test_app();
    create_project(&app, "p1").await;

    let (status, _) = send(
        &app,
        "POST",
        "/admin/projects/p1/access-tokens/not-a-real-id/revoke",
        Some(ADMIN_TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// End-to-end proof of the actual point of per-token revocation: an admin
/// can cut off one compromised or departed organizer's access without
/// rotating the other organizer's token, and the revoked token stops
/// authenticating on every route that checks it -- not just the one this
/// test happens to call.
#[tokio::test]
async fn revoking_one_organizers_token_does_not_require_rotating_another_organizers() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token_a = invite_and_join(&app, "p1").await;

    // A second installation with its own invitation and its own token.
    let (status, body) = send(
        &app,
        "POST",
        "/admin/projects/p1/invitations",
        Some(ADMIN_TOKEN),
        Some(json!({ "label": "Installation B" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let code_b = body["code"].as_str().unwrap().to_string();
    let (status, body) = send(
        &app,
        "POST",
        "/projects/p1/join",
        None,
        Some(json!({ "inviteCode": code_b, "label": "Installation B" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token_b = body["accessToken"].as_str().unwrap().to_string();

    let (status, body) = send(
        &app,
        "GET",
        "/admin/projects/p1/access-tokens",
        Some(ADMIN_TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tokens = body.as_array().unwrap();
    assert_eq!(tokens.len(), 2);
    assert!(tokens.iter().all(|token| token["revokedAt"].is_null()));
    let id_a = tokens
        .iter()
        .find(|token| token["label"] == "Installation A")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, _) = send(
        &app,
        "POST",
        &format!("/admin/projects/p1/access-tokens/{id_a}/revoke"),
        Some(ADMIN_TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Installation A can no longer push...
    let (status, _) = send(&app, "GET", "/projects/p1/events", Some(&token_a), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // ...but Installation B's own token was never touched.
    let (status, _) = send(&app, "GET", "/projects/p1/events", Some(&token_b), None).await;
    assert_eq!(status, StatusCode::OK);

    // The listing reflects the revocation, without the row disappearing.
    let (status, body) = send(
        &app,
        "GET",
        "/admin/projects/p1/access-tokens",
        Some(ADMIN_TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tokens = body.as_array().unwrap();
    let revoked = tokens
        .iter()
        .find(|token| token["label"] == "Installation A")
        .unwrap();
    assert!(revoked["revokedAt"].is_string());
    let still_active = tokens
        .iter()
        .find(|token| token["label"] == "Installation B")
        .unwrap();
    assert!(still_active["revokedAt"].is_null());
}

#[tokio::test]
async fn event_stream_requires_a_valid_project_access_token() {
    let app = test_app();
    create_project(&app, "p1").await;
    create_project(&app, "p2").await;
    let token_for_p1 = invite_and_join(&app, "p1").await;

    let unauthenticated = Request::builder()
        .method("GET")
        .uri("/projects/p1/events/stream")
        .body(Body::empty())
        .unwrap();
    let response = app
        .clone()
        .oneshot(unauthenticated)
        .await
        .expect("request should complete");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // A token valid for a different project is rejected, not just a
    // missing one.
    let wrong_project = Request::builder()
        .method("GET")
        .uri("/projects/p2/events/stream")
        .header("authorization", format!("Bearer {token_for_p1}"))
        .body(Body::empty())
        .unwrap();
    let response = app
        .clone()
        .oneshot(wrong_project)
        .await
        .expect("request should complete");
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

/// End-to-end proof of genuine push-based real-time sync: a client
/// connected to the SSE stream receives an `events` notification the
/// moment another request pushes a new event for that project -- not on
/// some polling delay.
///
/// This is deterministic, not sleep-based: `oneshot()` only resolves once
/// the handler function has returned its `Sse` response, and
/// `stream_events` subscribes to the project's broadcast channel
/// synchronously before building that response. So by the time this test
/// has the response in hand, the subscription is already registered, and
/// it is safe to push immediately afterward.
#[tokio::test]
async fn a_push_notifies_a_connected_stream_subscriber() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token = invite_and_join(&app, "p1").await;

    let stream_request = Request::builder()
        .method("GET")
        .uri("/projects/p1/events/stream")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let stream_response = app
        .clone()
        .oneshot(stream_request)
        .await
        .expect("stream request should complete");
    assert_eq!(stream_response.status(), StatusCode::OK);

    let mut data_stream = stream_response.into_body().into_data_stream();

    send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&token),
        Some(json!({
            "events": [{
                "id": "event_1",
                "projectId": "p1",
                "eventType": "participant.registered",
                "seasonId": null,
                "actorId": "user_creator",
                "installationId": "install_a",
                "occurredAt": "2026-08-19T10:00:00.000Z",
                "payloadJson": { "displayName": "Nova" }
            }]
        })),
    )
    .await;

    let mut received = String::new();
    loop {
        let chunk = tokio::time::timeout(Duration::from_secs(5), data_stream.next())
            .await
            .expect("an SSE chunk should arrive before the test timeout")
            .expect("the stream should not end")
            .expect("the chunk should read");
        received.push_str(&String::from_utf8_lossy(&chunk));
        if received.contains("event: events") {
            break;
        }
    }
}

#[tokio::test]
async fn minting_an_invitation_with_an_unknown_role_is_rejected() {
    let app = test_app();
    create_project(&app, "p1").await;

    let (status, _) = send(
        &app,
        "POST",
        "/admin/projects/p1/invitations",
        Some(ADMIN_TOKEN),
        Some(json!({ "label": "x", "role": "superadmin" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Regression proof that adding roles didn't change default behavior:
/// an invitation minted the old way (no `role` field at all) still grants
/// a token that can push, exactly like every invitation before roles
/// existed.
#[tokio::test]
async fn an_invitation_with_no_role_field_defaults_to_organizer() {
    let app = test_app();
    create_project(&app, "p1").await;
    let token = invite_and_join(&app, "p1").await;

    let (status, _) = send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&token),
        Some(json!({ "events": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_viewer_can_pull_and_read_presence_but_cannot_push_or_publish() {
    let app = test_app();
    create_project(&app, "p1").await;
    let viewer_token = invite_and_join_with_role(&app, "p1", "Read-only caster", "viewer").await;

    let (status, _) = send(
        &app,
        "GET",
        "/projects/p1/events",
        Some(&viewer_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send(
        &app,
        "GET",
        "/projects/p1/presence",
        Some(&viewer_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&viewer_token),
        Some(json!({ "events": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &app,
        "PUT",
        "/projects/p1/public-snapshot",
        Some(&viewer_token),
        Some(json!({ "projectName": "x", "generatedAt": "now", "leaderboard": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

/// End-to-end proof of project-owner delegation: an `owner`-role token
/// can mint invitations and manage access tokens for its own project
/// without ever presenting the server's admin token, and a plain
/// `organizer`-role token cannot.
#[tokio::test]
async fn an_owner_token_can_manage_its_own_projects_invitations_and_access_tokens_without_the_admin_token(
) {
    let app = test_app();
    create_project(&app, "p1").await;
    let owner_token = invite_and_join_with_role(&app, "p1", "Lead organizer", "owner").await;
    let organizer_token = invite_and_join_with_role(&app, "p1", "Co-organizer", "organizer").await;

    // A plain organizer cannot mint invitations or manage tokens.
    let (status, _) = send(
        &app,
        "POST",
        "/projects/p1/invitations",
        Some(&organizer_token),
        Some(json!({ "label": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send(
        &app,
        "GET",
        "/projects/p1/access-tokens",
        Some(&organizer_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The owner can mint a new invitation for their own project, no
    // admin token involved.
    let (status, body) = send(
        &app,
        "POST",
        "/projects/p1/invitations",
        Some(&owner_token),
        Some(json!({ "label": "Delegated viewer", "role": "viewer" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let code = body["code"].as_str().unwrap().to_string();
    let (status, body) = send(
        &app,
        "POST",
        "/projects/p1/join",
        None,
        Some(json!({ "inviteCode": code, "label": "Delegated viewer" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let delegated_token = body["accessToken"].as_str().unwrap().to_string();
    let (status, _) = send(
        &app,
        "POST",
        "/projects/p1/events",
        Some(&delegated_token),
        Some(json!({ "events": [] })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "the delegated invitation should have actually granted the viewer role, not organizer"
    );

    // The owner can also list and revoke access tokens for their own
    // project without the admin token.
    let (status, body) = send(
        &app,
        "GET",
        "/projects/p1/access-tokens",
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let organizer_id = body
        .as_array()
        .unwrap()
        .iter()
        .find(|token| token["label"] == "Co-organizer")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, _) = send(
        &app,
        "POST",
        &format!("/projects/p1/access-tokens/{organizer_id}/revoke"),
        Some(&owner_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = send(
        &app,
        "GET",
        "/projects/p1/events",
        Some(&organizer_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// A project-scoped owner cannot reach into another project -- the same
/// project-scoping every other access-token check in this file already
/// enforces, now also verified for the new owner-gated routes.
#[tokio::test]
async fn an_owner_token_cannot_manage_a_different_projects_invitations_or_tokens() {
    let app = test_app();
    create_project(&app, "p1").await;
    create_project(&app, "p2").await;
    let owner_token_for_p1 = invite_and_join_with_role(&app, "p1", "Owner", "owner").await;

    let (status, _) = send(
        &app,
        "POST",
        "/projects/p2/invitations",
        Some(&owner_token_for_p1),
        Some(json!({ "label": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &app,
        "GET",
        "/projects/p2/access-tokens",
        Some(&owner_token_for_p1),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
