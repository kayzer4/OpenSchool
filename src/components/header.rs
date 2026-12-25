use crate::app::{AppState, Section};
use crate::res;
use day::prelude::*;

pub fn page<R: Route, M>(
    title: impl IntoText<M>,
    path: Signal<Vec<R>>,
    content: impl Piece,
) -> NavStack<Signal<Vec<R>>, R> {
    nav_stack(path, content).title(title)
}

pub fn section_title(section: Section) -> String {
    // Make native navigation titles depend on the framework locale signal;
    // otherwise UIKit keeps the first localized string it received.
    let _locale = day::locale().get();
    match section {
        Section::Diary => res::str::diary_title().format(),
        Section::Schedule => res::str::schedule_title().format(),
        Section::Subjects => res::str::subjects_title().format(),
        Section::Teachers => res::str::teachers_title().format(),
        Section::Settings => settings_title(),
        Section::Login => res::str::auth_username_title().format(),
    }
}

/// Settings is hosted inside Day's native tab/navigation shell. Resolve its
/// title explicitly from the active locale so the shell never keeps Day's
/// initial `TextSource` snapshot after a runtime language switch.
pub fn settings_title() -> String {
    let locale = day::locale().get();
    if locale.to_ascii_lowercase().starts_with("ru") {
        "Настройки".to_owned()
    } else if locale.to_ascii_lowercase().starts_with("be") {
        "Налады".to_owned()
    } else {
        "Settings".to_owned()
    }
}

pub fn toolbar(state: AppState) -> Vec<ToolbarEntry> {
    if state.pin_setup_active.get() {
        vec![
            toolbar_button(day::id!(pin_setup_back), res::str::pin_back())
                .icon(Symbol::Back)
                .placement(ToolbarPlacement::Navigation)
                .action(move || {
                    crate::app::preferences::haptics::tick();
                    crate::pages::pin::close_setup(state);
                }),
        ]
    } else if state.pin_lock_active.get() {
        Vec::new()
    } else if state.current_section.get() == Section::Settings {
        // Settings owns its own grouped navigation surface; the connection
        // status action would otherwise float above the settings title.
        Vec::new()
    } else if state.is_authenticated.get() {
        super::connection_status::toolbar(state)
    } else {
        crate::pages::login::auth_toolbar()
    }
}
