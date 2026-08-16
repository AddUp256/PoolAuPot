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

/// Connects to a local obs-websocket v5 server, completes the Hello/Identify/
/// Identified handshake (authenticating if the server requires it), and
/// disconnects. Used as a connectivity/credentials health check — it does
/// not keep a persistent connection or subscribe to events.
pub async fn check_connection(
    host: &str,
    port: u16,
    password: Option<&str>,
) -> ObsResult<ObsConnectionSummary> {
    let url = format!("ws://{host}:{port}");
    let (mut socket, _) = timeout(CONNECT_TIMEOUT, tokio_tungstenite::connect_async(&url))
        .await
        .map_err(|_| "timed out connecting to OBS WebSocket".to_string())?
        .map_err(|error| error.to_string())?;

    let hello = read_json_message(&mut socket).await?;
    let hello_data = hello
        .get("d")
        .ok_or("OBS Hello message is missing its payload")?;
    let obs_studio_version = hello_data
        .get("obsStudioVersion")
        .and_then(|value| value.as_str())
        .map(str::to_string);
    let obs_web_socket_version = hello_data
        .get("obsWebSocketVersion")
        .and_then(|value| value.as_str())
        .map(str::to_string);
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

    let _ = socket.close(None).await;

    Ok(ObsConnectionSummary {
        connected: true,
        obs_studio_version,
        obs_web_socket_version,
        negotiated_rpc_version,
        authenticated,
    })
}

type ObsSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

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
}
