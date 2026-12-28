//! Rendering of one subject-to-teacher assignment.

use crate::app::AppState;
use day::prelude::*;
use openschool_api::entities::SubjectWithTeacher;

pub(crate) fn render(state: AppState, teacher: ItemSlot<SubjectWithTeacher, String>) -> impl Piece {
    column((
        label(move || teacher.with(|entry| entry.subject_title.clone()))
            .font(Font::Headline)
            .bold(),
        label(move || teacher.with(|entry| entry.teacher.clone()))
            .font(Font::Subheadline)
            .secondary(),
        row((
            when(
                move || teacher.with(|entry| !entry.level_of_study.is_empty()),
                move || {
                    column((
                        label(move || teacher.with(|entry| entry.level_of_study.clone()))
                            .font(Font::Caption2)
                            .weight(FontWeight::Medium)
                            .color(move || Color::hex(state.accent_color.get())),
                    ))
                    .padding(Insets {
                        top: 2.0,
                        leading: 6.0,
                        bottom: 2.0,
                        trailing: 6.0,
                    })
                    .background(move || Color::hex(state.accent_color.get()).with_alpha(0.1))
                    .corner_radius(6.0)
                },
            ),
            when(
                move || {
                    teacher.with(|entry| {
                        entry
                            .group_name
                            .as_deref()
                            .is_some_and(|name| !name.is_empty())
                    })
                },
                move || {
                    column((label(move || {
                        teacher.with(|entry| {
                            entry
                                .group_name
                                .as_ref()
                                .map(|group| {
                                    format!(
                                        "{}: {}",
                                        crate::res::str::teachers_group_prefix().format(),
                                        group
                                    )
                                })
                                .unwrap_or_default()
                        })
                    })
                    .font(Font::Caption2)
                    .secondary(),))
                    .padding(Insets {
                        top: 2.0,
                        leading: 6.0,
                        bottom: 2.0,
                        trailing: 6.0,
                    })
                    .background(move || {
                        if crate::app::preferences::colors::app_dark_theme() {
                            Color::rgba(1.0, 1.0, 1.0, 0.08)
                        } else {
                            Color::rgba(0.0, 0.0, 0.0, 0.05)
                        }
                    })
                    .corner_radius(6.0)
                },
            ),
        ))
        .spacing(6.0)
        .padding(Insets {
            top: 2.0,
            leading: 0.0,
            bottom: 0.0,
            trailing: 0.0,
        }),
    ))
    .spacing(4.0)
    .align(HAlign::Leading)
    .grow(Dimension::Both)
    .padding(Insets {
        top: 12.0,
        leading: 16.0,
        bottom: 12.0,
        trailing: 16.0,
    })
    .background(move || {
        if crate::app::preferences::colors::app_dark_theme() {
            Color::rgba(1.0, 1.0, 1.0, 0.06)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.04)
        }
    })
    .corner_radius(16.0)
    .padding(Insets {
        top: 4.0,
        leading: 16.0,
        bottom: 4.0,
        trailing: 16.0,
    })
}
