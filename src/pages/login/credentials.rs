use super::*;

/// Both credential fields stay mounted together so native password managers
/// can associate the username with its password field.
pub(super) fn login_credentials_view(
    username: Signal<String>,
    password: Signal<String>,
    remember: Signal<bool>,
    username_focused: Signal<bool>,
    password_focused: Signal<bool>,
    state: AppState,
    on_submit: impl Fn() + Clone + 'static,
) -> impl Piece {
    let viewport_height = Signal::new(crate::ios::viewport::get_screen_height());
    let credentials_height = Signal::new(170.0);
    let action_height = Signal::new(60.0);
    let duck_size = crate::pages::login::viewport::animated_duck_size(
        viewport_height,
        credentials_height,
        action_height,
    );
    let show_password = Signal::new(false);
    let next_focus = move || password_focused.set(true);
    let username_field = text_field(username)
        .input_purpose(InputPurpose::Username)
        .submit_label(SubmitLabel::Next)
        .placeholder(res::str::auth_username_placeholder())
        .focused(username_focused)
        .log_pos("Auth:UsernameField")
        .on_submit(next_focus);
    #[cfg(feature = "material")]
    let username_field = username_field.tweak(crate::pages::login::android_input::username);
    #[cfg(feature = "gtk")]
    let username_field = username_field.tweak(crate::pages::login::gtk_input::username);
    let username_field = native_auth_input(username_field, move |node| {
        crate::ios::autofill::username(node, username);
    });

    let password_field = text_field(password)
        .input_purpose(InputPurpose::Password)
        .submit_label(SubmitLabel::Go)
        .secure(move || !show_password.get())
        .placeholder(res::str::auth_password_placeholder())
        .focused(password_focused)
        .id(day::id!(password_field))
        .log_pos("Auth:PasswordField")
        .on_submit(on_submit.clone());
    #[cfg(feature = "material")]
    let password_field = password_field.tweak(crate::pages::login::android_input::password);
    #[cfg(feature = "gtk")]
    let password_field = password_field.tweak(move |node| {
        crate::pages::login::gtk_input::password(node, show_password);
    });
    let password_field = native_auth_input(password_field, move |node| {
        crate::ios::autofill::password(node, password);
    });

    #[cfg(feature = "material")]
    let username_card = username_field.any();
    #[cfg(feature = "gtk")]
    let username_card = username_field.any();
    #[cfg(not(any(feature = "material", feature = "gtk")))]
    let username_card = row((
        vector(res::vectors::tab_login)
            .tint({
                let tint = animated_focus_tint(username_focused, state.accent_color);
                move || tint.get()
            })
            .frame(20.0, 20.0),
        spacer().width(12.0),
        username_field,
    ))
    .align(VAlign::Center)
    .padding(Insets {
        top: 12.0,
        leading: 16.0,
        bottom: 12.0,
        trailing: 16.0,
    })
    .background(move || {
        if auth_dark_theme() {
            Color::rgba(1.0, 1.0, 1.0, 0.07)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.035)
        }
    })
    .glass_radius(16.0)
    .any();

    #[cfg(feature = "material")]
    let password_card = password_field.any();
    #[cfg(feature = "gtk")]
    let password_card = password_field.any();
    #[cfg(not(any(feature = "material", feature = "gtk")))]
    let password_card = {
        let eye_progress = animated_visibility(show_password);
        let visible = eye_progress.clone();
        let eye = zstack((
            vector(res::vectors::eye)
                .tint(Color::hex(0x8E8E93))
                .frame(20.0, 20.0)
                .opacity(move || 1.0 - visible.get()),
            vector(res::vectors::eye_off)
                .tint(Color::hex(0x8E8E93))
                .frame(20.0, 20.0)
                .opacity(move || eye_progress.get()),
        ))
        .frame(36.0, 36.0)
        .on_tap(move || show_password.set(!show_password.get()));
        row((
            vector(res::vectors::lock)
                .tint({
                    let tint = animated_focus_tint(password_focused, state.accent_color);
                    move || tint.get()
                })
                .frame(20.0, 20.0),
            spacer().width(12.0),
            password_field,
            eye,
        ))
        .align(VAlign::Center)
        .padding(Insets {
            top: 6.0,
            leading: 16.0,
            bottom: 6.0,
            trailing: 10.0,
        })
        .background(move || {
            if auth_dark_theme() {
                Color::rgba(1.0, 1.0, 1.0, 0.07)
            } else {
                Color::rgba(0.0, 0.0, 0.0, 0.035)
            }
        })
        .glass_radius(16.0)
        .any()
    };

    let btn_title = move || {
        if state.loading.get() {
            res::str::auth_signing_in().format()
        } else {
            res::str::auth_sign_in().format()
        }
    };
    let action = auth_keyboard_dock(auth_action_button(
        btn_title,
        move || {
            !username.get().trim().is_empty()
                && !password.get().trim().is_empty()
                && !state.loading.get()
        },
        on_submit,
    ));
    let action = crate::pages::login::viewport::report_frame_height(action, action_height);
    let field_gap = 4.0;
    let fields = column((
        username_card
            .padding(Insets {
                top: 0.0,
                leading: 20.0,
                bottom: 0.0,
                trailing: 20.0,
            })
            .grow(Dimension::Width),
        password_card
            .padding(Insets {
                top: 0.0,
                leading: 20.0,
                bottom: 0.0,
                trailing: 20.0,
            })
            .grow(Dimension::Width),
    ))
    .spacing(field_gap)
    .grow(Dimension::Width);
    let credentials = column((
        fields,
        row((
            label(res::str::auth_remember())
                .font(Font::Subheadline)
                .secondary()
                .grow(Dimension::Width),
            toggle(remember),
        ))
        .align(VAlign::Center)
        .padding(Insets {
            top: 12.0,
            leading: 24.0,
            bottom: 8.0,
            trailing: 24.0,
        })
        .grow(Dimension::Width),
    ))
    .spacing(0.0)
    .grow(Dimension::Width);
    let credentials =
        crate::pages::login::viewport::report_frame_height(credentials, credentials_height);
    let duck_zone = zstack((crate::pages::login::lottie_view::duck_login_animation(
        duck_size,
    ),))
    .height(move || {
        crate::pages::login::viewport::duck_zone_height(
            viewport_height,
            credentials_height,
            action_height,
        )
    })
    .grow(Dimension::Width);
    let piece = column((
        duck_zone,
        credentials,
        spacer().grow(Dimension::Both),
        action,
    ))
    .spacing(0.0)
    .grow(Dimension::Both)
    .background(move || {
        if auth_dark_theme() {
            Color::hex(0x000000)
        } else {
            Color::hex(0xFFFFFF)
        }
    });
    #[cfg(feature = "uikit")]
    let piece = {
        use day_uikit::UiKitExt;
        piece.uikit(move |view, _, _| {
            crate::ios::ios_nav::ios_impl::bind_auth_page_title(view, || {
                res::str::auth_username_title().format()
            });
        })
    };
    crate::pages::login::viewport::report_height(piece, viewport_height)
}
