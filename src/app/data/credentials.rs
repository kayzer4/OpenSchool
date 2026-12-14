use day_part_keychain::{KeychainError, Protection, Secret};
use std::sync::atomic::{AtomicBool, Ordering};

/// A locked or unavailable platform keystore can be queried many times while
/// the app is mounting. Keep the first diagnostic, then avoid flooding logs
/// with the same recoverable condition; callers still receive `None` and must
/// never fall back to plaintext storage.
static LOAD_FAILURE_REPORTED: AtomicBool = AtomicBool::new(false);

pub fn save(key: &str, value: &str) {
    let secret = Secret::from(value);
    if let Err(error) = day_part_keychain::set(key, &secret, Protection::WhenUnlocked) {
        log::error!("[SecureStore] Could not save credential: {error:?}");
    }
}

pub fn save_verified(key: &str, value: &str) -> Result<(), String> {
    let secret = Secret::from(value);
    day_part_keychain::set(key, &secret, Protection::WhenUnlocked)
        .map_err(|error| format!("keychain write failed: {error:?}"))?;
    match day_part_keychain::get(key) {
        Ok(stored) if stored.as_str() == Some(value) => Ok(()),
        Ok(_) => Err("keychain verification mismatch".into()),
        Err(error) => Err(format!("keychain verification failed: {error:?}")),
    }
}

/// Writes related values as one logical unit. If any write fails, values that
/// were already changed are restored to their previous state on a best-effort
/// basis, avoiding half-updated sessions and profile identities.
pub fn save_many_verified(entries: &[(&str, &str)]) -> Result<(), String> {
    let previous: Vec<Option<String>> = entries.iter().map(|(key, _)| load(key)).collect();
    for (index, (key, value)) in entries.iter().enumerate() {
        if let Err(error) = save_verified(key, value) {
            for ((rollback_key, _), old) in entries[..=index].iter().zip(&previous[..=index]) {
                if let Some(old) = old {
                    let _ = save_verified(rollback_key, old);
                } else {
                    delete(rollback_key);
                }
            }
            return Err(error);
        }
    }
    Ok(())
}

pub fn load(key: &str) -> Option<String> {
    match day_part_keychain::get(key) {
        Ok(secret) => secret.as_str().map(str::to_owned),
        Err(KeychainError::NotFound) => None,
        Err(error) => {
            if !LOAD_FAILURE_REPORTED.swap(true, Ordering::AcqRel) {
                log::error!("[SecureStore] Could not load credential: {error:?}");
            }
            None
        }
    }
}

pub fn delete(key: &str) {
    match day_part_keychain::remove(key) {
        Ok(()) | Err(KeychainError::NotFound) => {}
        Err(error) => log::error!("[SecureStore] Could not delete credential: {error:?}"),
    }
}
