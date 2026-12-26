use crate::app::AppState;
use day::prelude::*;

use super::page::TeacherGroup;

pub(super) fn render(_state: AppState, teacher: ItemSlot<TeacherGroup, String>) -> impl Piece {
    row((
        when(day::dark_mode, || vector(crate::res::vectors::avatar_dark))
            .otherwise(|| vector(crate::res::vectors::avatar_light))
            .frame(46.0, 46.0)
            .corner_radius(23.0),
        column((
            label(move || teacher.with(|entry| entry.name.clone()))
                .font(Font::Headline)
                .align(TextAlign::Leading),
            label(move || teacher.with(|entry| entry.subjects.join(" · ")))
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
    .padding(Insets {
        top: 11.0,
        leading: 16.0,
        bottom: 11.0,
        trailing: 16.0,
    })
    .background(move || {
        if day::dark_mode() {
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
