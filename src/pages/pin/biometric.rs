use crate::ios::nslog;

const BIOMETRIC_KEY: &str = "auth.biometric_enabled";

pub fn is_available() -> bool {
    let available =
        day_part_biometrics::availability() == day_part_biometrics::Availability::Available;
    nslog::nslog(&format!("[Biometric] is_available: {available}"));
    available
}

pub fn is_enabled() -> bool {
    crate::app::data::credentials::load(BIOMETRIC_KEY)
        .map(|v| v == "true")
        .unwrap_or(false)
}

/// Persists the preference before the settings UI is allowed to advertise it.
/// A keychain failure must not leave a switch enabled only in memory.
pub fn set_enabled(enabled: bool) -> bool {
    match crate::app::data::credentials::save_verified(
        BIOMETRIC_KEY,
        if enabled { "true" } else { "false" },
    ) {
        Ok(()) => {
            nslog::nslog(&format!("[Biometric] Set enabled: {enabled}"));
            true
        }
        Err(error) => {
            nslog::nslog(&format!(
                "[Biometric] Could not save enabled state: {error}"
            ));
            false
        }
    }
}

pub fn authenticate_async(_state: crate::app::AppState) {
    let ticket = crate::app::data::session::ticket();
    nslog::nslog("[Biometric] authenticate_async: calling day::biometrics::authenticate");
    day_part_biometrics::authenticate(
        day_part_biometrics::Prompt::new(crate::res::str::permission_biometrics().format()),
        move |result| {
            let ok = result.is_ok();
            nslog::nslog(&format!("[Biometric] Reply: success={ok}"));
            ticket.publish(move |state| {
                let unlock = should_accept_success(
                    ok,
                    is_enabled(),
                    crate::pages::pin::security::is_enabled(),
                    state.pin_lock_active.get(),
                );
                state.biometric_ok.set(unlock);
            });
        },
    );
}

/// Native authentication requests can outlive a settings change. A success is
/// useful only while biometric unlock and the PIN lock are still active.
fn should_accept_success(
    authentication_succeeded: bool,
    biometric_enabled: bool,
    pin_enabled: bool,
    lock_active: bool,
) -> bool {
    authentication_succeeded && biometric_enabled && pin_enabled && lock_active
}

#[cfg(test)]
mod tests {
    use super::should_accept_success;

    #[test]
    fn stale_biometric_success_cannot_unlock_after_settings_change() {
        assert!(should_accept_success(true, true, true, true));
        assert!(!should_accept_success(true, false, true, true));
        assert!(!should_accept_success(true, true, false, true));
        assert!(!should_accept_success(true, true, true, false));
        assert!(!should_accept_success(false, true, true, true));
    }
}
