use crate::app::AppState;
use crate::app::data::session as app_session;
use crate::ios::nslog;
use openschool_api::auth::{Auth, ParentLoginResult, Token};
use super::AuthRole;
pub use super::session::{
    ensure_account_id, force_remembered_sign_in, get_stored_ids, get_token,
    has_stored_credentials, logout_keys, save_token,
    start_background_refresh, stop_background_refresh, store_ids, token_is_expiring,
    try_refresh_token,
};
use super::session::{persist_tokens, remember_user};

pub(super) fn password_validation_message(
    error: openschool_api::auth::PasswordValidationError,
) -> String {
    match error {
        openschool_api::auth::PasswordValidationError::Requirements => {
            crate::res::str::auth_password_requirements().format()
        }
        openschool_api::auth::PasswordValidationError::ForbiddenCharacter => {
            crate::res::str::auth_password_forbidden().format()
        }
    }
}

fn finish_login(state: AppState, token: Token, username: &str, password: &str, remember: bool) {
    if persist_tokens(&token).is_err()
        || !ensure_account_id()
        || remember_user(state, username, password, remember).is_err()
    {
        logout_keys();
        state.loading.set(false);
        state
            .error_msg
            .set("api.config: secure storage unavailable".into());
        return;
    }
    state.setup_new_password_active.set(false);
    state.setup_temp_password_data.set(None);
    state.loading.set(false);
    crate::ios::keyboard::dismiss();
    state.current_section.set(crate::Section::Diary);
    state.is_authenticated.set(true);
}

pub(super) fn login(
    state: AppState,
    username: &str,
    password: &str,
    remember: bool,
    role: AuthRole,
) {
    app_session::invalidate();
    let ticket = app_session::ticket();
    crate::pages::diary::data::clear_data(state);
    state.loading.set(true);
    let username = username.to_string();
    let password = password.to_string();
    if role == AuthRole::Teacher {
        state.loading.set(false);
        state.error_msg.set(crate::res::str::auth_teacher_unavailable().format());
        return;
    }
    // A panic in the sign-in flow must not leave the action button spinning
    // forever, so the worker reports it and the spinner is settled here.
    let panic_ticket = ticket;
    crate::app::data::worker::spawn_guarded(
        "login",
        move || {
            let auth = Auth::new();
            let result = match role {
                AuthRole::Parent => auth.login_parent_with_status_blocking(&username, &password),
                AuthRole::Student => auth
                    .login_student_blocking(&username, &password)
                    .map(ParentLoginResult::Success),
                AuthRole::Teacher => unreachable!(),
            };
            ticket.publish(move |state| match result {
                Ok(ParentLoginResult::Success(token)) => {
                    finish_login(state, token, &username, &password, remember)
                }
                Ok(ParentLoginResult::RequiresNewPassword {
                    token,
                    parent_uuid,
                    temp_password,
                }) => {
                    if persist_tokens(&token).is_err() || !ensure_account_id() {
                        logout_keys();
                        state
                            .error_msg
                            .set("api.config: secure storage unavailable".into());
                        state.loading.set(false);
                        return;
                    }
                    if remember_user(state, &username, &password, remember).is_err() {
                        logout_keys();
                        state
                            .error_msg
                            .set("api.config: secure storage unavailable".into());
                        state.loading.set(false);
                        return;
                    }
                    state.setup_temp_password_data.set(Some((
                        parent_uuid,
                        temp_password.unwrap_or(password),
                        username,
                    )));
                    state.setup_new_password_active.set(true);
                    state.loading.set(false);
                    crate::ios::keyboard::dismiss();
                }
                Err(e) => {
                    // Report only the fixed flow stage. Error details may carry
                    // OAuth parameters or server-provided account information.
                    let stage = match role {
                        AuthRole::Parent => "parent",
                        AuthRole::Student => match e.detail().strip_prefix("login step ").and_then(|s| s.chars().next()) {
                            Some('1') => "student-1",
                            Some('2') => "student-2",
                            Some('3') => "student-3",
                            Some('4') => "student-4",
                            Some('5') => "student-5",
                            Some('6') => "student-6",
                            Some('7') => "student-7",
                            _ => "student-unknown",
                        },
                        AuthRole::Teacher => "teacher",
                    };
                    crate::ios::nslog::nslog(&format!(
                        "[Auth] login failed: {} stage={stage}", e.kind().code()
                    ));
                    // The attempt failed, so no stale session may survive it.
                    logout_keys();
                    state.error_msg.set(e.to_string());
                    state.loading.set(false);
                }
            });
        },
        move || {
            panic_ticket.publish(|state| {
                crate::ios::nslog::nslog("[Auth] login worker panicked");
                state
                    .error_msg
                    .set("api.unexpected: login worker panicked".into());
                state.loading.set(false);
            });
        },
    );
}

pub fn complete_parent_new_password(
    state: AppState,
    parent_uuid: &str,
    old_password: &str,
    new_password: &str,
    username: &str,
    remember: bool,
) {
    if let Err(e) = openschool_api::auth::validate_parent_password(new_password) {
        state.error_msg.set(password_validation_message(e));
        return;
    }
    let Some(token) = get_token() else {
        state
            .error_msg
            .set("http.unauthorized: session expired".into());
        return;
    };
    let ticket = app_session::ticket();
    state.loading.set(true);
    state.error_msg.set(String::new());
    let (parent, old, new, username) = (
        parent_uuid.to_string(),
        old_password.to_string(),
        new_password.to_string(),
        username.to_string(),
    );
    let panic_ticket = ticket;
    crate::app::data::worker::spawn_guarded(
        "parent-password-setup",
        move || {
            let result =
                openschool_api::client::blocking::build_client(&token).and_then(|client| {
                    openschool_api::client::blocking::change_parent_temp_password(
                        &client, &parent, &old, &new,
                    )
                });
            match result {
                Ok(()) => {
                    let result = Auth::new().login_parent_blocking(&username, &new);
                    ticket.publish(move |state| match result {
                        Ok(token) => finish_login(state, token, &username, &new, remember),
                        Err(e) => {
                            logout(state);
                            nslog::nslog(&format!(
                                "[Auth] login after password update failed: {}",
                                e.kind().code()
                            ));
                            state.error_msg.set(e.to_string());
                        }
                    });
                }
                Err(e) => ticket.publish(move |state| {
                    nslog::nslog(&format!(
                        "[Auth] password setup failed: {}",
                        e.kind().code()
                    ));
                    state.error_msg.set(e.to_string());
                    state.loading.set(false);
                }),
            }
        },
        move || {
            panic_ticket.publish(|state| {
                nslog::nslog("[Auth] password setup worker panicked");
                state
                    .error_msg
                    .set("api.unexpected: password setup worker panicked".into());
                state.loading.set(false);
            });
        },
    );
}

pub fn logout(state: AppState) {
    app_session::invalidate();
    stop_background_refresh();
    crate::pages::diary::grade_checker::stop_grade_checker();
    crate::app::data::cache::clear();
    crate::pages::diary::attachments::clear_download_cache();
    logout_keys();
    day::reactive::batch(|| {
        crate::pages::diary::data::clear_data(state);
        crate::ios::keyboard::dismiss();
        crate::pages::login::reset_auth_flow();
        state.error_msg.set(String::new());
        state.notice_route.set(None);
        state.notice.set(None);
        state.show_network_modal.set(None);
        state.loading.set(false);
        state.settings_tab.set(0);
        state.remember_me.set(false);
        state.biometric_ok.set(false);
        state.pin_lock_active.set(false);
        state.pin_setup_active.set(false);
        state.pin_input.set(String::new());
        state.pin_error.set(false);
        state.is_parent.set(false);
        state.parent_children.set(Vec::new());
        state.active_child_index.set(0);
        state.setup_new_password_active.set(false);
        state.setup_temp_password_data.set(None);
        state.current_section.set(crate::Section::Diary);
        state.is_authenticated.set(false);
    });
}

#[cfg(all(test, feature = "mock"))]
mod tests {
    use super::*;
    use day::prelude::*;

    #[test]
    fn successful_login_opens_diary_from_another_section() {
        if std::env::var_os("ESCHOOL_LOGIN_ISOLATED_TEST").is_none() {
            let prefs =
                std::env::temp_dir().join(format!("eschool-login-test-{}", std::process::id()));
            std::fs::create_dir_all(&prefs).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .env("ESCHOOL_LOGIN_ISOLATED_TEST", "1")
                .env("XDG_CONFIG_HOME", &prefs)
                .args(["--exact", "crate::pages::login::auth::tests::successful_login_opens_diary_from_another_section"])
                .output()
                .unwrap();
            let _ = std::fs::remove_dir_all(prefs);
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }

        let (mock, _) = day_mock::MockToolkit::new();
        day_core::launch_with(mock, day_spec::WindowOptions::default(), || {
            AppState::scoped(|_| spacer()).any()
        });
        let state = AppState::get_main().unwrap();
        state.current_section.set(crate::Section::Settings);
        state.loading.set(true);
        state.setup_new_password_active.set(true);

        finish_login(
            state,
            Token {
                access_token: "test-access".into(),
                refresh_token: "test-refresh".into(),
            },
            "test-account",
            "test-password",
            false,
        );

        assert!(state.is_authenticated.get());
        assert_eq!(state.current_section.get(), crate::Section::Diary);
        assert!(!state.loading.get());
        assert!(!state.setup_new_password_active.get());
        day_core::uninstall_tree();
    }
}
