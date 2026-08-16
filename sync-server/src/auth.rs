use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use sha2::{Digest, Sha256};

/// Generates a random, URL-safe bearer token (32 bytes of entropy). The
/// plaintext is returned to the caller exactly once (invitation redemption,
/// token creation) — only its hash is ever stored.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Hashes a bearer token/invitation code for storage and comparison. Plain
/// SHA-256 (not a slow password hash) is appropriate here: these are
/// high-entropy generated tokens, not user-chosen passwords, so there is no
/// low-entropy guessing risk a slow hash would need to defend against.
pub fn hash_token(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_tokens_are_unique_and_reasonably_long() {
        let a = generate_token();
        let b = generate_token();
        assert_ne!(a, b);
        assert!(a.len() >= 32);
    }

    #[test]
    fn hash_is_deterministic_and_distinct_per_input() {
        let token = "example-token";
        assert_eq!(hash_token(token), hash_token(token));
        assert_ne!(hash_token(token), hash_token("different-token"));
    }
}
