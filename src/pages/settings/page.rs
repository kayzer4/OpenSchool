use crate::app::AppState;
use crate::app::preferences::colors;
use crate::app::preferences::haptics;
use crate::ios::nslog;
use crate::res;
use day::prelude::*;

use super::security;

/// Small coloured glyph tiles keep the new Settings visual language while the
/// actual controls remain inline.  They are deliberately 28pt rather than
/// the large tappable group cards used by the previous navigation root.
pub(super) fn settings_icon(glyph: &'static str, tint: u32) -> impl Piece {
    label(glyph)
        .font(Font::Subheadline)
        .bold()
        .color(Color::WHITE)
        .frame(28.0, 28.0)
        .align(TextAlign::Center)
        .background(Color::hex(tint))
        .corner_radius(7.0)
}

/// One compact native form: every setting is immediately editable.  This is
/// intentionally not a directory of subpages, so changing language, theme or
/// PIN does not require entering and leaving another screen.
pub fn render() -> impl Piece {
    let state = AppState::ambient();
    let pin_enabled = security::pin_enabled(state);

    scroll(
        form((
            when(
                move || state.is_authenticated.get(),
                move || profile_section(state).any(),
            ),
            system_settings().any(),
            appearance_section(state).any(),
            haptics_section(state).any(),
            security::pin_section(state, pin_enabled).any(),
            security::biometric_section(state, pin_enabled).any(),
            dev_settings(state).any(),
            when(
                move || state.is_authenticated.get(),
                move || logout_section(state).any(),
            ),
            spacer().frame(0.0, 12.0).any(),
        ))
        .padding(Insets {
            top: 8.0,
            leading: 0.0,
            bottom: 12.0,
            trailing: 0.0,
        })
        .grow(Dimension::Both),
    )
    .grow(Dimension::Both)
}

fn profile_section(state: AppState) -> impl Piece {
    section((
        label(move || state.full_name.get())
            .font(Font::Headline)
            .align(TextAlign::Center),
        label(move || state.school_name.get())
            .font(Font::Subheadline)
            .secondary()
            .align(TextAlign::Center),
        when(
            move || !state.class_label.get().is_empty(),
            move || {
                label(move || {
                    format!(
                        "{}: {}",
                        res::str::settings_class().format(),
                        state.class_label.get()
                    )
                })
                .font(Font::Caption)
                .secondary()
                .align(TextAlign::Center)
            },
        ),
        crate::components::child_context::child_switcher(state),
    ))
}

fn appearance_section(state: AppState) -> impl Piece {
    let accent = Signal::new(state.accent_color.get());
    day::reactive::watch(
        move || accent.get(),
        move |value, old| {
            if old.is_some() && old != Some(value) {
                accent_commit(state, *value);
            }
        },
    );
    section((row((
        settings_icon("●", colors::PURPLE),
        label(res::str::settings_accent_color()).grow(Dimension::Width),
        picker(
            accent,
            vec![
                (colors::BLUE, res::str::settings_color_blue().format()),
                (colors::GREEN, res::str::settings_color_green().format()),
                (colors::PURPLE, res::str::settings_color_purple().format()),
                (colors::ORANGE, res::str::settings_color_orange().format()),
                (colors::RED, res::str::settings_color_red().format()),
            ],
        ),
    ))
    .align(VAlign::Center)
    .spacing(10.0),))
}

fn accent_apply(state: AppState, hex: u32) {
    colors::set_accent(hex);
    state.accent_color.set(hex);
    colors::apply_platform_tint(hex);
}

fn accent_commit(state: AppState, hex: u32) {
    day::prefs::set("app.accent_color", &hex.to_string());
    accent_apply(state, hex);
    haptics::tick();
}

fn haptics_section(_state: AppState) -> impl Piece {
    let haptics_on = Signal::new(haptics::is_enabled());
    day::reactive::watch(
        move || haptics_on.get(),
        move |val, old| {
            if old.is_some() {
                haptics::set_enabled(*val);
            }
        },
    );

    section((row((
        settings_icon("⌁", colors::ORANGE),
        label(res::str::settings_haptics())
            .font(Font::Body)
            .grow(Dimension::Both),
        toggle(haptics_on),
    ))
    .align(VAlign::Center)
    .spacing(10.0),))
}

pub fn apply_startup() {
    if day::env("DAY_THEME").is_none() {
        let appearance = match day::prefs::get(crate::THEME_KEY).as_deref() {
            Some("dark") => Some(true),
            Some("light") => Some(false),
            _ => None,
        };
        day::set_appearance(appearance);
    }
    if day::env("DAY_LOCALE").is_none()
        && let Some(locale) = day::prefs::get(crate::LOCALE_KEY).filter(|v| !v.is_empty())
    {
        set_locale(&locale);
    }
}

fn system_settings() -> impl Piece {
    let theme = Signal::new(match day::prefs::get(crate::THEME_KEY).as_deref() {
        Some("light") => 1usize,
        Some("dark") => 2,
        _ => 0,
    });
    let language = Signal::new(day::prefs::get(crate::LOCALE_KEY).unwrap_or_default());
    day::reactive::watch(
        move || theme.get(),
        move |value, old| {
            if old.is_none() {
                return;
            }
            match value {
                1 => day::prefs::set(crate::THEME_KEY, "light"),
                2 => day::prefs::set(crate::THEME_KEY, "dark"),
                _ => day::prefs::remove(crate::THEME_KEY),
            };
            day::set_appearance(match value {
                1 => Some(false),
                2 => Some(true),
                _ => None,
            });
        },
    );
    day::reactive::watch(
        move || language.get(),
        move |value, old| {
            if old.is_none() {
                return;
            }
            day::prefs::set(crate::LOCALE_KEY, value);
            let locale = if value.is_empty() {
                crate::app::preferences::locale::system_locale()
            } else {
                value.clone()
            };
            set_locale(&locale);
        },
    );
    let languages = move || {
        let mut options = vec![(String::new(), res::str::auth_theme_system().format())];
        options.extend(
            res::locales::ALL
                .iter()
                .map(|(tag, name)| (tag.to_string(), name.to_string())),
        );
        options
    };
    section((
        row((
            settings_icon("☀", colors::ORANGE),
            label(res::str::auth_appearance()).grow(Dimension::Width),
            picker(theme, move || {
                vec![
                    (0usize, res::str::auth_theme_system().format()),
                    (1, res::str::auth_theme_light().format()),
                    (2, res::str::auth_theme_dark().format()),
                ]
            }),
        ))
        .align(VAlign::Center)
        .spacing(10.0),
        row((
            settings_icon("🌐", colors::BLUE),
            label(res::str::auth_language()).grow(Dimension::Width),
            picker(language, languages),
        ))
        .align(VAlign::Center)
        .spacing(10.0),
    ))
}

/// Desktop system preference commands open the same compact controls as the
/// in-app Settings tab.
pub fn settings_body() -> impl Piece {
    system_settings()
}

fn logout_section(state: AppState) -> impl Piece {
    section((row((
        settings_icon("↪", colors::RED),
        button(res::str::settings_logout())
            .grow(Dimension::Width)
            .action(move || crate::pages::login::auth::logout(state)),
    ))
    .align(VAlign::Center)
    .spacing(10.0),))
}

#[cfg(debug_assertions)]
fn dev_settings(state: AppState) -> impl Piece {
    let copy_msg = Signal::new(String::new());
    let log_count = Signal::new(nslog::get_logs().lines().count());

    column((
        section((
            label(res::str::settings_dev_tools())
                .font(Font::Headline)
                .color(colors::WARNING),
            label(move || format!("{}: v0.1.0 (debug)", res::str::settings_version().format())),
            button(res::str::settings_refresh_token()).action(move || {
                nslog::nslog("[Dev] Manual token refresh...");
                let count_setter = log_count.setter();
                crate::app::data::worker::spawn("settings-token-refresh", move || {
                    let msg: String = match crate::pages::login::auth::try_refresh_token() {
                        Some(_) => "Refresh OK".into(),
                        None => "Refresh FAILED".into(),
                    };
                    nslog::nslog(&format!("[Dev] {msg}"));
                    count_setter.set(nslog::get_logs().lines().count());
                });
            }),
            button(res::str::settings_clear_cache()).action(move || {
                crate::app::data::cache::clear();
                nslog::nslog("[Dev] Cache cleared");
                log_count.set(nslog::get_logs().lines().count());
            }),
            button(res::str::settings_reload_data()).action(move || {
                nslog::nslog("[Dev] Reloading data...");
                crate::pages::diary::data::load_all(state);
                log_count.set(nslog::get_logs().lines().count());
            }),
        ))
        .title(res::str::settings_dev_tools()),
        section((
            label(res::str::settings_app_logs())
                .font(Font::Headline)
                .color(colors::INFO),
            row((
                button(res::str::settings_copy_logs()).action(move || {
                    let txt = nslog::get_logs();
                    let lines = txt.lines().count();
                    day_part_clipboard::set_text(&txt);
                    crate::app::preferences::haptics::tick();
                    copy_msg.set(format!(
                        "✓ {} ({lines})",
                        res::str::settings_logs_copied().format()
                    ));
                }),
                button(res::str::settings_clear()).action(move || {
                    nslog::clear_logs();
                    copy_msg.set(res::str::settings_logs_cleared().format());
                    log_count.set(0);
                }),
            ))
            .spacing(8.0),
            when(
                move || !copy_msg.get().is_empty(),
                move || {
                    label(move || copy_msg.get())
                        .font(Font::Subheadline)
                        .color(colors::SUCCESS)
                },
            ),
            label(move || {
                format!(
                    "{}: {}",
                    res::str::settings_log_entries().format(),
                    log_count.get()
                )
            })
            .font(Font::Caption)
            .color(colors::SECONDARY),
        ))
        .title(res::str::settings_logs()),
    ))
    .spacing(16.0)
}

#[cfg(not(debug_assertions))]
fn dev_settings(_state: AppState) -> impl Piece {
    column((section((
        label(res::str::settings_about()).font(Font::Headline),
        label(move || format!("{}: v0.1.0", res::str::settings_version().format())),
    ))
    .title(res::str::settings_information()),))
    .spacing(16.0)
}
