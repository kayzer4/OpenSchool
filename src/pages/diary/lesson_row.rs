use crate::app::AppState;
use crate::app::format;
use crate::app::preferences::colors;
use day::prelude::*;
use openschool_api::entities::*;

const RAIL_WIDTH: f64 = 40.0;
const RAIL_GAP: f64 = 10.0;

fn mark_of(s: &LessonSlot) -> Option<&str> {
    s.lesson_mark
        .as_ref()
        .and_then(|m| m.mark.as_deref())
        .filter(|m| !m.trim().is_empty())
}

fn lesson_key(s: &LessonSlot) -> String {
    if !s.lesson_uuid.is_empty() {
        s.lesson_uuid.clone()
    } else {
        format!("{}_{}_{}", s.subject_title, s.number, s.start_time)
    }
}

fn find_teacher_for_lesson(state: AppState, s: &LessonSlot) -> Option<String> {
    if !s.teacher_id.is_empty()
        && let Some(st) = state
            .subjects_teachers
            .get()
            .iter()
            .find(|t| t.teacher_id == s.teacher_id)
    {
        return Some(st.teacher.clone());
    }
    state
        .subjects_teachers
        .get()
        .iter()
        .find(|t| t.subject_title == s.subject_title)
        .map(|t| t.teacher.clone())
}

fn detail_target(
    state: AppState,
    lesson: &LessonSlot,
    date_str: String,
) -> crate::pages::diary::lesson_peek::LessonDetailTarget {
    let end_time = state
        .bell_times
        .get()
        .iter()
        .find(|bell| bell.number == lesson.number)
        .map(|bell| bell.end_time.clone());
    let has_attachments = lesson.has_attachments()
        || (!lesson.lesson_uuid.is_empty()
            && state.lesson_attachments.with(|attachments| {
                attachments
                    .get(&lesson.lesson_uuid)
                    .is_some_and(|files| !files.is_empty())
            }));

    crate::pages::diary::lesson_peek::LessonDetailTarget {
        key: lesson_key(lesson),
        lesson_uuid: lesson.lesson_uuid.clone(),
        subject_title: lesson.subject_title.clone(),
        lesson_number: lesson.number,
        date_str: Some(date_str),
        start_time: lesson.start_time.clone(),
        end_time,
        topic: lesson.topic.clone(),
        homework: lesson.homework.clone(),
        teacher: find_teacher_for_lesson(state, lesson),
        comment: lesson
            .lesson_mark
            .as_ref()
            .and_then(|mark| mark.comment.clone()),
        mark: mark_of(lesson).map(str::to_owned),
        has_attachments,
        is_substitution: lesson.substitution.is_some(),
        start_editing_note: false,
    }
}

pub fn render(slot: ItemSlot<LessonSlot, u32>, date_str: String) -> impl Piece {
    let state = AppState::ambient();
    let s_num = slot;
    let s_time = slot;
    let s_title = slot;
    let s_topic = slot;
    let s_mark = slot;
    let s_has_comment = slot;
    let s_comment = slot;
    let s_has_hw = slot;
    let s_hw = slot;
    let s_has_msg = slot;
    let s_msg = slot;
    let s_attach = slot;
    let s_subst = slot;
    let s_has_note = slot;
    let s_badge_tap = slot;
    let s_lp = slot;

    let d_badge = date_str.clone();
    let d_lp = date_str;

    column((
        row((
            column((
                label(move || s_num.with(|s| s.number.to_string()))
                    .font(Font::Title3)
                    .bold()
                    .tabular(),
                label(move || s_time.with(|s| format::strip_seconds(&s.start_time)))
                    .font(Font::Caption)
                    .secondary()
                    .tabular(),
            ))
            .width(RAIL_WIDTH)
            .spacing(3.0)
            .align(HAlign::Center),
            column((
                row((
                    label(move || s_title.with(|s| s.subject_title.clone()))
                        .font(Font::Body)
                        .weight(FontWeight::Semibold)
                        .grow(Dimension::Both),
                    row((
                        when(
                            move || {
                                s_attach.with(|s| {
                                    s.has_attachments()
                                        || (!s.lesson_uuid.is_empty()
                                            && state.lesson_attachments.with(|m| {
                                                m.get(&s.lesson_uuid).is_some_and(|l| !l.is_empty())
                                            }))
                                })
                            },
                            move || {
                                vector(crate::res::vectors::attachment)
                                    .frame(13.0, 13.0)
                                    .tint(move || Color::hex(state.accent_color.get()))
                            },
                        ),
                        when(
                            move || s_subst.with(|s| s.substitution.is_some()),
                            move || {
                                vector(crate::res::vectors::substitution)
                                    .frame(13.0, 13.0)
                                    .tint(move || Color::hex(state.accent_color.get()))
                            },
                        ),
                        when(
                            move || {
                                let key = s_has_note.with(lesson_key);
                                state.lesson_notes.with(|m| m.contains_key(&key))
                            },
                            move || {
                                vector(crate::res::vectors::kind_note)
                                    .frame(13.0, 13.0)
                                    .tint(move || Color::hex(state.accent_color.get()))
                            },
                        ),
                    ))
                    .spacing(5.0)
                    .align(VAlign::Center)
                    .on_tap(move || {
                        let d_str = d_badge.clone();
                        s_badge_tap.with(|s| {
                            crate::pages::diary::lesson_peek::open_peek(
                                state,
                                detail_target(state, s, d_str),
                            );
                        });
                    }),
                ))
                .spacing(6.0)
                .align(VAlign::Center),
                when(
                    move || {
                        s_topic.with(|s| s.topic.as_deref().map(|t| !t.is_empty()).unwrap_or(false))
                    },
                    move || {
                        label(move || s_topic.with(|s| s.topic.clone().unwrap_or_default()))
                            .font(Font::Caption)
                            .secondary()
                    },
                ),
                when(
                    move || {
                        s_has_comment.with(|s| {
                            s.lesson_mark
                                .as_ref()
                                .and_then(|m| m.comment.as_ref())
                                .map(|c| !c.is_empty())
                                .unwrap_or(false)
                        })
                    },
                    move || {
                        label(move || {
                            s_comment.with(|s| {
                                s.lesson_mark
                                    .as_ref()
                                    .and_then(|m| m.comment.clone())
                                    .unwrap_or_default()
                            })
                        })
                        .font(Font::Caption)
                        .italic()
                        .secondary()
                        .padding(Insets {
                            top: 1.0,
                            leading: 0.0,
                            bottom: 1.0,
                            trailing: 0.0,
                        })
                    },
                ),
                when(
                    move || {
                        s_has_hw
                            .with(|s| s.homework.as_ref().map(|h| !h.is_empty()).unwrap_or(false))
                    },
                    move || {
                        label(move || s_hw.with(|s| s.homework.clone().unwrap_or_default()))
                            .font(Font::Caption)
                            .weight(FontWeight::Semibold)
                            .color(colors::ACCENT)
                            .padding(Insets {
                                top: 2.0,
                                leading: 0.0,
                                bottom: 2.0,
                                trailing: 0.0,
                            })
                    },
                ),
                when(
                    move || {
                        s_has_msg
                            .with(|s| s.message.as_ref().map(|m| !m.is_empty()).unwrap_or(false))
                    },
                    move || {
                        label(move || {
                            s_msg.with(|s| format!("ℹ {}", s.message.as_deref().unwrap_or("")))
                        })
                        .font(Font::Caption)
                        .secondary()
                        .padding(Insets {
                            top: 1.0,
                            leading: 0.0,
                            bottom: 1.0,
                            trailing: 0.0,
                        })
                    },
                ),
            ))
            .spacing(1.0)
            .align(HAlign::Leading)
            .grow(Dimension::Both),
            label(move || {
                s_mark.with(|s| {
                    mark_of(s)
                        .map(|m| m.to_string())
                        .unwrap_or_else(|| "—".into())
                })
            })
            .font(Font::Title3)
            .bold()
            .tabular()
            .color(move || {
                s_mark.with(|s| match mark_of(s) {
                    Some(m) => format::grade_color(m),
                    None => colors::GRAY_400,
                })
            })
            .align(TextAlign::Center)
            .frame(36.0, 36.0),
        ))
        .spacing(RAIL_GAP)
        .align(VAlign::Center)
        .grow(Dimension::Both)
        .on_tap({
            let d_str = d_lp;
            let slot = s_lp;
            move || {
                let d = d_str.clone();
                slot.with(|s| {
                    crate::pages::diary::lesson_peek::open_peek(state, detail_target(state, s, d));
                });
            }
        }),
        divider().padding(Insets {
            top: 8.0,
            leading: 16.0,
            bottom: 8.0,
            trailing: 0.0,
        }),
    ))
    .spacing(0.0)
    .align(HAlign::Leading)
}
