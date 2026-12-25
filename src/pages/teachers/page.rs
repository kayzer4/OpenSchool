use crate::app::AppState;
use crate::components;
use day::prelude::*;
use day::pullrefresh::pull_to_refresh;
use std::collections::BTreeMap;

#[derive(Clone)]
pub(crate) struct TeacherGroup {
    pub(crate) name: String,
    pub(crate) subjects: Vec<String>,
}

pub fn render() -> impl Piece {
    let state = AppState::ambient();
    let refreshing = Signal::new(false);
    let search = Signal::new(String::new());
    components::refresh::finish_when_load_settles(state, refreshing);

    zstack((pull_to_refresh(
        refreshing,
        scroll(column((
            crate::components::child_context::child_switcher(state),
            when(
                move || !state.is_authenticated.get(),
                || column((
                    spacer(),
                    label(move || crate::res::str::teachers_sign_in_required().format())
                        .font(Font::Body)
                        .secondary()
                        .align(TextAlign::Center),
                    spacer(),
                ))
                .grow(Dimension::Both),
            ),
            when(
                move || state.is_authenticated.get() && state.teachers_loading.get(),
                move || {
                    column((
                        spacer(),
                        components::spinner::render(state, 11.0),
                        label(move || crate::res::str::teachers_loading().format())
                            .font(Font::Caption)
                            .secondary(),
                        spacer(),
                    ))
                    .grow(Dimension::Both)
                },
            ),
            when(
                move || state.is_authenticated.get() && !state.teachers_loading.get(),
                move || teachers_list(state, search),
            ),
            spacer().frame(0.0, 16.0),
        ))),
    )
    .on_refresh(move || {
        let state = AppState::ambient();
        components::refresh::reload_diary(state, refreshing);
    })
    .grow(Dimension::Both),))
    .align(Alignment::TopLeading)
    .grow(Dimension::Both)
}

fn groups(state: AppState, query: &str) -> Vec<TeacherGroup> {
    let query = query.trim().to_lowercase();
    let mut grouped = BTreeMap::<String, Vec<String>>::new();
    for entry in state.subjects_teachers.get() {
        let name = entry.teacher.trim();
        if name.is_empty() {
            continue;
        }
        if !query.is_empty()
            && !name.to_lowercase().contains(&query)
            && !entry.subject_title.to_lowercase().contains(&query)
        {
            continue;
        }
        let subjects = grouped.entry(name.to_owned()).or_default();
        if !entry.subject_title.trim().is_empty()
            && !subjects.iter().any(|subject| subject == &entry.subject_title)
        {
            subjects.push(entry.subject_title.clone());
        }
    }
    grouped
        .into_iter()
        .map(|(name, subjects)| TeacherGroup { name, subjects })
        .collect()
}

fn teachers_list(state: AppState, search: Signal<String>) -> impl Piece {
    let groups_sig = move || groups(state, &search.get());

    column((
        text_field(search)
            .placeholder(move || crate::res::str::teachers_search().format())
            .padding(Insets {
                top: 10.0,
                leading: 16.0,
                bottom: 10.0,
                trailing: 16.0,
            }),
        when(
            move || state.subjects_teachers.get().is_empty(),
            || column((
                spacer().height(40.0),
                label("👨‍🏫").font(Font::System(48.0)).align(TextAlign::Center),
                spacer().height(12.0),
                label(move || crate::res::str::teachers_empty().format())
                    .font(Font::Headline)
                    .align(TextAlign::Center),
                label(move || crate::res::str::teachers_empty_description().format())
                    .font(Font::Subheadline)
                    .secondary()
                    .align(TextAlign::Center)
                    .padding(Insets {
                        top: 4.0,
                        leading: 32.0,
                        bottom: 20.0,
                        trailing: 32.0,
                    }),
            ))
            .grow(Dimension::Both),
        ),
        when(
            move || !state.subjects_teachers.get().is_empty() && groups_sig().is_empty(),
            || column((
                spacer().height(48.0),
                label(move || crate::res::str::teachers_no_matches().format())
                    .font(Font::Headline)
                    .align(TextAlign::Center),
            ))
            .grow(Dimension::Both),
        ),
        when(
            move || !groups_sig().is_empty(),
            move || {
                column((
                    label(move || {
                        format!(
                            "{}: {}",
                            crate::res::str::teachers_count_prefix().format(),
                            groups_sig().len()
                        )
                    })
                    .font(Font::Caption)
                    .secondary()
                    .padding(Insets {
                        top: 8.0,
                        leading: 20.0,
                        bottom: 8.0,
                        trailing: 20.0,
                    }),
                    each(
                        items(groups_sig, |teacher: &TeacherGroup| teacher.name.clone()),
                        move |slot| super::teacher_card::render(state, slot).any(),
                    ),
                    spacer().height(24.0),
                ))
            },
        ),
    ))
    .spacing(0.0)
    .grow(Dimension::Both)
}
