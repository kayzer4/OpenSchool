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
        Section::Teachers => res::str::teachers_title().format(),
        Section::Settings => res::str::settings_title().format(),
        Section::Login => res::str::auth_username_title().format(),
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
