use crate::app::AppState;
use crate::app::preferences::colors;
use crate::app::preferences::haptics;
use crate::ios::nslog;
use crate::res;
use day::prelude::*;

use super::security;

pub(super) fn settings_icon(icon: VectorName) -> impl Piece {
    vector(icon)
        .tint(Color::WHITE)
        .frame(16.0, 16.0)
        .padding(4.0)
        .background(move || {
            AppState::get_main()
                .map(|state| Color::hex(state.accent_color.get()))
                .unwrap_or_else(colors::primary)
        })
        .corner_radius(6.0)
}

/// Settings follows the familiar Telegram model: the root is a concise list
/// of topics, while controls live one level deeper on their own native pages.
/// This keeps compact summary cards free of embedded UIKit picker chrome.
pub fn install_preferences() -> day_piece_settings::Prefs {
    thread_local! {
        static INSTALLED: std::cell::RefCell<Option<day_piece_settings::Prefs>> = const { std::cell::RefCell::new(None) };
    }
    INSTALLED.with(|installed| {
        if installed.borrow().is_none() {
        use day_piece_settings::{Group, Preferences, Section, rows};

        let prefs = Preferences::new()
            .title(crate::components::header::settings_title)
            .group(
                Group::new("inline", crate::components::header::settings_title)
                    .section(
                        Section::new()
                            .row(rows::custom(|| {
                                AppState::get_main().map_or_else(
                                    || spacer().height(0.0).any(),
                                    |state| profile_header(state).any(),
                                )
                            })),
                    )
                    .section(
                        Section::new()
                            .title(res::str::settings_general())
                            .row(rows::custom(|| theme_detail_row().any()))
                            .row(rows::custom(|| {
                                AppState::get_main().map_or_else(
                                    || spacer().height(0.0).any(),
                                    |state| accent_detail_row(state).any(),
                                )
                            }))
                            .row(rows::custom(|| language_detail_row().any()))
                            .row(rows::custom(|| inline_haptics_row().any())),
                    )
                    .section(
                        Section::new().title(res::str::settings_security())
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
            *installed.borrow_mut() = Some(prefs);
        }
        installed.borrow().as_ref().expect("settings installed").clone()
    })
}

pub fn render() -> AnyPiece {
    let prefs = install_preferences();
    // The settings package snapshots its navigation title when the page is
    // mounted. Key it by the framework locale so UIKit receives a new native
    // title immediately after changing the app language.
    let page = prefs
        .page()
        .id_of(move || day::id!(settings_locale, day::locale().get()));
    #[cfg(feature = "uikit")]
    {
        use day_uikit::UiKitExt;
        page.uikit(|view, _, _| {
            crate::ios::ios_nav::ios_impl::bind_settings_page_title(view, || {
                crate::components::header::settings_title()
            })
        })
        .any()
    }
    #[cfg(not(feature = "uikit"))]
    {
        page.any()
    }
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

fn accent_detail_row(state: AppState) -> impl Piece {
    let values = [colors::BLUE, colors::GREEN, colors::PURPLE, colors::ORANGE, colors::RED];
    let selected = Signal::new(
        values
            .iter()
            .position(|hex| *hex == state.accent_color.get())
            .unwrap_or(0),
    );
    let commit_values = values.clone();
    day::reactive::watch(
        move || selected.get(),
        move |index, old| {
            if old.is_some() {
                accent_commit(state, commit_values[*index]);
            }
        },
    );
    detail_choice_row(
        res::vectors::palette,
        res::str::settings_accent_color(),
        selected,
        || vec![
            res::str::settings_color_blue().format(),
            res::str::settings_color_green().format(),
            res::str::settings_color_purple().format(),
            res::str::settings_color_orange().format(),
            res::str::settings_color_red().format(),
        ],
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
        settings_icon(res::vectors::vibration),
        label(res::str::settings_haptics())
            .font(Font::Body)
            .grow(Dimension::Both),
        toggle(haptics_on),
    ))
    .align(VAlign::Center)
    .spacing(10.0)
    .any()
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

fn theme_detail_row() -> impl Piece {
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
    detail_choice_row(
        res::vectors::sun,
        res::str::auth_appearance(),
        theme,
        || vec![
            res::str::auth_theme_system().format(),
            res::str::auth_theme_light().format(),
            res::str::auth_theme_dark().format(),
        ],
    )
}

fn language_detail_row() -> impl Piece {
    let values = res::locales::ALL
        .iter()
        .map(|(tag, _)| tag.to_string())
        .collect::<Vec<_>>();
    let mut tags = vec![String::new()];
    tags.extend(values);
    let stored = day::prefs::get(crate::LOCALE_KEY).unwrap_or_default();
    let language = Signal::new(
        tags
            .iter()
            .position(|tag| *tag == stored)
            .unwrap_or(0),
    );
    let locale_values = tags.clone();
    day::reactive::watch(
        move || language.get(),
        move |index, old| {
            if old.is_none() {
                return;
            }
            let value = &locale_values[*index];
            day::prefs::set(crate::LOCALE_KEY, value);
            let locale = if value.is_empty() {
                crate::app::preferences::locale::system_locale()
            } else {
                value.clone()
            };
            set_locale(&locale);
            crate::app::preferences::colors::reapply_saved_appearance();
        },
    );
    detail_choice_row(
        res::vectors::globe,
        res::str::auth_language(),
        language,
        || {
            // The system-language choice is labelled in the device language,
            // so changing the in-app language does not relabel this option.
            let system_tag = crate::app::preferences::locale::system_locale();
            let system_label = if system_tag.to_ascii_lowercase().starts_with("ru") {
                "Системный язык"
            } else if system_tag.to_ascii_lowercase().starts_with("be") {
                "Сістэмная мова"
            } else {
                "System language"
            };
            let mut options = vec![system_label.to_owned()];
            options.extend(
                res::locales::ALL
                    .iter()
                    .map(|(_, name)| name.to_string()),
            );
            options
        },
    )
}

/// Controls are deliberately shown only on the detail page. The root list
/// stays a clean, tappable topic list with system chevrons supplied by
/// `day-piece-settings`.
fn detail_choice_row<M, O>(
    icon: VectorName,
    title: impl IntoText<M>,
    selected: Signal<usize>,
    options: O,
) -> AnyPiece
where
    O: Fn() -> Vec<String> + 'static,
{
    row((
        settings_icon(icon),
        label(title).grow(Dimension::Width),
        picker(selected, move || options().into_iter().enumerate().collect::<Vec<_>>()),
    ))
    .align(VAlign::Center)
    .spacing(10.0)
    .any()
}

fn profile_header(state: AppState) -> impl Piece {
    row((
        crate::components::avatar::render(state, 52.0),
        column((
            label(move || state.full_name.get())
                .font(Font::Headline)
                .align(TextAlign::Leading),
            label(move || {
                let class = state.class_label.get();
                let school = state.school_name.get();
                [class, school]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .font(Font::Subheadline)
            .secondary()
            .align(TextAlign::Leading),
        ))
        .spacing(3.0)
        .align(HAlign::Leading)
        .grow(Dimension::Width),
    ))
    .align(VAlign::Center)
    .spacing(12.0)
    .padding(Insets::all(4.0))
    .grow(Dimension::Width)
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
