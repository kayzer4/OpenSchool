use crate::app::AppState;
use crate::components;
use openschool_api::entities::*;
use day::prelude::*;
use day::pullrefresh::pull_to_refresh;


pub fn render() -> impl Piece {
    let state = AppState::ambient();
    let refreshing = Signal::new(false);
    let search = Signal::new(String::new());

    let piece = zstack((
        pull_to_refresh(refreshing, scroll(column((

            crate::components::child_context::child_switcher(state),

            when(
                move || !state.is_authenticated.get(),
                || column((
                    spacer(),
                    label(move || crate::res::str::teachers_sign_in_required().format())
                        .font(Font::Body).secondary().align(TextAlign::Center),
                    spacer(),
                )).grow(Dimension::Both),
            ),
            when(
                move || state.is_authenticated.get() && state.teachers_loading.get(),
                move || column((
                    spacer(),
                    components::spinner::render(state, 11.0),
                    label(move || crate::res::str::teachers_loading().format())
                        .font(Font::Caption)
                        .secondary(),
                    spacer(),
                )).grow(Dimension::Both),
            ),
            when(
                move || state.is_authenticated.get() && !state.teachers_loading.get(),
                move || teachers_list(state, search),
            ),
            spacer().frame(0.0, 16.0),
        ))
        .spacing(0.0)
        .grow(Dimension::Both)))
        .on_refresh(move || {
            let state = AppState::ambient();
            let done = refreshing.setter();
            if state.is_authenticated.get() {
                crate::pages::diary::data::load_all(state);
            }
            done.set(false);
        })
        .grow(Dimension::Both),
    ))
    .align(Alignment::TopLeading)
    .grow(Dimension::Both);


    piece
}

fn teachers_list(state: AppState, search: Signal<String>) -> impl Piece {
    let items_sig = move || {
        let query = search.get().trim().to_lowercase();
        let all = state.subjects_teachers.get();
        let mut seen = std::collections::HashSet::new();
        all.into_iter()
            .filter(|s| {
                query.is_empty()
                    || s.subject_title.to_lowercase().contains(&query)
                    || s.teacher.to_lowercase().contains(&query)
                    || s.level_of_study.to_lowercase().contains(&query)
                    || s.group_name
                        .as_deref()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&query)
            })
            .filter(|s| seen.insert(format!("{}:{}", s.subject_title, s.teacher)))
            .collect::<Vec<_>>()
    };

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
                label("👨‍🏫")
                    .font(Font::System(48.0))
                    .align(TextAlign::Center),
                spacer().height(12.0),
                label(move || crate::res::str::teachers_empty().format())
                    .font(Font::Headline)
                    .align(TextAlign::Center),
                label(move || crate::res::str::teachers_empty_description().format())
                    .font(Font::Subheadline)
                    .secondary()
                    .align(TextAlign::Center)
                    .padding(Insets { top: 4.0, leading: 32.0, bottom: 20.0, trailing: 32.0 }),
            ))
            .grow(Dimension::Both),
        ),
        when(
            move || !state.subjects_teachers.get().is_empty() && items_sig().is_empty(),
            || column((
                spacer().height(48.0),
                label(move || crate::res::str::teachers_no_matches().format())
                    .font(Font::Headline)
                    .align(TextAlign::Center),
                spacer().height(8.0),
                label(move || crate::res::str::teachers_try_search().format())
                    .font(Font::Subheadline)
                    .secondary()
                    .align(TextAlign::Center),
            ))
            .grow(Dimension::Both),
        ),

        when(
            move || !items_sig().is_empty(),
            move || {
                column((
                    label(move || {
                        let count = items_sig().len();
                        format!(
                            "{}: {}",
                            crate::res::str::teachers_count_prefix().format(),
                            count
                        )
                    })
                    .font(Font::Caption)
                    .secondary()
                    .padding(Insets { top: 0.0, leading: 20.0, bottom: 8.0, trailing: 20.0 }),

                    each(
                        items(
                            items_sig,
                            |s: &SubjectWithTeacher| format!("{}:{}", s.teacher_id, s.id),
                        ),
                        move |slot| {
                            let key = slot.key();
                            teacher_card(state, key).any()
                        },
                    ),
                    spacer().height(24.0),
                ))
            },
        ),
    ))
    .spacing(0.0)
    .grow(Dimension::Both)
}

fn teacher_card(state: AppState, key: String) -> impl Piece {
    let k1 = key.clone();
    let k2 = key.clone();
    let k3 = key.clone();
    let k3b = key.clone();
    let k5 = key.clone();
    let k5b = key;
    column((
        label(move || {
            state.subjects_teachers.get()
                .iter()
                .find(|s| format!("{}:{}", s.teacher_id, s.id) == k1)
                .map(|s| s.subject_title.clone())
                .unwrap_or_default()
        })
        .font(Font::Headline)
        .bold(),

        label(move || {
            state.subjects_teachers.get()
                .iter()
                .find(|s| format!("{}:{}", s.teacher_id, s.id) == k2)
                .map(|s| s.teacher.clone())
                .unwrap_or_default()
        })
        .font(Font::Subheadline)
        .secondary(),

        row((
            when(move || {
                state.subjects_teachers.get()
                    .iter()
                    .find(|s| format!("{}:{}", s.teacher_id, s.id) == k3)
                    .map(|s| !s.level_of_study.is_empty())
                    .unwrap_or(false)
            }, move || {
                let lk = k3b.clone();
                column((
                    label(move || {
                        state.subjects_teachers.get()
                            .iter()
                            .find(|s| format!("{}:{}", s.teacher_id, s.id) == lk)
                            .map(|s| s.level_of_study.clone())
                            .unwrap_or_default()
                    })
                    .font(Font::Caption2)
                    .weight(FontWeight::Medium)
                    .color(move || Color::hex(state.accent_color.get())),
                ))
                .padding(Insets { top: 2.0, leading: 6.0, bottom: 2.0, trailing: 6.0 })
                .background(move || Color::hex(state.accent_color.get()).with_alpha(0.1))
                .corner_radius(6.0)
            }),

            when(move || {
                state.subjects_teachers.get()
                    .iter()
                    .find(|s| format!("{}:{}", s.teacher_id, s.id) == k5)
                    .and_then(|s| s.group_name.as_ref())
                    .map(|g| !g.is_empty())
                    .unwrap_or(false)
            }, move || {
                let gk = k5b.clone();
                column((
                    label(move || {
                        state.subjects_teachers.get()
                            .iter()
                            .find(|s| format!("{}:{}", s.teacher_id, s.id) == gk)
                            .and_then(|s| s.group_name.clone())
                            .map(|g| {
                                format!(
                                    "{}: {}",
                                    crate::res::str::teachers_group_prefix().format(),
                                    g
                                )
                            })
                            .unwrap_or_default()
                    })
                    .font(Font::Caption2)
                    .secondary(),
                ))
                .padding(Insets { top: 2.0, leading: 6.0, bottom: 2.0, trailing: 6.0 })
                .background(move || {
                    if day::dark_mode() {
                        Color::rgba(1.0, 1.0, 1.0, 0.08)
                    } else {
                        Color::rgba(0.0, 0.0, 0.0, 0.05)
                    }
                })
                .corner_radius(6.0)
            }),
        ))
        .spacing(6.0)
        .padding(Insets { top: 2.0, leading: 0.0, bottom: 0.0, trailing: 0.0 }),
    ))
    .spacing(4.0)
    .align(HAlign::Leading)
    .grow(Dimension::Both)
    .padding(Insets { top: 12.0, leading: 16.0, bottom: 12.0, trailing: 16.0 })
    .background(move || {
        if day::dark_mode() {
            Color::rgba(1.0, 1.0, 1.0, 0.06)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.04)
        }
    })
    .corner_radius(16.0)
    .padding(Insets { top: 4.0, leading: 16.0, bottom: 4.0, trailing: 16.0 })
}
