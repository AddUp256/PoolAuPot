use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub type ObsResult<T> = Result<T, String>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsConnectionSummary {
    pub connected: bool,
    pub obs_studio_version: Option<String>,
    pub obs_web_socket_version: Option<String>,
    pub negotiated_rpc_version: Option<i64>,
    pub authenticated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsSceneCatalogEntry {
    pub name: String,
    pub sources: Vec<String>,
}

/// Computes the obs-websocket v5 authentication string per the protocol spec:
/// base64(sha256(base64(sha256(password + salt)) + challenge)).
fn compute_auth_string(password: &str, salt: &str, challenge: &str) -> String {
    let mut first_pass = Sha256::new();
    first_pass.update(password.as_bytes());
    first_pass.update(salt.as_bytes());
    let secret = BASE64.encode(first_pass.finalize());

    let mut second_pass = Sha256::new();
    second_pass.update(secret.as_bytes());
    second_pass.update(challenge.as_bytes());
    BASE64.encode(second_pass.finalize())
}

type ObsSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct ObsHandshake {
    socket: ObsSocket,
    hello_data: serde_json::Value,
    authenticated: bool,
    negotiated_rpc_version: Option<i64>,
}

/// Connects to a local obs-websocket v5 server and completes the Hello/
/// Identify/Identified handshake, authenticating if the server requires it.
/// Leaves the socket open so the caller can either close it immediately
/// (a connectivity check) or issue further requests over it (a catalog
/// fetch).
async fn connect_and_identify(
    host: &str,
    port: u16,
    password: Option<&str>,
) -> ObsResult<ObsHandshake> {
    let url = format!("ws://{host}:{port}");
    let (mut socket, _) = timeout(CONNECT_TIMEOUT, tokio_tungstenite::connect_async(&url))
        .await
        .map_err(|_| "timed out connecting to OBS WebSocket".to_string())?
        .map_err(|error| error.to_string())?;

    let hello = read_json_message(&mut socket).await?;
    let hello_data = hello
        .get("d")
        .cloned()
        .ok_or("OBS Hello message is missing its payload")?;
    let rpc_version = hello_data
        .get("rpcVersion")
        .and_then(|value| value.as_i64())
        .unwrap_or(1);

    let authentication = match hello_data.get("authentication") {
        Some(auth) => {
            let salt = auth
                .get("salt")
                .and_then(|value| value.as_str())
                .ok_or("OBS authentication challenge is missing a salt")?;
            let challenge = auth
                .get("challenge")
                .and_then(|value| value.as_str())
                .ok_or("OBS authentication challenge is missing a challenge")?;
            let password =
                password.ok_or("OBS WebSocket requires a password but none is configured")?;
            Some(compute_auth_string(password, salt, challenge))
        }
        None => None,
    };
    let authenticated = authentication.is_some();

    let mut identify = serde_json::json!({
        "op": 1,
        "d": {
            "rpcVersion": rpc_version,
            "eventSubscriptions": 0
        }
    });
    if let Some(auth) = authentication {
        identify["d"]["authentication"] = serde_json::Value::String(auth);
    }
    send_json_message(&mut socket, &identify).await?;

    let identified = read_json_message(&mut socket).await?;
    let negotiated_rpc_version = identified
        .get("d")
        .and_then(|data| data.get("negotiatedRpcVersion"))
        .and_then(|value| value.as_i64());

    Ok(ObsHandshake {
        socket,
        hello_data,
        authenticated,
        negotiated_rpc_version,
    })
}

/// Connects to a local obs-websocket v5 server, completes the Hello/Identify/
/// Identified handshake (authenticating if the server requires it), and
/// disconnects. Used as a connectivity/credentials health check — it does
/// not keep a persistent connection or subscribe to events.
pub async fn check_connection(
    host: &str,
    port: u16,
    password: Option<&str>,
) -> ObsResult<ObsConnectionSummary> {
    let handshake = connect_and_identify(host, port, password).await?;
    let obs_studio_version = handshake
        .hello_data
        .get("obsStudioVersion")
        .and_then(|value| value.as_str())
        .map(str::to_string);
    let obs_web_socket_version = handshake
        .hello_data
        .get("obsWebSocketVersion")
        .and_then(|value| value.as_str())
        .map(str::to_string);

    let mut socket = handshake.socket;
    let _ = socket.close(None).await;

    Ok(ObsConnectionSummary {
        connected: true,
        obs_studio_version,
        obs_web_socket_version,
        negotiated_rpc_version: handshake.negotiated_rpc_version,
        authenticated: handshake.authenticated,
    })
}

/// Connects to a local obs-websocket v5 server and lists every scene and, for
/// each scene, every source it contains (via `GetSceneList` then
/// `GetSceneItemList` per scene), then disconnects. This is what lets the
/// automation panel's scene/source selectors reflect the operator's actual
/// OBS layout instead of a hand-typed name that may not exist.
pub async fn fetch_scene_catalog(
    host: &str,
    port: u16,
    password: Option<&str>,
) -> ObsResult<Vec<ObsSceneCatalogEntry>> {
    let handshake = connect_and_identify(host, port, password).await?;
    let mut socket = handshake.socket;

    let scene_list = send_request(&mut socket, "GetSceneList", serde_json::json!({})).await?;
    let scene_values = scene_list
        .get("scenes")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();

    let mut entries = Vec::with_capacity(scene_values.len());
    for scene in scene_values {
        let name = match scene.get("sceneName").and_then(|value| value.as_str()) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => continue,
        };

        let items = send_request(
            &mut socket,
            "GetSceneItemList",
            serde_json::json!({ "sceneName": name }),
        )
        .await?;
        let sources = items
            .get("sceneItems")
            .and_then(|value| value.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        item.get("sourceName")
                            .and_then(|value| value.as_str())
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();

        entries.push(ObsSceneCatalogEntry { name, sources });
    }

    let _ = socket.close(None).await;

    Ok(entries)
}

/// Sends an obs-websocket v5 `Request` (op 6) and waits for the matching
/// `RequestResponse` (op 7), returning its `responseData` on success. Other
/// message types (broadcast events, unrelated responses) are skipped rather
/// than treated as errors, since the handshake disables event subscriptions
/// but a stray message type should not abort a real request/response cycle.
async fn send_request(
    socket: &mut ObsSocket,
    request_type: &str,
    request_data: serde_json::Value,
) -> ObsResult<serde_json::Value> {
    let request_id = uuid::Uuid::new_v4().to_string();
    let request = serde_json::json!({
        "op": 6,
        "d": {
            "requestType": request_type,
            "requestId": request_id,
            "requestData": request_data
        }
    });
    send_json_message(socket, &request).await?;

    loop {
        let message = read_json_message(socket).await?;

        if message.get("op").and_then(|value| value.as_i64()) != Some(7) {
            continue;
        }

        let data = message
            .get("d")
            .ok_or("OBS RequestResponse message is missing its payload")?;

        if data.get("requestId").and_then(|value| value.as_str()) != Some(request_id.as_str()) {
            continue;
        }

        let succeeded = data
            .get("requestStatus")
            .and_then(|status| status.get("result"))
            .and_then(|value| value.as_bool())
            .unwrap_or(false);

        if !succeeded {
            let comment = data
                .get("requestStatus")
                .and_then(|status| status.get("comment"))
                .and_then(|value| value.as_str())
                .unwrap_or("OBS rejected the request");
            return Err(format!("OBS request '{request_type}' failed: {comment}"));
        }

        return Ok(data
            .get("responseData")
            .cloned()
            .unwrap_or(serde_json::Value::Null));
    }
}

async fn send_json_message(socket: &mut ObsSocket, value: &serde_json::Value) -> ObsResult<()> {
    socket
        .send(Message::text(value.to_string()))
        .await
        .map_err(|error| error.to_string())
}

async fn read_json_message(socket: &mut ObsSocket) -> ObsResult<serde_json::Value> {
    loop {
        let next = timeout(CONNECT_TIMEOUT, socket.next())
            .await
            .map_err(|_| "timed out waiting for an OBS WebSocket message".to_string())?
            .ok_or("OBS WebSocket closed the connection")?
            .map_err(|error| error.to_string())?;

        match next {
            Message::Text(text) => {
                return serde_json::from_str(&text).map_err(|error| error.to_string());
            }
            Message::Close(_) => return Err("OBS WebSocket closed the connection".to_string()),
            _ => continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_string_matches_known_test_vector() {
        // Computed independently in Python against the documented obs-websocket
        // v5 algorithm: base64(sha256(base64(sha256(password + salt)) + challenge)).
        let auth = compute_auth_string("testpass", "saltvalue123", "challengevalue456");
        assert_eq!(auth, "zjyQP4pK1cGPyA9WtQKrMtw+Bcsoe+itT9O0TL6bXmg=");
    }

    #[test]
    fn auth_string_changes_with_any_input() {
        let base = compute_auth_string("testpass", "saltvalue123", "challengevalue456");
        assert_ne!(
            base,
            compute_auth_string("otherpass", "saltvalue123", "challengevalue456")
        );
        assert_ne!(
            base,
            compute_auth_string("testpass", "othersalt", "challengevalue456")
        );
        assert_ne!(
            base,
            compute_auth_string("testpass", "saltvalue123", "otherchallenge")
        );
    }

    #[tokio::test]
    async fn check_connection_fails_fast_when_nothing_is_listening() {
        // No OBS instance is expected to be running in CI or this dev sandbox.
        // This proves the client fails cleanly (connection refused) instead of
        // hanging past the timeout, without requiring a live OBS server.
        let result = check_connection("127.0.0.1", 4455, None).await;
        assert!(result.is_err());
    }

    async fn read_test_message(
        socket: &mut tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    ) -> serde_json::Value {
        loop {
            match socket.next().await.unwrap().unwrap() {
                Message::Text(text) => return serde_json::from_str(&text).unwrap(),
                Message::Close(_) => panic!("client closed before sending the expected message"),
                _ => continue,
            }
        }
    }

    // These two tests stand in a real obs-websocket v5 server (real TCP
    // listener, real WebSocket upgrade, real JSON wire messages) since no
    // actual OBS Studio instance is available in CI -- the same "real
    // server, real protocol" philosophy as sync_integration.rs and
    // local_api_integration.rs, just with this module playing the server
    // role instead of the client role.
    #[tokio::test]
    async fn fetch_scene_catalog_lists_real_scenes_and_sources() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();

            let hello = serde_json::json!({
                "op": 0,
                "d": { "obsWebSocketVersion": "5.0.1", "rpcVersion": 1 }
            });
            socket.send(Message::text(hello.to_string())).await.unwrap();

            let identify = read_test_message(&mut socket).await;
            assert_eq!(identify["op"], 1);
            let identified = serde_json::json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } });
            socket
                .send(Message::text(identified.to_string()))
                .await
                .unwrap();

            let get_scene_list = read_test_message(&mut socket).await;
            assert_eq!(get_scene_list["d"]["requestType"], "GetSceneList");
            let response = serde_json::json!({
                "op": 7,
                "d": {
                    "requestType": "GetSceneList",
                    "requestId": get_scene_list["d"]["requestId"],
                    "requestStatus": { "result": true, "code": 100 },
                    "responseData": {
                        "scenes": [
                            { "sceneName": "Stream principal" },
                            { "sceneName": "Intermission" }
                        ]
                    }
                }
            });
            socket
                .send(Message::text(response.to_string()))
                .await
                .unwrap();

            for _ in 0..2 {
                let get_items = read_test_message(&mut socket).await;
                assert_eq!(get_items["d"]["requestType"], "GetSceneItemList");
                let scene_name = get_items["d"]["requestData"]["sceneName"]
                    .as_str()
                    .unwrap()
                    .to_string();
                let sources = if scene_name == "Stream principal" {
                    serde_json::json!([{ "sourceName": "Camera" }, { "sourceName": "Chat" }])
                } else {
                    serde_json::json!([{ "sourceName": "Planning" }])
                };
                let response = serde_json::json!({
                    "op": 7,
                    "d": {
                        "requestType": "GetSceneItemList",
                        "requestId": get_items["d"]["requestId"],
                        "requestStatus": { "result": true, "code": 100 },
                        "responseData": { "sceneItems": sources }
                    }
                });
                socket
                    .send(Message::text(response.to_string()))
                    .await
                    .unwrap();
            }

            let _ = socket.close(None).await;
        });

        let entries = fetch_scene_catalog("127.0.0.1", port, None).await.unwrap();
        server.await.unwrap();

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Stream principal");
        assert_eq!(entries[0].sources, vec!["Camera", "Chat"]);
        assert_eq!(entries[1].name, "Intermission");
        assert_eq!(entries[1].sources, vec!["Planning"]);
    }

    #[tokio::test]
    async fn fetch_scene_catalog_surfaces_an_obs_error_response() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();

            let hello = serde_json::json!({ "op": 0, "d": { "rpcVersion": 1 } });
            socket.send(Message::text(hello.to_string())).await.unwrap();

            let identify = read_test_message(&mut socket).await;
            assert_eq!(identify["op"], 1);
            let identified = serde_json::json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } });
            socket
                .send(Message::text(identified.to_string()))
                .await
                .unwrap();

            let get_scene_list = read_test_message(&mut socket).await;
            let response = serde_json::json!({
                "op": 7,
                "d": {
                    "requestType": "GetSceneList",
                    "requestId": get_scene_list["d"]["requestId"],
                    "requestStatus": {
                        "result": false,
                        "code": 500,
                        "comment": "no active scene collection"
                    },
                    "responseData": serde_json::Value::Null
                }
            });
            socket
                .send(Message::text(response.to_string()))
                .await
                .unwrap();
        });

        let result = fetch_scene_catalog("127.0.0.1", port, None).await;
        server.await.unwrap();

        let error = result.unwrap_err();
        assert!(error.contains("no active scene collection"));
    }
}
