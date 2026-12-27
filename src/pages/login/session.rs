//! Secure credential storage and token refresh lifecycle for the login flow.
//!
//! Interactive authentication stays in `auth.rs`; this module deliberately has
//! no dependency on the login form or navigation state.

use crate::app::AppState;
use crate::app::data::credentials as secure;
use crate::ios::nslog;
use openschool_api::auth::Token;
use std::sync::Mutex;

const TOKEN_KEY: &str = "auth.token";
const REFRESH_KEY: &str = "auth.refresh_token";
const SCHOOL_ID_KEY: &str = "auth.school_id";
const PROFILE_ID_KEY: &str = "auth.profile_id";
const CLASS_ID_KEY: &str = "auth.class_id";
const FULL_NAME_KEY: &str = "auth.full_name";
const SCHOOL_NAME_KEY: &str = "auth.school_name";
const USERNAME_KEY: &str = "auth.username";
const PASSWORD_KEY: &str = "auth.password";
const REMEMBER_KEY: &str = "auth.remember_me";
const ACCOUNT_KEY: &str = "auth.account_id";

static TOKEN_STORE: Mutex<()> = Mutex::new(());
static REFRESH_LOCK: Mutex<()> = Mutex::new(());
static LAST_REFRESH_FAILURE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
const REFRESH_FAILURE_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(5 * 60);

pub(super) fn persist_tokens(token: &Token) -> Result<(), String> {
    let _lock = TOKEN_STORE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    secure::save_many_verified(&[
        (TOKEN_KEY, &token.access_token),
        (REFRESH_KEY, &token.refresh_token),
    ])
}

pub fn ensure_account_id() -> bool {
    if secure::load(ACCOUNT_KEY).is_none()
        && let Some(token) = get_token()
    {
        use sha2::{Digest, Sha256};
        let id = openschool_api::auth::extract_token_usi(&token)
            .unwrap_or_else(|| format!("{:x}", Sha256::digest(token.as_bytes())));
        if secure::save_verified(ACCOUNT_KEY, &id).is_err() {
            return false;
        }
        crate::app::data::cache::invalidate_scope();
    }
    secure::load(ACCOUNT_KEY).is_some()
}

/// Persists the credentials needed to restore a session only when the user
/// explicitly opts into it.  `secure` is backed by the platform keychain; do
/// not move either value to `day::prefs`.
pub(super) fn remember_user(
    state: AppState,
    username: &str,
    password: &str,
    remember: bool,
) -> Result<(), String> {
    if remember {
        secure::save_many_verified(&[
            (USERNAME_KEY, username),
            (PASSWORD_KEY, password),
            (REMEMBER_KEY, "true"),
        ])?;
    } else {
        secure::delete(USERNAME_KEY);
        secure::delete(PASSWORD_KEY);
        secure::save(REMEMBER_KEY, "false");
    }
    state.remember_me.set(remember);
    Ok(())
}

pub fn logout_keys() {
    let _lock = TOKEN_STORE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for key in [
        TOKEN_KEY,
        REFRESH_KEY,
        SCHOOL_ID_KEY,
        PROFILE_ID_KEY,
        CLASS_ID_KEY,
        FULL_NAME_KEY,
        SCHOOL_NAME_KEY,
        REMEMBER_KEY,
        PASSWORD_KEY,
        ACCOUNT_KEY,
    ] {
        secure::delete(key);
    }
    if !crate::pages::pin::biometric::is_enabled() {
        secure::delete(USERNAME_KEY);
    }
}

pub fn save_token(state: AppState, access: &str, refresh: &str) {
    if persist_tokens(&Token {
        access_token: access.into(),
        refresh_token: refresh.into(),
    })
    .is_err()
        || !ensure_account_id()
    {
        logout_keys();
        state
            .error_msg
            .set("api.config: secure storage unavailable".into());
        return;
    }
    if state.is_authenticated.get() {
        crate::pages::diary::data::load_all(state);
    } else {
        state.is_authenticated.set(true);
    }
}

pub fn try_refresh_token() -> Option<String> {
    let _refresh = REFRESH_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    {
        let last_failure = LAST_REFRESH_FAILURE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if last_failure.is_some_and(|at| at.elapsed() < REFRESH_FAILURE_COOLDOWN) {
            return None;
        }
    }
    let (old_refresh, account, remembered_login, access_expired) = {
        let _store = TOKEN_STORE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let old_refresh = secure::load(REFRESH_KEY)?;
        // The credentials are only written when “remember login” is enabled
        // and are deleted when it is disabled. Trust their presence rather
        // than a separate flag: older builds could leave that flag stale
        // after a successful login, which prevented recovery entirely.
        let remembered_login = match (secure::load(USERNAME_KEY), secure::load(PASSWORD_KEY)) {
            (Some(username), Some(password)) if !username.is_empty() && !password.is_empty() => {
                Some((username, password))
            }
            _ => {
                nslog::nslog(
                    "[Auth] session recovery unavailable: stored login credentials missing",
                );
                None
            }
        };
        let access_expired = secure::load(TOKEN_KEY)
            .as_deref()
            .is_some_and(token_is_expiring);
        (
            old_refresh,
            secure::load(ACCOUNT_KEY),
            remembered_login,
            access_expired,
        )
    };
    let mut recovery_attempted = false;
    let result = if access_expired {
        match remembered_login {
            Some((username, password)) => {
                nslog::nslog(
                    "[Auth] access token expired; starting full remembered sign-in before refresh",
                );
                recovery_attempted = true;
                openschool_api::auth::Auth::new()
                    .login_auto_blocking(&username, &password)
                    .map(|token| {
                        nslog::nslog("[Auth] remembered sign-in succeeded");
                        (token.access_token, token.refresh_token)
                    })
            }
            None => openschool_api::auth::refresh_access_token(&old_refresh)
                .map(|(access, refresh)| (access, refresh)),
        }
    } else {
        match openschool_api::auth::refresh_access_token(&old_refresh) {
            Ok((access, refresh)) => Ok((access, refresh)),
            // A refresh request can surface an expired server-side session as
            // a timeout or transport error instead of HTTP 401. When the user
            // opted into remembering the login, retry with the stored account
            // credentials for every refresh failure.
            Err(error) => match remembered_login {
                Some((username, password)) => {
                    nslog::nslog(&format!(
                        "[Auth] refresh failed ({}); starting full remembered sign-in",
                        error.kind().code()
                    ));
                    recovery_attempted = true;
                    openschool_api::auth::Auth::new()
                        .login_auto_blocking(&username, &password)
                        .map(|token| {
                            nslog::nslog("[Auth] remembered sign-in succeeded");
                            (token.access_token, token.refresh_token)
                        })
                }
                None => Err(error),
            },
        }
    };
    match result {
        Ok((access, refresh)) => {
            *LAST_REFRESH_FAILURE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            let _store = TOKEN_STORE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if secure::load(REFRESH_KEY).as_deref() != Some(&old_refresh)
                || secure::load(ACCOUNT_KEY) != account
            {
                return None;
            }
            if secure::save_many_verified(&[(TOKEN_KEY, &access), (REFRESH_KEY, &refresh)]).is_err()
            {
                return None;
            }
            Some(access)
        }
        Err(error) => {
            *LAST_REFRESH_FAILURE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(std::time::Instant::now());
            if recovery_attempted {
                nslog::nslog(&format!(
                    "[Auth] remembered sign-in failed: {} ({})",
                    error.kind().code(),
                    error.detail()
                ));
            }
            nslog::nslog(&format!(
                "[Auth] refresh failed: {} ({})",
                error.kind().code(),
                error.detail()
            ));
            None
        }
    }
}

/// Performs a full credential login without trying the possibly revoked
/// refresh token first. This is used after an authenticated API request gets
/// HTTP 403, which means the server rejected the current session.
pub fn force_remembered_sign_in() -> Option<String> {
    let _refresh = REFRESH_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    {
        let last_failure = LAST_REFRESH_FAILURE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if last_failure.is_some_and(|at| at.elapsed() < REFRESH_FAILURE_COOLDOWN) {
            return None;
        }
    }
    let credentials = {
        let _store = TOKEN_STORE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match (secure::load(USERNAME_KEY), secure::load(PASSWORD_KEY)) {
            (Some(username), Some(password)) if !username.is_empty() && !password.is_empty() => {
                Some((username, password))
            }
            _ => None,
        }
    }?;
    nslog::nslog("[Auth] server rejected session; starting full remembered sign-in");
    match openschool_api::auth::Auth::new().login_auto_blocking(&credentials.0, &credentials.1) {
        Ok(token) if persist_tokens(&token).is_ok() && ensure_account_id() => {
            *LAST_REFRESH_FAILURE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            nslog::nslog("[Auth] full remembered sign-in succeeded");
            Some(token.access_token)
        }
        Ok(_) => {
            *LAST_REFRESH_FAILURE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(std::time::Instant::now());
            nslog::nslog("[Auth] full remembered sign-in failed: secure storage");
            None
        }
        Err(error) => {
            *LAST_REFRESH_FAILURE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(std::time::Instant::now());
            nslog::nslog(&format!(
                "[Auth] full remembered sign-in failed: {} ({})",
                error.kind().code(),
                error.detail()
            ));
            None
        }
    }
}

pub fn get_token() -> Option<String> {
    secure::load(TOKEN_KEY)
}

pub fn has_stored_credentials() -> bool {
    secure::load(REMEMBER_KEY).as_deref() == Some("true")
        && secure::load(USERNAME_KEY).is_some()
        && secure::load(PASSWORD_KEY).is_some()
}

pub fn get_stored_ids() -> (String, String, String) {
    (
        secure::load(SCHOOL_ID_KEY).unwrap_or_default(),
        secure::load(CLASS_ID_KEY).unwrap_or_default(),
        secure::load(PROFILE_ID_KEY).unwrap_or_default(),
    )
}

pub fn store_ids(
    school_id: &str,
    class_id: &str,
    profile_id: &str,
    full_name: &str,
    school_name: &str,
) -> Result<(), String> {
    secure::save_many_verified(&[
        (SCHOOL_ID_KEY, school_id),
        (CLASS_ID_KEY, class_id),
        (PROFILE_ID_KEY, profile_id),
        (FULL_NAME_KEY, full_name),
        (SCHOOL_NAME_KEY, school_name),
    ])?;
    crate::app::data::cache::invalidate_scope();
    crate::app::data::cache::migrate_legacy_notes();
    Ok(())
}

static BG_REFRESH_STARTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static BG_REFRESH_ENABLED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
const TOKEN_REFRESH_LEEWAY: u64 = 5 * 60;
const FALLBACK_REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(55 * 60);

pub fn token_is_expiring(token: &str) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    openschool_api::auth::extract_token_exp(token)
        .is_some_and(|expiry| expiry <= now.saturating_add(TOKEN_REFRESH_LEEWAY))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefreshReason {
    ExpiringToken,
    FallbackInterval,
}

fn refresh_reason(
    token: &str,
    now: u64,
    fallback_elapsed: std::time::Duration,
) -> Option<RefreshReason> {
    match openschool_api::auth::extract_token_exp(token) {
        Some(expiry) if expiry <= now.saturating_add(TOKEN_REFRESH_LEEWAY) => {
            Some(RefreshReason::ExpiringToken)
        }
        Some(_) => None,
        None if fallback_elapsed >= FALLBACK_REFRESH_INTERVAL => {
            Some(RefreshReason::FallbackInterval)
        }
        None => None,
    }
}

pub fn start_background_refresh() {
    use std::sync::atomic::Ordering;

    BG_REFRESH_ENABLED.store(true, Ordering::Release);
    if BG_REFRESH_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    crate::app::data::worker::spawn_guarded(
        "background-token-refresh",
        || {
            let mut last_fallback_refresh = std::time::Instant::now();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                if !BG_REFRESH_ENABLED.load(std::sync::atomic::Ordering::Acquire) {
                    continue;
                }
                let Some(token) = get_token() else { continue };
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0);
                let Some(reason) = refresh_reason(&token, now, last_fallback_refresh.elapsed())
                else {
                    continue;
                };
                let refreshed = try_refresh_token().is_some();
                if refreshed || reason == RefreshReason::FallbackInterval {
                    last_fallback_refresh = std::time::Instant::now();
                }
            }
        },
        || {
            BG_REFRESH_STARTED.store(false, std::sync::atomic::Ordering::Release);
            day::reactive::on_main_delayed(60_000, || {
                if BG_REFRESH_ENABLED.load(std::sync::atomic::Ordering::Acquire) {
                    start_background_refresh();
                }
            });
        },
    );
}

pub fn stop_background_refresh() {
    BG_REFRESH_ENABLED.store(false, std::sync::atomic::Ordering::Release);
}

#[cfg(all(test, feature = "mock"))]
mod tests {
    use super::*;

    #[test]
    fn fallback_refresh_is_throttled_even_after_a_failed_attempt() {
        assert_eq!(
            refresh_reason("not-a-jwt", 1_000, FALLBACK_REFRESH_INTERVAL),
            Some(RefreshReason::FallbackInterval)
        );
        assert_eq!(
            refresh_reason(
                "not-a-jwt",
                1_000,
                FALLBACK_REFRESH_INTERVAL - std::time::Duration::from_secs(1)
            ),
            None
        );
    }

    #[test]
    fn expiring_tokens_bypass_the_fallback_interval() {
        assert_eq!(
            refresh_reason(
                "header.eyJleHAiOjEwMDB9.signature",
                1_000,
                std::time::Duration::ZERO,
            ),
            Some(RefreshReason::ExpiringToken)
        );
        assert_eq!(
            refresh_reason(
                "header.eyJleHAiOjIwMDB9.signature",
                1_000,
                FALLBACK_REFRESH_INTERVAL,
            ),
            None
        );
    }
}
