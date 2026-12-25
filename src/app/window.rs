use crate::app::log_bridge;
use crate::app::preferences::locale;
use crate::app::AppState;
use crate::ios::nslog;
use crate::res;
use day::prelude::*;

pub fn window() -> day::WindowOptions {
    day_part_local_notify::prepare_delivery();
    log_bridge::install();
    day::WindowOptions {
        locales: Some((res::locales::DEFAULT, res::locales::CATALOG)),
        title_fn: Some(|| res::str::app_title().format()),
        size: day::prelude::Size::new(400.0, 720.0),
        min_size: Some(day::prelude::Size::new(320.0, 480.0)),
        ..Default::default()
    }
}

pub fn root() -> impl Piece {
    configure_development_vector_root();
    log_bridge::install();
    nslog::nslog("[init] OpenSchool App starting");
    locale::remember_startup_locale();
    let has_locale = day::prefs::get("app.locale")
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    if !has_locale {
        let sys = locale::system_locale();
        day::prefs::set("app.locale", &sys);
        nslog::nslog(&format!("[init] First launch — system locale: {sys}"));
    }
    crate::pages::settings::apply_startup();
    crate::pages::settings::install_preferences();
    crate::app::preferences::colors::init_accent();
    crate::app::preferences::colors::apply_platform_tint(
        crate::app::preferences::colors::accent_hex(),
    );
    #[cfg(feature = "uikit")]
    crate::ios::ios_nav::ios_impl::install_auth_menu_icons();
    #[cfg(feature = "uikit")]
    crate::ios::nav_scroll_edge::install_diary_navigation_hook();
    #[cfg(feature = "uikit")]
    crate::ios::modal::install_presentation_hook();
    crate::ios::keyboard::init();
    crate::ios::layout_diag::init();
    window_shell(true)
}

/// `day launch` stages SVGs beside the executable.  A plain `cargo run` (and
/// consequently `cargo watch`) intentionally does not package resources, so
/// GTK's tab switcher otherwise receives no icon at all during local work.
/// Keep this development-only fallback out of packaged builds.
#[cfg(all(not(feature = "uikit"), debug_assertions))]
fn configure_development_vector_root() {
    if std::env::var_os("DAY_VECTOR_SVG_ROOT").is_some() {
        return;
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resource/vectors");
    if path.is_dir() {
        // Called at application startup before the app starts its worker
        // threads; this is the one safe point to establish the process-wide
        // resource lookup used by the GTK toolkit.
        unsafe { std::env::set_var("DAY_VECTOR_SVG_ROOT", path) };
    }
}

#[cfg(not(all(not(feature = "uikit"), debug_assertions)))]
fn configure_development_vector_root() {}

/// Starts the services that require a live authenticated session.
///
/// `watch` deliberately skips its initial value, so this helper is used both
/// for an already-restored session during startup and for a later successful
/// sign-in. Keeping the sequence in one place prevents those paths drifting.
fn start_authenticated_session(state: AppState) {
    crate::pages::login::auth::start_background_refresh();
    crate::pages::diary::grade_checker::start_grade_checker();
    crate::pages::diary::data::load_all(state);
}

fn window_shell(primary: bool) -> impl Piece {
    AppState::scoped(move |state| {
        state.register_main();
        day::window_title(move || res::str::app_title().format());

        #[cfg(feature = "uikit")]
        crate::ios::pin::install_lifecycle_observers();

        day::reactive::watch(
            move || state.is_authenticated.get(),
            move |&auth, old| {
                if auth && old != Some(&true) {
                    nslog::nslog("[App] is_authenticated changed true, triggering load_all");
                    start_authenticated_session(state);
                }
            },
        );

        if state.is_authenticated.get() {
            start_authenticated_session(state);
        }

        day::reactive::watch(
            move || state.biometric_ok.get(),
            move |&ok, old| {
                if ok && old != Some(&true) {
                    nslog::nslog("[App] biometric_ok became true, setting is_authenticated");
                    state.pin_lock_active.set(false);
                    state.is_authenticated.set(true);
                }
            },
        );

        day::reactive::watch(
            move || state.settings_tab.get(),
            move |&t, old| {
                if old.is_some() && old != Some(&t) {
                    crate::app::preferences::haptics::tick();
                }
            },
        );

        day::reactive::watch(
            move || state.pin_lock_active.get(),
            move |&locked, old| {
                if locked
                    && old == Some(&false)
                    && crate::pages::pin::biometric::is_available()
                    && crate::pages::pin::biometric::is_enabled()
                {
                    crate::pages::pin::biometric::authenticate_async(state);
                }
            },
        );

        {
            use crate::app::preferences::haptics;
            day::reactive::watch(
                move || state.current_section.get(),
                move |sec, old| {
                    if old.is_some() && old != Some(sec) {
                        haptics::tick();
                    }
                },
            );
            day::reactive::watch(day::dark_mode, move |&_, old| {
                if old.is_some() {
                    haptics::tick();
                }
            });
            day::reactive::watch(
                move || day::locale().get(),
                move |tag, old| {
                    if old.is_some() && old != Some(tag) {
                        haptics::tick();
                        // The native tab navigator snapshots its title when it
                        // is mounted. Rebuild it so the visible Settings tab
                        // title is created from the new locale.
                        state.tabs_revision.update(|revision| *revision += 1);
                        crate::app::preferences::colors::apply_platform_tint(
                            crate::app::preferences::colors::accent_hex(),
                        );
                        #[cfg(feature = "uikit")]
                        {
                            crate::ios::ios_nav::ios_impl::refresh_settings_navigation();
                            day::reactive::on_main_delayed(120, || {
                                crate::ios::ios_nav::ios_impl::refresh_settings_navigation();
                            });
                            day::reactive::on_main_delayed(500, || {
                                crate::ios::ios_nav::ios_impl::refresh_settings_navigation();
                            });
                        }
                    }
                },
            );
        }

        if !state.is_authenticated.get()
            && crate::app::data::credentials::load("auth.token").is_some()
            && crate::pages::pin::biometric::is_available()
            && crate::pages::pin::biometric::is_enabled()
        {
            nslog::nslog("[App] Biometric lock: prompting Face ID on startup");
            crate::pages::pin::biometric::authenticate_async(state);
        }

        #[cfg(feature = "uikit")]
        {
            day::reactive::on_main_delayed(200, move || {
                crate::app::preferences::colors::apply_platform_tint(
                    crate::app::preferences::colors::accent_hex(),
                );
            });
            day::reactive::on_main_delayed(800, move || {
                crate::app::preferences::colors::apply_platform_tint(
                    crate::app::preferences::colors::accent_hex(),
                );
            });
        }

        build_nav(primary)
    })
}

fn build_nav(primary: bool) -> impl Piece {
    let state = AppState::ambient();

    crate::components::error_handler::bind(state);

    zstack((
        nav_body(state, primary),
        crate::pages::diary::grade_peek::modal(state),
        crate::pages::diary::lesson_peek::modal(state),
        crate::components::bottom_sheet::network_error_sheet(state),
        crate::components::notice::modal(state),
    ))
    .grow(Dimension::Both)
    .toolbar(move || crate::components::header::toolbar(state))
}

fn nav_body(state: AppState, primary: bool) -> impl Piece {
    #[derive(Clone, PartialEq)]
    enum Screen {
        Unlock,
        PinSetup,
        Tabs,
        Login,
    }

    switch(
        move || {
            if state.pin_lock_active.get() {
                Screen::Unlock
            } else if state.pin_setup_active.get() {
                Screen::PinSetup
            } else if state.is_authenticated.get() {
                Screen::Tabs
            } else {
                Screen::Login
            }
        },
        move |screen| match screen {
            Screen::Unlock => crate::pages::pin::render_unlock(state).any(),
            Screen::PinSetup => {
                let path = Signal::new(Vec::<String>::new());
                crate::components::header::page(
                    crate::res::str::pin_setup(),
                    path,
                    crate::pages::pin::render_setup(state),
                )
                .any()
            }
            Screen::Tabs => render_nav_content(state, primary).any(),
            Screen::Login => crate::pages::login::render().any(),
        },
    )
    .grow(Dimension::Both)
    .background(move || {
        if day::dark_mode() {
            Color::hex(0x000000)
        } else {
            Color::hex(0xFFFFFF)
        }
    })
}

fn diary_tab() -> impl Piece {
    let path = Signal::new(Vec::<String>::new());
    crate::components::header::page(res::str::diary_title(), path, crate::pages::diary::render())
}

fn schedule_tab() -> impl Piece {
    let path = Signal::new(Vec::<String>::new());
    crate::components::header::page(
        res::str::schedule_title(),
        path,
        crate::pages::schedule::render(),
    )
}

fn subjects_tab() -> impl Piece {
    let path = Signal::new(Vec::<String>::new());
    crate::components::header::page(
        res::str::subjects_title(),
        path,
        crate::pages::subjects::render(),
    )
}

fn teachers_tab() -> impl Piece {
    let path = Signal::new(Vec::<String>::new());
    crate::components::header::page(
        res::str::teachers_title(),
        path,
        crate::pages::teachers::render(),
    )
}

fn render_nav_content(state: AppState, primary: bool) -> impl Piece {
    let section = state.current_section;
    let tabs_revision = state.tabs_revision;
    crate::app::preferences::colors::apply_platform_tint(state.accent_color.get());

    let sel = nav(section)
        .style(day::prelude::NavStyle::Tabs)
        .items(
            item(crate::Section::Diary, res::str::nav_diary())
                .icon(res::vectors::tab_diary)
                .page(diary_tab),
        )
        .items(
            item(crate::Section::Schedule, res::str::nav_schedule())
                .icon(res::vectors::tab_schedule)
                .page(schedule_tab),
        )
        .items(
            item(crate::Section::Subjects, res::str::nav_subjects())
                .icon(res::vectors::tab_navigate)
                .page(subjects_tab),
        )
        .items(
            item(crate::Section::Teachers, res::str::nav_teachers())
                .icon(res::vectors::tab_teachers)
                .page(teachers_tab),
        )
        .items(
            item(
                crate::Section::Settings,
                crate::components::header::settings_title,
            )
            .icon(res::vectors::tab_settings)
            .page(crate::pages::settings::render),
        );

    if primary {
        sel.title(move || crate::components::header::section_title(section.get()))
            .id_of(move || {
                let revision = tabs_revision.get();
                let locale = day::locale().get();
                day::id!(nav, format!("{revision}:{locale}"))
            })
            .background(Color::rgba(0.0, 0.0, 0.0, 0.0))
            .any()
    } else {
        sel.local()
            .title(move || crate::components::header::section_title(section.get()))
            .id_of(move || {
                let revision = tabs_revision.get();
                let locale = day::locale().get();
                day::id!(nav, format!("{revision}:{locale}"))
            })
            .background(Color::rgba(0.0, 0.0, 0.0, 0.0))
            .any()
    }
}

#[cfg(all(test, feature = "mock"))]
mod tests {
    use super::*;
    use day_spec::props::NavPresentation;

    #[test]
    fn authentication_replaces_login_and_pin_trees_with_diary_tabs() {
        day_core::uninstall_tree();
        let (mock, probe) = day_mock::MockToolkit::new();
        day_core::launch_with(mock, day_spec::WindowOptions::default(), || {
            AppState::scoped(|state| {
                state.is_authenticated.set(false);
                state.pin_lock_active.set(false);
                nav_body(state, true)
            })
            .any()
        });
        let state = AppState::get_main().unwrap();
        let press = |title: String| {
            let (_, button) = probe
                .find_by_kind(day_spec::kinds::BUTTON)
                .into_iter()
                .find(|(_, widget)| widget.text == title)
                .expect("authentication action");
            probe.emit(day_spec::NodeId(button.node), day_spec::Event::Pressed);
            day::reactive::flush_sync();
        };
        press(res::str::auth_start().format());
        let (_, username) = probe
            .find_by_kind(day_spec::kinds::TEXT_FIELD)
            .into_iter()
            .find(|(_, widget)| {
                widget
                    .input_traits
                    .as_ref()
                    .is_some_and(|traits| traits.purpose == InputPurpose::Username)
            })
            .unwrap();
        probe.emit(
            day_spec::NodeId(username.node),
            day_spec::Event::TextChanged("fixture".into()),
        );
        day::reactive::flush_sync();
        press(res::str::auth_continue().format());
        assert!(probe
            .find_by_kind(day_spec::kinds::TEXT_FIELD)
            .iter()
            .any(|(_, widget)| widget
                .input_traits
                .as_ref()
                .is_some_and(|traits| traits.purpose == InputPurpose::Password)));
        let login_hosts: Vec<_> = probe
            .find_by_kind(day_spec::kinds::NAV)
            .into_iter()
            .map(|(handle, _)| handle)
            .collect();
        assert!(!login_hosts.is_empty());

        state.current_section.set(crate::Section::Diary);
        state.is_authenticated.set(true);
        day::reactive::flush_sync();
        let tabs = probe
            .find_by_kind(day_spec::kinds::NAV)
            .into_iter()
            .filter(|(_, w)| w.presentation == Some(NavPresentation::Tabs))
            .collect::<Vec<_>>();
        assert_eq!(
            tabs.len(),
            1,
            "login must mount the tab controller without restarting"
        );
        assert_eq!(tabs[0].1.selected_page, Some(0), "Diary must be selected");
        for handle in login_hosts {
            assert!(
                !probe.state.borrow().widgets.contains_key(&handle.0),
                "outgoing login controllers must be removed"
            );
        }

        state.pin_lock_active.set(true);
        day::reactive::flush_sync();
        assert!(!probe.state.borrow().widgets.contains_key(&tabs[0].0 .0));
        state.pin_lock_active.set(false);
        day::reactive::flush_sync();
        assert_eq!(
            probe
                .find_by_kind(day_spec::kinds::NAV)
                .iter()
                .filter(|(_, w)| w.presentation == Some(NavPresentation::Tabs))
                .count(),
            1
        );

        state.is_authenticated.set(false);
        day::reactive::flush_sync();
        assert!(probe
            .find_by_kind(day_spec::kinds::NAV)
            .iter()
            .all(|(_, w)| w.presentation != Some(NavPresentation::Tabs)));
        assert!(!probe.find_by_kind(day_spec::kinds::NAV).is_empty());
        day_core::uninstall_tree();
    }
}
