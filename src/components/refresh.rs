//! Common completion handling for pull-to-refresh controls.

use crate::app::AppState;
use day::prelude::*;

/// Stops a pull-to-refresh indicator when the shared diary reload has settled.
///
/// `load_all` owns `AppState::loading` for its complete asynchronous lifetime,
/// including failure paths. Keeping this binding beside the control prevents a
/// page from either hiding the indicator before the request starts or leaving
/// it spinning indefinitely after a response.
pub fn finish_when_load_settles(state: AppState, refreshing: Signal<bool>) {
    day::reactive::watch(
        move || state.loading.get(),
        move |loading, _| {
            if !*loading {
                refreshing.set(false);
            }
        },
    );
}

/// Starts a diary reload for a pull-to-refresh control.
///
/// Most reloads become asynchronous and `finish_when_load_settles` dismisses
/// the indicator later. A missing credential is rejected synchronously by
/// `load_all`, however, so settle the control here as well instead of waiting
/// for a `loading` transition that never occurs.
pub fn reload_diary(state: AppState, refreshing: Signal<bool>) {
    if !state.is_authenticated.get() {
        refreshing.set(false);
        return;
    }
    crate::pages::diary::data::load_all(state);
    if !state.loading.get() {
        refreshing.set(false);
    }
}

#[cfg(all(test, feature = "mock"))]
mod tests {
    use super::*;

    #[test]
    fn unauthenticated_refresh_finishes_immediately() {
        day_core::uninstall_tree();
        let (mock, _) = day_mock::MockToolkit::new();
        day_core::launch_with(mock, day_spec::WindowOptions::default(), || {
            AppState::scoped(|state| {
                state.is_authenticated.set(false);
                let refreshing = Signal::new(true);
                reload_diary(state, refreshing);
                assert!(!refreshing.get());
                spacer()
            })
            .any()
        });
        day_core::uninstall_tree();
    }

    #[test]
    fn missing_token_settles_refresh_and_exposes_session_error() {
        day_core::uninstall_tree();
        let (mock, _) = day_mock::MockToolkit::new();
        day_core::launch_with(mock, day_spec::WindowOptions::default(), || {
            AppState::scoped(|state| {
                // The secure-store sandbox has no credential. This models a
                // token removed between authentication and a manual refresh.
                state.is_authenticated.set(true);
                let refreshing = Signal::new(true);
                reload_diary(state, refreshing);
                assert!(!refreshing.get());
                assert_eq!(state.error_msg.get(), "http.unauthorized: session expired");
                spacer()
            })
            .any()
        });
        day_core::uninstall_tree();
    }
}
