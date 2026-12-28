use super::*;

fn validate_password_pair(password: &str, confirmation: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err(res::str::auth_enter_new_password().format());
    }
    if password != confirmation {
        return Err(res::str::auth_passwords_mismatch().format());
    }
    openschool_api::auth::validate_parent_password(password)
        .map_err(crate::pages::login::auth::password_validation_message)
}

/// Validates and starts the required-password-change request from either the
/// keyboard submit action or the visible button. Both entry points must keep
/// the original sign-in preference instead of silently changing it.
fn submit_password_setup(
    state: AppState,
    new_password: Signal<String>,
    confirm_password: Signal<String>,
    error_local: Signal<String>,
) {
    if state.loading.get() {
        return;
    }
    let password = new_password.get_untracked();
    let confirmation = confirm_password.get_untracked();
    if let Err(error) = validate_password_pair(&password, &confirmation) {
        error_local.set(error);
        return;
    }
    let Some((parent_uuid, old_password, username)) =
        state.setup_temp_password_data.get_untracked()
    else {
        return;
    };

    error_local.set(String::new());
    state.error_msg.set(String::new());
    crate::ios::keyboard::dismiss();
    crate::app::preferences::haptics::pop();
    crate::pages::login::auth::complete_parent_new_password(
        state,
        &parent_uuid,
        &old_password,
        &password,
        &username,
        state.remember_me.get_untracked(),
    );
}

pub(super) fn setup_password_form(state: AppState, show_logs: Signal<bool>) -> impl Piece {
    let new_password = Signal::new(String::new());
    let confirm_password = Signal::new(String::new());
    let confirm_focused = Signal::new(false);
    let error_local = Signal::new(String::new());
    let kb_h = crate::ios::keyboard::keyboard_height_signal();
    crate::components::notice::bind_error(state, error_local, |message| {
        crate::components::notice::Notice::error(res::str::auth_setup_title().format(), message)
    });

    column((
        debug_log_button(show_logs),
        spacer().height(16.0),
        column((
            label(res::str::auth_setup_heading())
                .font(Font::Title)
                .bold()
                .align(TextAlign::Center),
            label(res::str::auth_setup_description())
                .font(Font::Subheadline)
                .secondary()
                .align(TextAlign::Center)
                .padding(Insets {
                    top: 6.0,
                    leading: 24.0,
                    bottom: 16.0,
                    trailing: 24.0,
                }),
        ))
        .log_pos("Setup:TitleColumn")
        .grow(Dimension::Width),
        column((
            label(res::str::auth_new_password())
                .font(Font::Caption2)
                .bold()
                .secondary(),
            text_field(new_password)
                .secure(true)
                .input_purpose(InputPurpose::NewPassword)
                .submit_label(SubmitLabel::Next)
                .tweak(crate::ios::autofill::new_password)
                .grow(Dimension::Width)
                .log_pos("Setup:NewPasswordField")
                .on_submit(move || {
                    confirm_focused.set(true);
                }),
        ))
        .spacing(4.0)
        .padding(Insets {
            top: 10.0,
            leading: 16.0,
            bottom: 10.0,
            trailing: 16.0,
        })
        .background(move || {
            if auth_dark_theme() {
                Color::rgba(1.0, 1.0, 1.0, 0.07)
            } else {
                Color::rgba(0.0, 0.0, 0.0, 0.04)
            }
        })
        .corner_radius(16.0)
        .padding(Insets {
            top: 0.0,
            leading: 20.0,
            bottom: 12.0,
            trailing: 20.0,
        })
        .grow(Dimension::Width),
        column((
            label(res::str::auth_repeat_password())
                .font(Font::Caption2)
                .bold()
                .secondary(),
            text_field(confirm_password)
                .secure(true)
                .input_purpose(InputPurpose::NewPassword)
                .submit_label(SubmitLabel::Done)
                .tweak(crate::ios::autofill::new_password)
                .focused(confirm_focused)
                .grow(Dimension::Width)
                .log_pos("Setup:ConfirmPasswordField")
                .on_submit(move || {
                    submit_password_setup(state, new_password, confirm_password, error_local);
                }),
        ))
        .spacing(4.0)
        .padding(Insets {
            top: 10.0,
            leading: 16.0,
            bottom: 10.0,
            trailing: 16.0,
        })
        .background(move || {
            if auth_dark_theme() {
                Color::rgba(1.0, 1.0, 1.0, 0.07)
            } else {
                Color::rgba(0.0, 0.0, 0.0, 0.04)
            }
        })
        .corner_radius(16.0)
        .padding(Insets {
            top: 0.0,
            leading: 20.0,
            bottom: 12.0,
            trailing: 20.0,
        })
        .grow(Dimension::Width),
        spacer().grow(Dimension::Both),
        button(move || {
            if state.loading.get() {
                res::str::auth_password_saving().format()
            } else {
                res::str::auth_create_password().format()
            }
        })
        .prominent()
        .height(50.0)
        .grow(Dimension::Width)
        .padding(Insets {
            top: 0.0,
            leading: 24.0,
            bottom: 12.0,
            trailing: 24.0,
        })
        .log_pos("Setup:SubmitButton")
        .action(move || {
            submit_password_setup(state, new_password, confirm_password, error_local);
        })
        .padding(Insets {
            top: 0.0,
            leading: 24.0,
            bottom: 8.0,
            trailing: 24.0,
        })
        .grow(Dimension::Width),
        button(res::str::auth_back_to_sign_in())
            .log_pos("Setup:BackButton")
            .action(move || {
                crate::app::preferences::haptics::tick();
                crate::ios::keyboard::dismiss();
                state.setup_new_password_active.set(false);
                state.setup_temp_password_data.set(None);
            })
            .padding(Insets {
                top: 0.0,
                leading: 24.0,
                bottom: 8.0,
                trailing: 24.0,
            }),
        spacer().height(move || {
            let h = kb_h.get();
            if h > 0.0 {
                let safe_b = crate::ios::keyboard::get_safe_area_bottom();
                (h - safe_b).max(0.0) + 12.0
            } else {
                4.0
            }
        }),
    ))
    .grow(Dimension::Both)
}
