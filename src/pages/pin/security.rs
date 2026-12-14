//! PIN policy and secure lifecycle state.
//!
//! Key derivation is isolated in [`kdf`]. This module deliberately owns only
//! the keychain records, retry lockout, background-lock policy, and migration
//! between stored PIN formats.

use crate::app::data::credentials as secure;
use crate::ios::nslog;
use std::sync::atomic::{AtomicU64, Ordering};

mod kdf;
use kdf::{hash_pin, legacy_hash_pin, random_salt};

const PIN_HASH_KEY: &str = "auth.pin_hash";
const PIN_SALT_KEY: &str = "auth.pin_salt";
const PIN_ENABLED_KEY: &str = "auth.pin_enabled";
const PIN_VERSION_KEY: &str = "auth.pin_version";
const PIN_ATTEMPTS_KEY: &str = "auth.pin_failed_attempts";
const PIN_LOCKOUT_KEY: &str = "auth.pin_lockout_until";
const LAST_BG_KEY: &str = "app.last_background";
const LOCK_TIMEOUT_SECS: u64 = 300; // 5 minutes

/// PBKDF2-HMAC-SHA256 iteration count. The keypad itself is never the only
/// bound: the verifier lives in the platform keystore, and unlocking runs this
/// stretch exactly once. 10k iterations (the original format) made an
/// extracted hash brute-force ~10^4 PINs in under a second.
const PIN_ITERATIONS: u32 = 250_000;
/// Iterations used by builds that stored no version marker.
const LEGACY_PIN_ITERATIONS: u32 = 10_000;
/// Version of the previous, non-standard SHA-256 stretching format.
const SHA_STRETCH_PIN_VERSION: &str = "2";
/// Current hash format. Bumping it keeps existing PINs verifiable.
const PIN_VERSION: &str = "3";

// A transient keychain write failure must not turn the retry limit into an
// unlimited in-memory guessing window. The durable deadline remains the
// authority across launches; this guard closes the current process until the
// keychain is usable again.
static TRANSIENT_LOCKOUT_UNTIL: AtomicU64 = AtomicU64::new(0);

pub fn is_enabled() -> bool {
    secure::load(PIN_ENABLED_KEY)
        .map(|v| v == "true")
        .unwrap_or(false)
}

/// Failed attempts and the lockout deadline live in the keystore next to the
/// hash. They used to sit in `day::prefs`, which is a plain preferences file:
/// editing it reset the attempt limit while the hash stayed protected.
fn attempts() -> u32 {
    secure::load(PIN_ATTEMPTS_KEY)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
}

fn set_attempts(value: u32) -> Result<(), String> {
    secure::save_verified(PIN_ATTEMPTS_KEY, &value.to_string())
}

fn lockout_until() -> u64 {
    secure::load(PIN_LOCKOUT_KEY)
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}

fn set_lockout_until(value: u64) -> Result<(), String> {
    secure::save_verified(PIN_LOCKOUT_KEY, &value.to_string())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn remaining_lockout_secs() -> Option<u64> {
    let now = now_secs();
    let until = lockout_until().max(TRANSIENT_LOCKOUT_UNTIL.load(Ordering::Acquire));
    if until > now { Some(until - now) } else { None }
}

fn arm_transient_lockout() {
    let deadline = now_secs().saturating_add(300);
    TRANSIENT_LOCKOUT_UNTIL.fetch_max(deadline, Ordering::AcqRel);
    nslog::nslog("[PIN] Retry state could not be saved; temporarily locking PIN");
}

pub fn save_pin(pin: &str) -> Result<(), String> {
    let salt = random_salt();
    let hash = hash_pin(pin, &salt, PIN_ITERATIONS);
    let result = secure::save_many_verified(&[
        (PIN_HASH_KEY, &hash),
        (PIN_SALT_KEY, &salt),
        (PIN_VERSION_KEY, PIN_VERSION),
        (PIN_ENABLED_KEY, "true"),
    ]);
    if let Err(error) = result {
        secure::delete(PIN_HASH_KEY);
        secure::delete(PIN_SALT_KEY);
        secure::delete(PIN_VERSION_KEY);
        secure::delete(PIN_ENABLED_KEY);
        return Err(error);
    }
    let _ = set_attempts(0);
    let _ = set_lockout_until(0);
    TRANSIENT_LOCKOUT_UNTIL.store(0, Ordering::Release);
    // Remove counters written by older builds to the plain preferences file.
    // The authoritative values above remain exclusively in the keychain.
    day::prefs::set(PIN_ATTEMPTS_KEY, "");
    day::prefs::set(PIN_LOCKOUT_KEY, "");
    nslog::nslog("[PIN] Saved");
    Ok(())
}

/// Disables PIN only after the disabled marker has been durably verified.
/// Returns `false` when the keychain cannot confirm that transition.
pub fn delete_pin() -> bool {
    // Disable the feature before deleting its verifier. Otherwise a failed
    // write could leave `pin_enabled=true` with no hash to verify, trapping
    // the user on the lock screen. Keeping an old hash while the verified
    // marker is false is safe: the application will no longer offer PIN.
    if let Err(error) = secure::save_verified(PIN_ENABLED_KEY, "false") {
        nslog::nslog(&format!("[PIN] Could not disable PIN: {error}"));
        return false;
    }
    secure::delete(PIN_HASH_KEY);
    secure::delete(PIN_SALT_KEY);
    secure::delete(PIN_VERSION_KEY);
    secure::delete(LAST_BG_KEY);
    let _ = set_attempts(0);
    let _ = set_lockout_until(0);
    TRANSIENT_LOCKOUT_UNTIL.store(0, Ordering::Release);
    day::prefs::set(PIN_ATTEMPTS_KEY, "");
    day::prefs::set(PIN_LOCKOUT_KEY, "");
    day::prefs::set(LAST_BG_KEY, "");
    nslog::nslog("[PIN] Deleted");
    true
}

pub fn verify(pin: &str) -> bool {
    if remaining_lockout_secs().is_some() {
        return false;
    }

    let stored_hash = match secure::load(PIN_HASH_KEY) {
        Some(h) => h,
        None => return false,
    };
    let salt = match secure::load(PIN_SALT_KEY) {
        Some(s) => s,
        None => return false,
    };
    // Older builds used fewer iterations and wrote no version marker; keep
    // verifying those and upgrade the stored hash on the next successful unlock
    // instead of locking the user out.
    let version = secure::load(PIN_VERSION_KEY);
    let computed = match version.as_deref() {
        Some(PIN_VERSION) => hash_pin(pin, &salt, PIN_ITERATIONS),
        Some(SHA_STRETCH_PIN_VERSION) => legacy_hash_pin(pin, &salt, PIN_ITERATIONS),
        _ => legacy_hash_pin(pin, &salt, LEGACY_PIN_ITERATIONS),
    };
    let ok = constant_time_eq(computed.as_bytes(), stored_hash.as_bytes());

    if ok {
        if version.as_deref() != Some(PIN_VERSION) {
            let salt = random_salt();
            let hash = hash_pin(pin, &salt, PIN_ITERATIONS);
            if let Err(error) = secure::save_many_verified(&[
                (PIN_HASH_KEY, &hash),
                (PIN_SALT_KEY, &salt),
                (PIN_VERSION_KEY, PIN_VERSION),
            ]) {
                // Keep the verified legacy credentials untouched on a failed
                // migration; a partial upgrade must never lock the user out.
                nslog::nslog(&format!("[PIN] Hash upgrade failed: {error}"));
            } else {
                nslog::nslog("[PIN] Hash upgraded to the current format");
            }
        }
        let _ = set_attempts(0);
        let _ = set_lockout_until(0);
        TRANSIENT_LOCKOUT_UNTIL.store(0, Ordering::Release);
    } else {
        let attempts = attempts() + 1;
        if let Err(error) = set_attempts(attempts) {
            nslog::nslog(&format!("[PIN] Could not persist failed attempt: {error}"));
            arm_transient_lockout();
            return false;
        }

        if attempts >= 5 {
            let lockout = if attempts >= 10 { 300 } else { 60 };
            if let Err(error) = set_lockout_until(now_secs() + lockout) {
                nslog::nslog(&format!("[PIN] Could not persist retry lockout: {error}"));
                arm_transient_lockout();
            }
        }
    }

    ok
}

/// Compares two byte strings without early exit, so timing does not reveal how
/// many leading bytes of the stored hash were guessed correctly.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

pub fn save_last_background() {
    let now = now_secs();
    if secure::save_verified(LAST_BG_KEY, &now.to_string()).is_ok() {
        // Remove the writable value left by older builds.
        day::prefs::set(LAST_BG_KEY, "");
        nslog::nslog(&format!("[PIN] Background saved: {now}"));
    } else {
        nslog::nslog("[PIN] Could not securely save background timestamp");
    }
}

pub fn should_auto_lock() -> bool {
    let now = now_secs();
    let last = secure::load(LAST_BG_KEY).and_then(|v| v.parse::<u64>().ok());
    let should_lock = lock_from_timestamp(last, now);
    if should_lock {
        match last {
            Some(last) => nslog::nslog(&format!(
                "[PIN] Auto-lock: elapsed {}s > {LOCK_TIMEOUT_SECS}s",
                now.saturating_sub(last)
            )),
            None => nslog::nslog("[PIN] Auto-lock: secure background timestamp unavailable"),
        }
    }
    should_lock
}

fn lock_due(last: u64, now: u64) -> bool {
    last != 0 && (now < last || now - last >= LOCK_TIMEOUT_SECS)
}

fn lock_from_timestamp(last: Option<u64>, now: u64) -> bool {
    // A missing or malformed timestamp is not evidence that the app remained
    // in the foreground. Fail closed rather than allowing prefs tampering or a
    // keychain failure to bypass the background lock.
    last.filter(|timestamp| *timestamp > 0)
        .map(|timestamp| lock_due(timestamp, now))
        .unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::kdf::{hash_pin, legacy_hash_pin};
    use super::{
        LEGACY_PIN_ITERATIONS, PIN_ITERATIONS, constant_time_eq, lock_due, lock_from_timestamp,
    };

    #[test]
    fn relocks_after_five_minutes_in_background() {
        assert!(!lock_due(1_000, 1_299));
        assert!(lock_due(1_000, 1_300));
        assert!(lock_due(1_000, 5_000));
        assert!(!lock_due(0, 5_000));
        assert!(lock_due(1_000, 900)); // Clock rollback must not bypass the lock.
    }

    #[test]
    fn missing_background_timestamp_fails_closed() {
        assert!(lock_from_timestamp(None, 1_000));
        assert!(lock_from_timestamp(Some(0), 1_000));
        assert!(!lock_from_timestamp(Some(1_000), 1_299));
        assert!(lock_from_timestamp(Some(1_000), 1_300));
    }

    #[test]
    fn hashes_are_salted_and_deterministic() {
        let first = hash_pin("1234", "aa", 2);
        assert_eq!(first, hash_pin("1234", "aa", 2));
        assert_ne!(first, hash_pin("1234", "bb", 2));
        assert_ne!(first, hash_pin("4321", "aa", 2));
    }

    #[test]
    fn version_bump_changes_generated_hash() {
        let legacy = legacy_hash_pin("1234", "salt", LEGACY_PIN_ITERATIONS);
        let current = hash_pin("1234", "salt", PIN_ITERATIONS);
        assert_ne!(legacy, current, "iteration upgrade must produce a new hash");
        assert_eq!(current.len(), 64);
    }

    #[test]
    fn pbkdf2_matches_a_known_hmac_sha256_vector() {
        // Published PBKDF2-HMAC-SHA256 vector: password="password", salt="salt", c=1.
        assert_eq!(
            hash_pin("password", "salt", 1),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
    }

    #[test]
    fn constant_time_compare_matches_equality() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(constant_time_eq(b"", b""));
    }
}
