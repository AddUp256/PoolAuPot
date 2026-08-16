use keyring::{Entry, Error as KeyringError};

const SERVICE_PREFIX: &str = "com.poolaupot.app";

const ALLOWED_NAMESPACES: &[&str] = &["twitch", "youtube", "obs", "streamerbot", "mixitup", "sync"];

pub type SecretResult<T> = Result<T, String>;

fn validate_namespace(namespace: &str) -> SecretResult<()> {
    if ALLOWED_NAMESPACES.contains(&namespace) {
        Ok(())
    } else {
        Err(format!(
            "unknown secret namespace '{namespace}', expected one of {ALLOWED_NAMESPACES:?}"
        ))
    }
}

fn validate_key(key: &str) -> SecretResult<()> {
    if key.trim().is_empty() {
        Err("secret key cannot be empty".to_string())
    } else {
        Ok(())
    }
}

fn entry(namespace: &str, key: &str) -> SecretResult<Entry> {
    validate_namespace(namespace)?;
    validate_key(key)?;
    let service = format!("{SERVICE_PREFIX}.{namespace}");
    Entry::new(&service, key).map_err(|error| error.to_string())
}

/// Stores a secret in the OS-native credential store (Windows Credential
/// Manager, macOS Keychain, or the Linux Secret Service). The secret value
/// itself never touches SQLite, project exports, or logs.
pub fn store_secret(namespace: &str, key: &str, value: &str) -> SecretResult<()> {
    entry(namespace, key)?
        .set_password(value)
        .map_err(|error| error.to_string())
}

/// Reads a secret back from the OS-native credential store. Returns `Ok(None)`
/// when no secret has been stored for this namespace/key rather than erroring,
/// so callers can distinguish "not configured yet" from a real failure.
pub fn read_secret(namespace: &str, key: &str) -> SecretResult<Option<String>> {
    match entry(namespace, key)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(KeyringError::NoEntry) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Deletes a secret from the OS-native credential store. Deleting an entry
/// that was never set (or already deleted) is treated as a no-op success.
pub fn delete_secret(namespace: &str, key: &str) -> SecretResult<()> {
    match entry(namespace, key)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(KeyringError::NoEntry) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_namespace_is_rejected() {
        let result = store_secret("unknown-integration", "access_token", "value");
        assert!(result.is_err());
    }

    #[test]
    fn empty_key_is_rejected() {
        let result = store_secret("twitch", "  ", "value");
        assert!(result.is_err());
    }

    /// Exercises the real OS credential store end to end. Skips (does not
    /// fail) when no store is reachable, which is expected on a headless
    /// Linux CI runner without a Secret Service session.
    #[test]
    fn secret_round_trips_through_os_credential_store_when_available() {
        let namespace = "twitch";
        let key = "poolaupot-secrets-test-probe";

        let write_result = store_secret(namespace, key, "probe-secret");
        if write_result.is_err() {
            eprintln!("skipping: no OS credential store reachable in this environment");
            return;
        }

        let read_back = read_secret(namespace, key)
            .expect("read should pass")
            .expect("secret should be present after writing it");
        assert_eq!(read_back, "probe-secret");

        delete_secret(namespace, key).expect("delete should pass");
        assert_eq!(read_secret(namespace, key).expect("read should pass"), None);
    }
}
