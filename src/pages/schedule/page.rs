use super::lesson_list::{LessonRow, render_row as lesson_row, rows_for_day};
use crate::app::AppState;
use crate::components;
use crate::res;
use day::prelude::*;
use day::pullrefresh::pull_to_refresh;
use openschool_api::entities::SubjectWithTeacher;

const PAD: f64 = 16.0;

pub fn render() -> impl Piece {
    let state = AppState::ambient();
    let refreshing = Signal::new(false);
    components::refresh::finish_when_load_settles(state, refreshing);

    zstack((pull_to_refresh(
        refreshing,
        scroll(
            column((
                crate::components::child_context::child_switcher(state),
                when(
                    move || !state.is_authenticated.get(),
                    || {
                        column((
                            spacer(),
                            label(res::str::schedule_sign_in())
                                .font(Font::Body)
                                .secondary()
                                .align(TextAlign::Center),
                            spacer(),
                        ))
                        .grow(Dimension::Both)
                    },
                ),
                when(
                    move || state.is_authenticated.get() && state.schedule_loading.get(),
                    move || {
                        column((
                            spacer(),
                            components::spinner::render(state, 11.0),
                            label(res::str::schedule_loading())
                                .font(Font::Caption)
                                .secondary(),
                            spacer(),
                        ))
                        .align(HAlign::Center)
                        .grow(Dimension::Both)
                    },
                ),
                when(
                    move || state.is_authenticated.get() && !state.schedule_loading.get(),
                    move || schedule_content(state),
                ),
                spacer().frame(0.0, 16.0),
            ))
            .spacing(0.0)
            .grow(Dimension::Both),
        ),
    )
    .on_refresh(move || {
        let state = AppState::ambient();
        components::refresh::reload_diary(state, refreshing);
    })
    .grow(Dimension::Both),))
    .align(Alignment::TopLeading)
    .grow(Dimension::Both)
}

fn schedule_content(state: AppState) -> impl Piece {
    column((
        when(
            move || !state.timetable_days.get().is_empty(),
            move || crate::pages::diary::rebuild_on_class_change(move || day_pager(state)),
        ),
        when(
            move || state.timetable_days.get().is_empty(),
            || {
                label(res::str::schedule_empty())
                    .font(Font::Body)
                    .secondary()
                    .align(TextAlign::Center)
                    .padding(Insets {
                        top: 60.0,
                        leading: PAD,
                        bottom: 60.0,
                        trailing: PAD,
                    })
            },
        ),
        when(
            move || !state.subjects_teachers.get().is_empty(),
            move || subject_cards(state),
        ),
    ))
    .spacing(0.0)
    .grow(Dimension::Both)
}

fn subject_cards(state: AppState) -> impl Piece {
    let search = Signal::new(String::new());
    let items_sig = move || {
        crate::pages::teachers::search::filter(&state.subjects_teachers.get(), &search.get())
    };

    column((
        label(res::str::subjects_title())
            .font(Font::Title3)
            .bold()
            .padding(Insets {
                top: 20.0,
                leading: PAD,
                bottom: 8.0,
                trailing: PAD,
            }),
        text_field(search)
            .placeholder(move || res::str::subjects_search().format())
            .padding(Insets {
                top: 8.0,
                leading: 16.0,
                bottom: 8.0,
                trailing: 16.0,
            }),
        when(
            move || !items_sig().is_empty(),
            move || {
                each(
                    items(items_sig, |subject: &SubjectWithTeacher| {
                        format!("{}:{}", subject.teacher_id, subject.id)
                    }),
                    move |slot| crate::pages::teachers::card::render(state, slot).any(),
                )
            },
        ),
        spacer().height(16.0),
    ))
    .spacing(0.0)
}

fn day_pager(state: AppState) -> impl Piece {
    let page_width = Signal::new(crate::ios::viewport::get_screen_width());
    let drag_x = Signal::new(0.0);
    let w = page_width.get();
    let s_prev = state;
    let s_cur = state;
    let s_next = state;
    column((
        day_header(state, page_width, drag_x),
        zstack((
            when(
                move || s_prev.schedule_day.get() > 1,
                move || day_page(s_prev, -1, w).translation(move || drag_x.get() - w, 0.0),
            ),
            when(
                move || s_next.schedule_day.get() < 7,
                move || day_page(s_next, 1, w).translation(move || drag_x.get() + w, 0.0),
            ),
            day_page(s_cur, 0, w).translation(move || drag_x.get(), 0.0),
        ))
        .align(Alignment::TopLeading)
        .width(w)
        .on_drag(super::pager::drag_handler(drag_x, page_width, state)),
    ))
    .spacing(0.0)
    .width(w)
}

fn day_title(state: AppState) -> String {
    let dow = state.schedule_day.get();
    let count = state
        .timetable_days
        .get()
        .into_iter()
        .find(|d| d.day_of_week == dow)
        .map(|d| {
            d.timetable_slots
                .iter()
                .filter(|ts| !ts.slots.is_empty())
                .count()
        })
        .unwrap_or(0);
    if count == 0 {
        res::str::schedule_no_lessons().format()
    } else {
        format!("{} {}", count, res::str::schedule_lesson_count().format())
    }
}

fn schedule_weekday_name(dow: u32) -> String {
    match dow {
        1 => res::str::schedule_monday().format(),
        2 => res::str::schedule_tuesday().format(),
        3 => res::str::schedule_wednesday().format(),
        4 => res::str::schedule_thursday().format(),
        5 => res::str::schedule_friday().format(),
        6 => res::str::schedule_saturday().format(),
        _ => res::str::schedule_sunday().format(),
    }
}

fn day_header(state: AppState, page_width: Signal<f64>, drag_x: Signal<f64>) -> impl Piece {
    column((
        row((
            column((
                label(move || schedule_weekday_name(state.schedule_day.get())),
                label(move || day_title(state))
                    .font(Font::Caption)
                    .secondary(),
            ))
            .spacing(2.0),
            spacer().grow(Dimension::Width),
            label("⌄")
                .font(Font::Title2)
                .secondary()
                .align(TextAlign::Center),
        ))
        .align(VAlign::Center)
        .padding(Insets {
            top: 16.0,
            leading: 20.0,
            bottom: 12.0,
            trailing: 20.0,
        }),
        row((
            day_pill(
                state,
                page_width,
                drag_x,
                1,
                res::str::schedule_mon().format(),
            ),
            day_pill(
                state,
                page_width,
                drag_x,
                2,
                res::str::schedule_tue().format(),
            ),
            day_pill(
                state,
                page_width,
                drag_x,
                3,
                res::str::schedule_wed().format(),
            ),
            day_pill(
                state,
                page_width,
                drag_x,
                4,
                res::str::schedule_thu().format(),
            ),
            day_pill(
                state,
                page_width,
                drag_x,
                5,
                res::str::schedule_fri().format(),
            ),
            day_pill(
                state,
                page_width,
                drag_x,
                6,
                res::str::schedule_sat().format(),
            ),
            day_pill(
                state,
                page_width,
                drag_x,
                7,
                res::str::schedule_sun().format(),
            ),
        ))
        .spacing(5.0)
        .padding(Insets {
            top: 0.0,
            leading: 16.0,
            bottom: 8.0,
            trailing: 16.0,
        }),
    ))
    .spacing(0.0)
}

fn day_pill(
    state: AppState,
    page_width: Signal<f64>,
    drag_x: Signal<f64>,
    dow: u32,
    title: String,
) -> impl Piece {
    let is_sel = move || state.schedule_day.get() == dow;
    label(title)
        .font(Font::Subheadline)
        .bold()
        .align(TextAlign::Center)
        .color(move || {
            if is_sel() {
                Color::WHITE
            } else {
                Color::hex(0x8E8E93)
            }
        })
        .frame(0.0, 34.0)
        .grow(Dimension::Both)
        .background(move || {
            if is_sel() {
                Color::hex(state.accent_color.get())
            } else if day::dark_mode() {
                Color::rgba(1.0, 1.0, 1.0, 0.07)
            } else {
                Color::rgba(0.0, 0.0, 0.0, 0.05)
            }
        })
        .corner_radius(10.0)
        .on_tap(move || super::pager::select_day(state, drag_x, page_width, dow))
}

fn day_page(state: AppState, offset: i32, w: f64) -> impl Piece {
    let dow_fn = move || (state.schedule_day.get() as i32 + offset).clamp(1, 7) as u32;
    let day_data = move || {
        let dow = dow_fn();
        state
            .timetable_days
            .get()
            .into_iter()
            .find(|d| d.day_of_week == dow)
    };
    let has_lessons = move || {
        day_data()
            .map(|d| d.timetable_slots.iter().any(|ts| !ts.slots.is_empty()))
            .unwrap_or(false)
    };

    column((
        when(has_lessons, move || {
            each(
                items(
                    move || rows_for_day(state, dow_fn()),
                    |r: &LessonRow| r.key.clone(),
                ),
                move |slot| lesson_row(state, slot).any(),
            )
        }),
        when(
            move || !has_lessons(),
            move || {
                column((
                    spacer().height(36.0),
                    label(move || if dow_fn() >= 6 { "🏖️" } else { "📅" })
                        .font(Font::System(44.0))
                        .align(TextAlign::Center),
                    spacer().height(10.0),
                    label(move || {
                        if dow_fn() >= 6 {
                            res::str::schedule_day_off().format()
                        } else {
                            res::str::schedule_no_lessons().format()
                        }
                    })
                    .font(Font::Headline)
                    .align(TextAlign::Center),
                    label(move || {
                        if dow_fn() >= 6 {
                            res::str::schedule_day_off_hint().format()
                        } else {
                            res::str::schedule_no_lessons_hint().format()
                        }
                    })
                    .font(Font::Subheadline)
                    .secondary()
                    .align(TextAlign::Center)
                    .padding(Insets {
                        top: 4.0,
                        leading: 32.0,
                        bottom: 32.0,
                        trailing: 32.0,
                    }),
                ))
                .grow(Dimension::Both)
            },
        ),
    ))
    .spacing(0.0)
    .width(w)
}
