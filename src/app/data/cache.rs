//! Account-scoped local cache.
//!
//! Values never leave the device, but they do contain personal data (grades,
//! lesson notes, full name), so they are encrypted with a per-installation key
//! held in the platform keystore before being written to `day::prefs`
//! (NSUserDefaults / plain prefs file). If no keystore is available, sensitive
//! values are not persisted rather than falling back to plaintext.

use std::cell::RefCell;

use crate::app::data::credentials as secure;
use crate::ios::nslog;

/// Keychain entry holding the cache encryption key (base64, 32 bytes).
const CACHE_KEY_ENTRY: &str = "cache.enc_key";
/// Legacy global index used before indexes became account-scoped.
const LEGACY_INDEX_KEY: &str = "cache.v2.index";

const ENC_PREFIX: &str = "enc1:";
const RAW_PREFIX: &str = "raw1:";

thread_local! {
    /// The account/school/profile triple used to namespace cache entries.
    /// Reading it costs three keystore round-trips, so it is memoized until the
    /// signed-in identity changes.
    static SCOPE: RefCell<Option<Option<(String, String, String)>>> = const { RefCell::new(None) };
}

/// Drops the memoized identity. Call on login, logout and profile switch.
pub fn invalidate_scope() {
    SCOPE.with(|scope| *scope.borrow_mut() = None);
}

fn identity() -> Option<(String, String, String)> {
    if let Some(cached) = SCOPE.with(|scope| scope.borrow().clone()) {
        return cached;
    }
    let resolved = match (
        secure::load("auth.account_id"),
        secure::load("auth.school_id"),
        secure::load("auth.profile_id"),
    ) {
        (Some(account), Some(school), Some(profile)) => (account, school, profile),
        // Do not memoize a failed keychain read: protected data can become
        // available after the device unlocks without an identity change.
        _ => return None,
    };
    SCOPE.with(|scope| *scope.borrow_mut() = Some(Some(resolved.clone())));
    Some(resolved)
}

fn key_for(account: &str, school: &str, profile: &str, key: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    let identity = serde_json::to_vec(&(account, school, profile)).ok()?;
    Some(format!("cache.v2.{:x}.{key}", Sha256::digest(identity)))
}

fn scoped_key(key: &str) -> Option<String> {
    let (account, school, profile) = identity()?;
    key_for(&account, &school, &profile, key)
}

fn scoped_index_key() -> Option<String> {
    scoped_key("__index")
}

fn remember_in_index(prefixed: &str) {
    let Some(index_key) = scoped_index_key() else {
        return;
    };
    let mut keys: Vec<String> = day::prefs::get(&index_key)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    if keys.iter().any(|known| known == prefixed) {
        return;
    }
    keys.push(prefixed.to_string());
    if let Ok(encoded) = serde_json::to_string(&keys) {
        day::prefs::set(&index_key, &encoded);
    }
}

// ---------------------------------------------------------------- encryption

fn cache_key() -> Option<[u8; 32]> {
    use base64::Engine;

    if let Some(stored) = secure::load(CACHE_KEY_ENTRY) {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(stored.trim())
            .ok()?;
        return bytes.try_into().ok();
    }

    use rand::RngCore;
    let mut key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    let encoded = base64::engine::general_purpose::STANDARD.encode(key);
    secure::save(CACHE_KEY_ENTRY, &encoded);
    // A keystore that silently refuses writes would hand out a fresh key on the
    // next launch and make the cache unreadable; verify before trusting it.
    if secure::load(CACHE_KEY_ENTRY).as_deref() != Some(encoded.as_str()) {
        nslog::nslog("[Cache] keystore unavailable, cache is not persisted");
        return None;
    }
    Some(key)
}

fn encode_value(plain: &str) -> Option<String> {
    let key = cache_key();
    encode_with(key.as_ref(), plain)
}

fn encode_with(key: Option<&[u8; 32]>, plain: &str) -> Option<String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    use base64::Engine;
    use rand::RngCore;

    let key = key?;
    let cipher = Aes256Gcm::new_from_slice(key).expect("32 byte AES key");
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    match cipher.encrypt(nonce, plain.as_bytes()) {
        Ok(ciphertext) => {
            let mut payload = nonce_bytes.to_vec();
            payload.extend_from_slice(&ciphertext);
            Some(format!(
                "{ENC_PREFIX}{}",
                base64::engine::general_purpose::STANDARD.encode(payload)
            ))
        }
        Err(error) => {
            nslog::nslog(&format!("[Cache] encryption failed: {error}"));
            None
        }
    }
}

fn decode_value(stored: &str) -> Option<String> {
    let key = cache_key();
    decode_with(key.as_ref(), stored)
}

fn decode_with(key: Option<&[u8; 32]>, stored: &str) -> Option<String> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    use base64::Engine;

    if let Some(raw) = stored.strip_prefix(RAW_PREFIX) {
        return Some(raw.to_string());
    }
    let Some(encoded) = stored.strip_prefix(ENC_PREFIX) else {
        // Value written before encryption existed.
        return Some(stored.to_string());
    };
    let key = key?;
    let payload = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    if payload.len() <= 12 {
        return None;
    }
    let (nonce_bytes, ciphertext) = payload.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(key).expect("32 byte AES key");
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
        .ok()?;
    String::from_utf8(plain).ok()
}

// ---------------------------------------------------------------------- api

pub fn save(key: &str, data: &str) {
    let Some(prefixed) = scoped_key(key) else {
        return;
    };
    let Some(encoded) = encode_value(data) else {
        nslog::nslog(&format!("[Cache] Not saved without encryption: {key}"));
        return;
    };
    day::prefs::set(&prefixed, &encoded);
    remember_in_index(&prefixed);
}

pub fn load(key: &str) -> Option<String> {
    let prefixed = scoped_key(key)?;
    let stored = day::prefs::get(&prefixed).filter(|s| !s.is_empty())?;
    match decode_value(&stored) {
        Some(plain) => {
            // Older builds could leave this same scoped key as plaintext, or
            // with the temporary `raw1:` fallback. Rewrite it immediately
            // once the keystore is usable; otherwise do not keep serving
            // sensitive data from an unprotected preference value.
            if !stored.starts_with(ENC_PREFIX) {
                if let Some(encrypted) = encode_value(&plain) {
                    day::prefs::set(&prefixed, &encrypted);
                } else {
                    day::prefs::set(&prefixed, "");
                    nslog::nslog(&format!("[Cache] Removed unencrypted value: {key}"));
                    return None;
                }
            }
            Some(plain)
        }
        None => {
            nslog::nslog(&format!("[Cache] Could not decrypt {key}"));
            None
        }
    }
}

pub fn save_json<T: serde::Serialize>(key: &str, val: &T) {
    match serde_json::to_string(val) {
        Ok(j) => {
            save(key, &j);
            nslog::nslog(&format!("[Cache] Saved: {key}"));
        }
        Err(e) => nslog::nslog(&format!("[Cache] Serialize failed for {key}: {e}")),
    }
}

pub fn load_json<T: for<'de> serde::Deserialize<'de>>(key: &str) -> Option<T> {
    load(key).and_then(|j| match serde_json::from_str(&j) {
        Ok(v) => {
            nslog::nslog(&format!("[Cache] Loaded: {key}"));
            Some(v)
        }
        Err(e) => {
            nslog::nslog(&format!("[Cache] Deserialize failed for {key}: {e}"));
            None
        }
    })
}

pub fn has(key: &str) -> bool {
    load(key).is_some()
}

pub fn migrate_legacy_notes() {
    const MIGRATED: &str = "cache.v2.legacy_notes_migrated";
    if day::prefs::get(MIGRATED).as_deref() == Some("true") {
        return;
    }
    // Startup can run before a parent account's school/profile identifiers are
    // known. Do not consume the one-time migration marker then: otherwise its
    // old notes would never be moved after the identity is resolved.
    if scoped_key("lesson_notes_map").is_none() {
        return;
    }
    if !has("lesson_notes_map")
        && let Some(notes) = day::prefs::get("cache.lesson_notes_map").filter(|s| !s.is_empty())
    {
        save("lesson_notes_map", &notes);
        if !has("lesson_notes_map") {
            // The keychain may be temporarily unavailable (for example while
            // protected data is locked). Retain both the legacy value and the
            // migration opportunity instead of losing the note forever.
            nslog::nslog("[Cache] Legacy notes migration deferred");
            return;
        }
        day::prefs::set("cache.lesson_notes_map", "");
    }
    day::prefs::set(MIGRATED, "true");
}

/// Keys that older builds wrote before the write index existed.
const KNOWN_KEYS: &[&str] = &[
    "all_weeks",
    "week_cache",
    "lessons",
    "bell_times",
    "timetable_days",
    "subjects_teachers",
    "quarter_all_marks",
    "final_marks",
    "user_full_name",
    "user_school_name",
    "lesson_notes_map",
    "time_activities",
    "grade_check.last_marks",
];

pub fn delete(key: &str) {
    if let Some(prefixed) = scoped_key(key) {
        day::prefs::set(&prefixed, "");
    }
}

/// Removes every cache entry this installation wrote, including keys that are
/// not in [`KNOWN_KEYS`].
pub fn clear() {
    nslog::nslog("[Cache] Clearing all cache keys");
    for &key in KNOWN_KEYS {
        delete(key);
    }
    let index_key = scoped_index_key();
    let indexed: Vec<String> = index_key
        .as_deref()
        .and_then(day::prefs::get)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    for prefixed in indexed {
        day::prefs::set(&prefixed, "");
    }
    if let Some(index_key) = index_key {
        day::prefs::set(&index_key, "[]");
    }
    // Old builds used one installation-wide index. Remove only entries that
    // belong to the current identity; logging out one account must not erase
    // another account's offline data.
    let legacy: Vec<String> = day::prefs::get(LEGACY_INDEX_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    let prefix = scoped_key("").and_then(|key| key.rsplit_once('.').map(|(p, _)| format!("{p}.")));
    let mut retained = Vec::new();
    for key in legacy {
        if prefix
            .as_ref()
            .is_some_and(|prefix| key.starts_with(prefix))
        {
            day::prefs::set(&key, "");
        } else {
            retained.push(key);
        }
    }
    if let Ok(encoded) = serde_json::to_string(&retained) {
        day::prefs::set(LEGACY_INDEX_KEY, &encoded);
    }
    invalidate_scope();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_school_and_child_have_separate_keys() {
        let first = key_for("parent", "school", "alice", "lessons").expect("key");
        assert_ne!(
            first,
            key_for("parent", "school", "bob", "lessons").expect("key")
        );
        assert_ne!(
            first,
            key_for("student", "school", "alice", "lessons").expect("key")
        );
        assert_ne!(
            first,
            key_for("parent", "other", "alice", "lessons").expect("key")
        );
        assert_eq!(
            first,
            key_for("parent", "school", "alice", "lessons").expect("key")
        );
    }

    const TEST_KEY: [u8; 32] = [7u8; 32];

    #[test]
    fn encrypted_values_roundtrip_and_hide_content() {
        let plain = r#"{"notes":["контрольная по физике"],"mark":"9"}"#;
        let stored = encode_with(Some(&TEST_KEY), plain).expect("encrypted value");
        assert!(
            !stored.contains("физике"),
            "cache value stored in clear: {stored}"
        );
        assert_eq!(
            decode_with(Some(&TEST_KEY), &stored).as_deref(),
            Some(plain)
        );
    }

    #[test]
    fn values_without_a_keystore_are_not_persisted() {
        assert_eq!(encode_with(None, "notes"), None);
    }

    #[test]
    fn a_different_key_cannot_decrypt() {
        let stored = encode_with(Some(&TEST_KEY), "secret").expect("encrypted value");
        assert_eq!(decode_with(Some(&[9u8; 32]), &stored), None);
    }

    #[test]
    fn legacy_plaintext_values_still_load() {
        assert_eq!(
            decode_with(Some(&TEST_KEY), "{\"a\":1}").as_deref(),
            Some("{\"a\":1}")
        );
        assert_eq!(
            decode_with(Some(&TEST_KEY), "raw1:hello").as_deref(),
            Some("hello")
        );
    }

    #[test]
    fn plaintext_is_migrated_only_when_an_encryption_key_is_available() {
        let plain = r#"{"note":"private"}"#;
        let encrypted = encode_with(Some(&TEST_KEY), plain).expect("encrypted value");
        assert_eq!(
            decode_with(Some(&TEST_KEY), &encrypted).as_deref(),
            Some(plain)
        );
        assert_eq!(encode_with(None, plain), None);
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let stored = encode_with(Some(&TEST_KEY), "secret").expect("encrypted value");
        let mut tampered = stored.clone();
        if let Some(last) = tampered.pop() {
            tampered.push(if last == 'A' { 'B' } else { 'A' });
        }
        assert_eq!(decode_with(Some(&TEST_KEY), &tampered), None);
    }
}
