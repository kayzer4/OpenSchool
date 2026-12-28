//! Presentation-ready rows for a single timetable day.

use crate::app::AppState;
use crate::app::format;
use day::prelude::*;

const HORIZONTAL_PADDING: f64 = 16.0;

#[derive(Clone)]
pub(super) struct LessonRow {
    pub(super) key: String,
    number: u32,
    time: String,
    subject: String,
}

pub(super) fn rows_for_day(state: AppState, day_of_week: u32) -> Vec<LessonRow> {
    let days = state.timetable_days.get();
    let Some(day) = days.into_iter().find(|day| day.day_of_week == day_of_week) else {
        return Vec::new();
    };

    day.timetable_slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| !slot.slots.is_empty())
        .map(|(index, slot)| {
            let subjects = slot
                .slots
                .iter()
                .filter_map(|lesson| lesson.summary.clone())
                .collect::<Vec<_>>();
            LessonRow {
                key: format!("{day_of_week}:{index}:{}", slot.time_of_bells.number),
                number: slot.time_of_bells.number,
                time: format!(
                    "{}–{}",
                    format::strip_seconds(&slot.time_of_bells.start_time),
                    format::strip_seconds(&slot.time_of_bells.end_time)
                ),
                subject: if subjects.is_empty() {
                    "—".into()
                } else {
                    subjects.join(" / ")
                },
            }
        })
        .collect()
}

pub(super) fn render_row(state: AppState, slot: ItemSlot<LessonRow, String>) -> impl Piece {
    let accent_state = state;
    row((
        label(move || slot.with(|lesson| lesson.number.to_string()))
            .font(Font::Title2)
            .bold()
            .tabular()
            .color(move || Color::hex(accent_state.accent_color.get()))
            .width(28.0)
            .align(TextAlign::Center),
        column((
            label(move || slot.with(|lesson| lesson.subject.clone()))
                .font(Font::Headline)
                .bold()
                .grow(Dimension::Both),
            row((
                label("🕐").font(Font::Caption2),
                label(move || slot.with(|lesson| lesson.time.clone()))
                    .font(Font::Subheadline)
                    .secondary(),
            ))
            .spacing(4.0)
            .align(VAlign::Center),
        ))
        .spacing(3.0)
        .grow(Dimension::Both),
    ))
    .spacing(12.0)
    .align(VAlign::Center)
    .padding(Insets {
        top: 12.0,
        leading: 14.0,
        bottom: 12.0,
        trailing: 14.0,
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
        leading: HORIZONTAL_PADDING,
        bottom: 4.0,
        trailing: HORIZONTAL_PADDING,
    })
}
