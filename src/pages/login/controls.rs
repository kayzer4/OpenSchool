use super::*;
use super::super::AuthRole;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum AuthRoute {
    Login,
    Password,
}

impl Route for AuthRoute {
    fn key(&self) -> String {
        match self {
            AuthRoute::Login => "login".into(),
            AuthRoute::Password => "password".into(),
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "login" => Some(AuthRoute::Login),
            "password" => Some(AuthRoute::Password),
            _ => None,
        }
    }
    fn title(&self) -> String {
        match self {
            AuthRoute::Login => res::str::auth_username_title().format(),
            AuthRoute::Password => res::str::auth_password_title().format(),
        }
    }
}

pub(super) fn auth_action_button<M>(
    title: impl IntoText<M>,
    enabled: impl Fn() -> bool + 'static,
    action: impl Fn() + 'static,
) -> impl Piece {
    // Keep this a plain UIKit button until the final native tweak.  Calling
    // `.prominent()` here makes Day install its normal filled configuration
    // after the glass configuration during initial realization.
    let piece = button(title).enabled(enabled).action(action);
    // Native callbacks must attach to the button itself, before Day's
    // sizing/padding wrappers. Otherwise no UIKit button is reached.
    #[cfg(feature = "uikit")]
    let piece = piece.tweak(native_glass_auth_button);
    #[cfg(not(feature = "uikit"))]
    let piece = piece.prominent();

    piece
        .id(day::id!(login_btn))
        .height(52.0)
        .grow(Dimension::Width)
        // Keep the declarative capsule for non-UIKit toolkits.  On UIKit the
        // final glass tweak releases the layer clip for the native effect.
        .corner_radius(26.0)
        .log_pos("Auth:ActionButton")
        .padding(Insets {
            top: 0.0,
            leading: 20.0,
            bottom: 8.0,
            trailing: 20.0,
        })
        .animation(AnimSpec::ease_out(200))
}

#[cfg(feature = "uikit")]
fn native_glass_auth_button(node: day::RNode) {
    // This runs after every Day sizing/decorating operation, so it is the
    // configuration UIKit actually displays rather than a style Day replaces.
    crate::components::modal::native_glass_button(node, true);
}

pub fn auth_toolbar() -> Vec<ToolbarEntry> {
    let locale = day::locale().get().to_lowercase();
    let _ = get_auth_state().settings_revision.get();
    let theme = day::prefs::get(crate::THEME_KEY);
    let dark = auth_dark_theme();
    let language_items = vec![
        menu_item("RU · Русский")
            .id(day::id!(auth_language_ru))
            .checked(locale.starts_with("ru"))
            .action(|| choose_auth_language("ru")),
        menu_item("BE · Беларуская")
            .id(day::id!(auth_language_be))
            .checked(locale.starts_with("be"))
            .action(|| choose_auth_language("be")),
        menu_item("EN · English")
            .id(day::id!(auth_language_en))
            .checked(locale.starts_with("en"))
            .action(|| choose_auth_language("en")),
    ];
    let appearance_items = vec![
        menu_item(res::str::auth_theme_system().format())
            .id(day::id!(auth_theme_system))
            .icon(Symbol::Auto)
            .checked(!matches!(theme.as_deref(), Some("light" | "dark")))
            .action(|| choose_auth_theme(None)),
        menu_item(res::str::auth_theme_light().format())
            .id(day::id!(auth_theme_light))
            .icon(Symbol::Light)
            .checked(theme.as_deref() == Some("light"))
            .action(|| choose_auth_theme(Some(false))),
        menu_item(res::str::auth_theme_dark().format())
            .id(day::id!(auth_theme_dark))
            .icon(Symbol::Dark)
            .checked(theme.as_deref() == Some("dark"))
            .action(|| choose_auth_theme(Some(true))),
    ];
    #[cfg(feature = "material")]
    return vec![
        toolbar_menu(
            day::id!(auth_language_menu),
            res::str::auth_language(),
            language_items,
        )
        .image("globe".to_string())
        .placement(ToolbarPlacement::Primary),
        toolbar_menu(
            day::id!(auth_appearance_menu),
            res::str::auth_appearance(),
            appearance_items,
        )
        .icon(if dark { Symbol::Dark } else { Symbol::Light })
        .placement(ToolbarPlacement::Primary),
    ];
    #[cfg(not(feature = "material"))]
    {
        let language = sub_menu(res::str::auth_language().format(), language_items).image("globe");
        let appearance = sub_menu(res::str::auth_appearance().format(), appearance_items)
            .icon(if dark { Symbol::Dark } else { Symbol::Light });
        vec![
            toolbar_menu(
                day::id!(auth_options),
                res::str::auth_options(),
                vec![language, appearance],
            )
            .icon(Symbol::More)
            .placement(ToolbarPlacement::Primary),
        ]
    }
}

pub(super) fn choose_auth_language(locale: &'static str) {
    if day::locale().get_untracked().starts_with(locale) {
        return;
    }
    crate::ios::autofill::sync_values();
    day::prefs::set(crate::LOCALE_KEY, locale);
    set_locale(locale);
    crate::app::preferences::colors::reapply_saved_appearance();
    get_auth_state()
        .settings_revision
        .update(|revision| *revision += 1);
    crate::ios::autofill::refresh_active();
    crate::app::preferences::haptics::tick();
}

pub(super) fn choose_auth_theme(appearance: Option<bool>) {
    match appearance {
        Some(true) => {
            day::prefs::set(crate::THEME_KEY, "dark");
        }
        Some(false) => {
            day::prefs::set(crate::THEME_KEY, "light");
        }
        None => {
            day::prefs::remove(crate::THEME_KEY);
        }
    }
    day::set_appearance(appearance);
    crate::app::preferences::colors::apply_platform_tint(
        crate::app::preferences::colors::accent_hex(),
    );
    get_auth_state()
        .settings_revision
        .update(|revision| *revision += 1);
    crate::app::preferences::haptics::tick();
}

pub(super) fn intro_view(on_start: impl Fn() + 'static) -> impl Piece {
    let role = get_auth_state().role;
    let settings_revision = get_auth_state().settings_revision;
    let auth_text = move || {
        let _ = settings_revision.get();
        if auth_dark_theme() {
            Color::hex(0xFFFFFF)
        } else {
            Color::hex(0x111827)
        }
    };
    let auth_secondary = move || {
        let _ = settings_revision.get();
        if auth_dark_theme() {
            Color::rgba(1.0, 1.0, 1.0, 0.72)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.62)
        }
    };
    let piece = column((
        spacer().height(16.0),
        label("OpenSchool")
            .font(Font::LargeTitle)
            .bold()
            .color(auth_text)
            .align(TextAlign::Center),
        spacer().height(6.0),
        label(res::str::auth_intro_subtitle())
            .font(Font::Headline)
            .color(auth_secondary)
            .align(TextAlign::Center),
        spacer().height(10.0),
        label(res::str::auth_intro_description())
            .font(Font::Subheadline)
            .color(auth_secondary)
            .align(TextAlign::Center)
            .padding(Insets {
                top: 0.0,
                leading: 32.0,
                bottom: 0.0,
                trailing: 32.0,
            }),
        spacer().height(18.0),
        role_selector(role),
        spacer().height(8.0),
        spacer().grow(Dimension::Both),
        row((
            spacer().grow(Dimension::Both),
            crate::pages::login::lottie_view::duck_intro_animation(240.0),
            spacer().grow(Dimension::Both),
        )),
        spacer().grow(Dimension::Both),
        auth_keyboard_dock(auth_action_button(
            res::str::auth_start(),
            move || role.get() != AuthRole::Teacher,
            on_start,
        )),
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
        piece.uikit(move |view, _class, _mtm| {
            let _ = view;
        })
    };

    piece
}

pub(super) fn auth_dark_theme() -> bool {
    let _ = get_auth_state().settings_revision.get();
    crate::app::preferences::colors::app_dark_theme()
}

fn role_selector(role: Signal<AuthRole>) -> impl Piece {
    // Read the process-wide preference instead of requiring an AppState
    // ambient scope.  The welcome screen is also mounted by layout tests
    // outside a window scope, and the color preference is already kept in the
    // shared atomic color store.
    let accent = crate::app::preferences::colors::primary();
    // Keep the control compact and give every segment the same hit area.  The
    // fixed geometry also keeps the indicator from jumping when the locale
    // changes and a translated title has a different intrinsic width.
    const SEGMENT: f64 = 92.0;
    const TRACK_HEIGHT: f64 = 44.0;
    const PILL_HEIGHT: f64 = 36.0;

    let selected_offset = move || match role.get() {
        AuthRole::Student => -SEGMENT,
        AuthRole::Parent => 0.0,
        AuthRole::Teacher => SEGMENT,
    };

    let indicator = spacer()
        .frame(SEGMENT - 6.0, PILL_HEIGHT)
        .background(move || {
            accent
        })
        .corner_radius(18.0)
        .translation(selected_offset, 0.0)
        .animation(AnimSpec::ease_out(220));

    let option = |selected: AuthRole, title: String| {
        // These are gesture-backed segments rather than native buttons so the
        // welcome action remains the first native button in the tree (the
        // keyboard/layout contract relies on that ordering).  The whole fixed
        // segment is tappable, including its empty padding.
        let is_selected = move || role.get() == selected;
        label(title)
            .font(Font::Subheadline)
            .bold()
            .color(move || {
                if is_selected() {
                    Color::hex(0xFFFFFF)
                } else if auth_dark_theme() {
                    Color::rgba(1.0, 1.0, 1.0, 0.72)
                } else {
                    Color::rgba(0.0, 0.0, 0.0, 0.62)
                }
            })
            .align(TextAlign::Center)
            .on_tap(move || {
                crate::app::preferences::haptics::tick();
                role.set(selected);
                if selected == AuthRole::Teacher {
                    let state = AppState::ambient();
                    crate::components::notice::presenter(state).show(
                        crate::components::notice::Notice::info(
                            res::str::auth_role_teacher().format(),
                            res::str::auth_teacher_development().format(),
                        ),
                    );
                }
            })
            .frame(SEGMENT, PILL_HEIGHT)
    };

    zstack((
        indicator,
        row((
            option(AuthRole::Student, res::str::auth_role_student().format()),
            option(AuthRole::Parent, res::str::auth_role_parent().format()),
            option(AuthRole::Teacher, res::str::auth_role_teacher().format()),
        ))
        .spacing(0.0),
    ))
    .frame(SEGMENT * 3.0, TRACK_HEIGHT)
    .padding(Insets { top: 4.0, leading: 4.0, bottom: 4.0, trailing: 4.0 })
    .background(move || {
        if auth_dark_theme() {
            Color::rgba(1.0, 1.0, 1.0, 0.08)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.055)
        }
    })
    .corner_radius(16.0)
}

pub(super) fn native_auth_input(
    field: impl Decorate,
    configure: impl FnOnce(day::RNode) + 'static,
) -> impl Piece {
    field.tweak(configure).grow(Dimension::Width)
}

pub(super) fn auth_keyboard_dock(action: impl Piece) -> impl Piece {
    let dock = column((action,)).spacing(0.0);
    #[cfg(feature = "uikit")]
    let dock = {
        use day_uikit::UiKitExt;
        dock.uikit(|view, _, _| crate::ios::keyboard::register_follower_view(view))
    };
    dock.grow(Dimension::Width)
}

pub(super) fn animated_focus_tint(
    focused: Signal<bool>,
    accent: Signal<u32>,
) -> day::tween::Tweened<Color> {
    let target = move || {
        Color::hex(if focused.get() {
            accent.get()
        } else {
            0x8E8E93
        })
    };
    let tint = day::tween::Tweened::new(target());
    let animated = tint.clone();
    day::reactive::watch(target, move |color, _| {
        animated.animate_to(*color, AnimSpec::ease_out(200));
    });
    let cleanup = tint.clone();
    Scope::child().on_cleanup(move || cleanup.set(cleanup.get_untracked()));
    tint
}

pub(super) fn animated_visibility(visible: Signal<bool>) -> day::tween::Tweened<f64> {
    let opacity = day::tween::Tweened::new(if visible.get() { 1.0 } else { 0.0 });
    let animated = opacity.clone();
    day::reactive::watch(
        move || visible.get(),
        move |visible, _| {
            animated.animate_to(if *visible { 1.0 } else { 0.0 }, AnimSpec::ease_out(200));
        },
    );
    let cleanup = opacity.clone();
    Scope::child().on_cleanup(move || cleanup.set(cleanup.get_untracked()));
    opacity
}
