use crate::app::AppState;
use crate::app::preferences::colors;
use crate::app::preferences::haptics;
use crate::ios::nslog;
use crate::res;
use day::prelude::*;

use super::security;

/// Small coloured glyph tiles use the same vocabulary as the native Showcase
/// root rows, but the controls live in the rows rather than behind a chevron.
pub(super) fn settings_icon(icon: VectorName, tint: u32) -> impl Piece {
    vector(icon)
        .tint(Color::WHITE)
        .frame(18.0, 18.0)
        .padding(5.0)
        .background(Color::hex(tint))
        .corner_radius(7.0)
}

/// Install one Settings group. Day's UIKit settings backend recognizes one
/// group as an inline `UITableViewStyleInsetGrouped` page: it retains build
/// 147's rounded native cards and icons, but has no group chevrons or pushes.
pub fn install_preferences() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        use day_piece_settings::{Group, Preferences, Section, rows};

        Preferences::new()
            .title(res::str::settings_title().format())
            .group(
                Group::new("inline", res::str::settings_title().format())
                    .section(
                        Section::new()
                            .title(res::str::settings_general().format())
                            .row(rows::custom(|| inline_theme_row().any()))
                            .row(rows::custom(|| inline_language_row().any()))
                            .row(rows::custom(|| {
                                AppState::get_main().map_or_else(
                                    || spacer().height(0.0).any(),
                                    |state| inline_accent_row(state).any(),
                                )
                            })),
                    )
                    .section(
                        Section::new()
                            .title(res::str::settings_security_feedback().format())
                            .row(rows::custom(|| inline_haptics_row().any()))
                            .row(rows::custom(|| {
                                AppState::get_main().map_or_else(
                                    || spacer().height(0.0).any(),
                                    |state| security::inline_pin_row(state).any(),
                                )
                            }))
                            .row(rows::custom(|| {
                                AppState::get_main().map_or_else(
                                    || spacer().height(0.0).any(),
                                    |state| security::inline_biometric_row(state).any(),
                                )
                            })),
                    )
                    .section(Section::new().row(
                        rows::action(res::str::settings_logout(), || {
                            AppState::get_main()
                                .map(|state| crate::pages::login::auth::logout(state));
                        })
                        .destructive(),
                    )),
            )
            .install();
    });
}

pub fn render() -> AnyPiece {
    install_preferences();
    day_piece_settings::page()
}

#[allow(dead_code)]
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

fn inline_accent_row(state: AppState) -> impl Piece {
    let values = [
        (colors::BLUE, res::str::settings_color_blue().format()),
        (colors::GREEN, res::str::settings_color_green().format()),
        (colors::PURPLE, res::str::settings_color_purple().format()),
        (colors::ORANGE, res::str::settings_color_orange().format()),
        (colors::RED, res::str::settings_color_red().format()),
    ];
    let selected = Signal::new(
        values
            .iter()
            .position(|(hex, _)| *hex == state.accent_color.get())
            .unwrap_or(0),
    );
    let commit_values = values.clone();
    day::reactive::watch(
        move || selected.get(),
        move |index, old| {
            if old.is_some() {
                accent_commit(state, commit_values[*index].0);
            }
        },
    );
    choice_row(
        res::vectors::palette,
        colors::PURPLE,
        res::str::settings_accent_color(),
        selected,
        values.into_iter().map(|(_, title)| title).collect(),
    )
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

fn inline_haptics_row() -> impl Piece {
    let haptics_on = Signal::new(haptics::is_enabled());
    day::reactive::watch(
        move || haptics_on.get(),
        move |val, old| {
            if old.is_some() {
                haptics::set_enabled(*val);
            }
        },
    );

    row((
        settings_icon(res::vectors::vibration, colors::ORANGE),
        label(res::str::settings_haptics())
            .font(Font::Body)
            .grow(Dimension::Both),
        toggle(haptics_on),
    ))
    .align(VAlign::Center)
    .spacing(10.0)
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

fn inline_theme_row() -> impl Piece {
    let theme = Signal::new(match day::prefs::get(crate::THEME_KEY).as_deref() {
        Some("light") => 1usize,
        Some("dark") => 2,
        _ => 0,
    });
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
    choice_row(
        res::vectors::sun,
        colors::ORANGE,
        res::str::auth_appearance(),
        theme,
        vec![
            res::str::auth_theme_system().format(),
            res::str::auth_theme_light().format(),
            res::str::auth_theme_dark().format(),
        ],
    )
}

fn inline_language_row() -> impl Piece {
    let mut values = vec![(String::new(), res::str::auth_theme_system().format())];
    values.extend(
        res::locales::ALL
            .iter()
            .map(|(tag, name)| (tag.to_string(), name.to_string())),
    );
    let stored = day::prefs::get(crate::LOCALE_KEY).unwrap_or_default();
    let language = Signal::new(
        values
            .iter()
            .position(|(tag, _)| *tag == stored)
            .unwrap_or(0),
    );
    let locale_values = values.clone();
    day::reactive::watch(
        move || language.get(),
        move |index, old| {
            if old.is_none() {
                return;
            }
            let value = &locale_values[*index].0;
            day::prefs::set(crate::LOCALE_KEY, value);
            let locale = if value.is_empty() {
                crate::app::preferences::locale::system_locale()
            } else {
                value.clone()
            };
            set_locale(&locale);
        },
    );
    choice_row(
        res::vectors::globe,
        colors::BLUE,
        res::str::auth_language(),
        language,
        values.into_iter().map(|(_, name)| name).collect(),
    )
}

/// A choice reads like a compact Telegram setting: the whole row is one
/// touch target, the selected value is quiet, and the trailing chevron explains
/// that it opens a native menu rather than a separate settings page.
fn choice_row<M>(
    icon: VectorName,
    tint: u32,
    title: impl IntoText<M>,
    selected: Signal<usize>,
    options: Vec<String>,
) -> AnyPiece {
    let display_options = options.clone();
    let content = row((
        settings_icon(icon, tint),
        label(title).grow(Dimension::Width),
        label(move || {
            display_options
                .get(selected.get())
                .cloned()
                .unwrap_or_default()
        })
        .font(Font::Body)
        .secondary(),
        // A static glyph rather than a disabled UIButton: a disabled native
        // button reserves a full control-height and makes grouped rows tall.
        label("›").font(Font::Body).secondary(),
    ))
    .align(VAlign::Center)
    .spacing(8.0)
    .grow(Dimension::Width);

    #[cfg(feature = "uikit")]
    {
        use day_uikit::UiKitExt;
        use objc2_ui_kit::{UIButton, UIColor, UIControlState};

        // Keep the actual Day picker as the top managed child. Unlike a
        // manually-added UIKit overlay it participates in the settings
        // table's responder chain, so the native menu reliably opens from
        // any point in the row. Its title is transparent; our row owns the
        // visible value and chevron.
        content
            .overlay(
                picker(selected, options.into_iter().enumerate().collect::<Vec<_>>())
                    .grow(Dimension::Both)
                    .uikit(|view, _class, _mtm| {
                        if let Some(button) = view.downcast_ref::<UIButton>() {
                            button.setTitleColor_forState(
                                Some(&UIColor::clearColor()),
                                UIControlState::Normal,
                            );
                            unsafe { button.setTintColor(Some(&UIColor::clearColor())) };
                        }
                    }),
            )
            .any()
    }
    #[cfg(not(feature = "uikit"))]
    {
        // Desktop keeps a real selector instead of a presentation-only row.
        row((
            content,
            picker(selected, options.into_iter().enumerate().collect::<Vec<_>>()),
        ))
        .grow(Dimension::Width)
        .any()
    }
}

#[cfg(debug_assertions)]
#[allow(dead_code)]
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
#[allow(dead_code)]
fn dev_settings(_state: AppState) -> impl Piece {
    column((section((
        label(res::str::settings_about()).font(Font::Headline),
        label(move || format!("{}: v0.1.0", res::str::settings_version().format())),
    ))
    .title(res::str::settings_information()),))
    .spacing(16.0)
}
