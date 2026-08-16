use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::Serialize;
use sha2::{Digest, Sha256};
use url::Url;

/// PoolAuPot never embeds a Twitch or Google client secret in the app it
/// distributes. Each organizer registers their own Twitch application and
/// Google Cloud OAuth client (entered locally via the credentials UI, see
/// src-tauri/src/secrets.rs) and this app authorizes against it using the
/// Authorization Code flow with PKCE (RFC 7636), so no client secret needs
/// to be kept confidential even though the app's source is public. The
/// redirect target is a custom URI scheme (see tauri.conf.json's
/// `plugins.deep-link` config and `poolaupot_lib::run`'s `on_open_url`
/// handler) rather than a local loopback HTTP server, which sidesteps port
/// conflicts/firewall prompts and works uniformly for anyone who installs
/// the app, per RFC 8252 ("OAuth 2.0 for Native Apps").
pub type OauthResult<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
}

/// Generates a PKCE code_verifier per RFC 7636 section 4.1 (43 bytes of
/// entropy, base64url-encoded without padding, which lands squarely in the
/// spec's 43-128 character unreserved-character range).
pub fn generate_pkce_pair() -> PkcePair {
    let verifier = random_url_safe_token();
    let challenge = pkce_challenge(&verifier);
    PkcePair {
        verifier,
        challenge,
    }
}

/// Computes the S256 PKCE code_challenge for a given verifier:
/// BASE64URL-ENCODE(SHA256(ASCII(verifier))), no padding.
fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Generates a random CSRF `state` token to accompany an authorization
/// request; the caller must verify the callback echoes the same value
/// before trusting its `code` parameter.
pub fn generate_state_token() -> String {
    random_url_safe_token()
}

fn random_url_safe_token() -> String {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizationRequest {
    pub url: String,
    pub state: String,
    pub code_verifier: String,
}

/// Builds an Authorization Code + PKCE authorization-request URL. The
/// caller is responsible for persisting `state` and `code_verifier` (in
/// memory only — they are single-use and short-lived, not long-term
/// secrets) until the deep-link callback arrives, then verifying `state`
/// matches before exchanging the returned `code` for a token.
pub fn build_authorization_request(
    authorize_endpoint: &str,
    client_id: &str,
    redirect_uri: &str,
    scopes: &[&str],
) -> OauthResult<AuthorizationRequest> {
    let pkce = generate_pkce_pair();
    let state = generate_state_token();

    let mut url = Url::parse(authorize_endpoint).map_err(|error| error.to_string())?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("response_type", "code");
        query.append_pair("client_id", client_id);
        query.append_pair("redirect_uri", redirect_uri);
        query.append_pair("scope", &scopes.join(" "));
        query.append_pair("state", &state);
        query.append_pair("code_challenge", &pkce.challenge);
        query.append_pair("code_challenge_method", "S256");
    }

    Ok(AuthorizationRequest {
        url: url.to_string(),
        state,
        code_verifier: pkce.verifier,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc7636_test_vector() {
        // From RFC 7636 Appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn generated_pkce_pair_has_a_matching_challenge() {
        let pair = generate_pkce_pair();
        assert_eq!(pkce_challenge(&pair.verifier), pair.challenge);
    }

    #[test]
    fn generated_verifier_length_is_within_rfc_bounds() {
        let pair = generate_pkce_pair();
        assert!(pair.verifier.len() >= 43);
        assert!(pair.verifier.len() <= 128);
        assert!(pair
            .verifier
            .chars()
            .all(|character| character.is_ascii_alphanumeric()
                || character == '-'
                || character == '_'));
    }

    #[test]
    fn successive_pkce_pairs_and_state_tokens_are_unique() {
        let first = generate_pkce_pair();
        let second = generate_pkce_pair();
        assert_ne!(first.verifier, second.verifier);
        assert_ne!(generate_state_token(), generate_state_token());
    }

    #[test]
    fn authorization_request_includes_pkce_and_state_params() {
        let request = build_authorization_request(
            "https://id.twitch.tv/oauth2/authorize",
            "abc123",
            "poolaupot://oauth/twitch/callback",
            &["chat:read"],
        )
        .expect("authorization request should build");

        assert!(request
            .url
            .starts_with("https://id.twitch.tv/oauth2/authorize?"));
        assert!(request.url.contains("response_type=code"));
        assert!(request.url.contains("client_id=abc123"));
        assert!(request.url.contains("code_challenge_method=S256"));
        assert!(request.url.contains(&format!("state={}", request.state)));
        assert_eq!(pkce_challenge(&request.code_verifier).len(), 43);
    }

    #[test]
    fn authorization_request_rejects_an_invalid_endpoint() {
        let result =
            build_authorization_request("not a url", "abc123", "poolaupot://callback", &[]);
        assert!(result.is_err());
    }
}
