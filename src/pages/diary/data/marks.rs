//! Mark aggregation and presentation-state derivation for the Diary.
//!
//! Network loading remains in the parent `data` module. This module is pure
//! apart from applying the already-loaded result to [`AppState`], which keeps
//! parsing and quarter calculations independently understandable and testable.

use super::{Marks, WeekCache, cache};
use crate::app::format;
use crate::app::{AppState, FinalMarks};

pub(super) fn rebuild_marks(state: AppState) {
    let quarters = state.week_quarters.get();
    let all_quarters: Vec<_> = state.week_cache.with(|cache| {
        (0..4)
            .map(|quarter| extract_marks_for_quarter(cache, &quarters, quarter))
            .collect()
    });
    let selected_quarter = state.current_quarter.get();
    let selected_marks = if selected_quarter < 4 {
        all_quarters[selected_quarter].clone()
    } else {
        state
            .week_cache
            .with(|cache| extract_marks_for_quarter(cache, &quarters, 4))
    };

    state.all_marks.set(
        selected_marks
            .iter()
            .flat_map(|(subject, values)| values.iter().map(move |value| (subject.clone(), *value)))
            .collect(),
    );
    state.quarter_marks.set(selected_marks);
    state.year_quarter_data.set(
        all_quarters
            .iter()
            .enumerate()
            .map(|(quarter, marks)| {
                (
                    format!(
                        "{} {}",
                        ["I", "II", "III", "IV"][quarter],
                        crate::res::str::diary_period_quarter().format()
                    ),
                    marks.clone(),
                )
            })
            .collect(),
    );
    state.quarter_all_marks.set(all_quarters.clone());
    cache::save_json("quarter_all_marks", &all_quarters);
}

pub(crate) fn quarter_week_indices(state: AppState, quarter: usize) -> Vec<usize> {
    state.week_quarters.with(|quarters| {
        quarters
            .iter()
            .enumerate()
            .filter_map(|(index, mapped_quarter)| {
                (*mapped_quarter == Some(quarter)).then_some(index)
            })
            .collect()
    })
}

pub(crate) fn extract_marks_for_quarter(
    cache: &WeekCache,
    quarters: &[Option<usize>],
    quarter: usize,
) -> Marks {
    let mut marks = Marks::new();
    for (index, days) in cache {
        if !belongs_to_quarter(*index, quarters, quarter) {
            continue;
        }
        for day in days {
            for slot in &day.slots {
                if let Some(raw) = slot
                    .lesson_mark
                    .as_ref()
                    .and_then(|mark| mark.mark.as_deref())
                {
                    marks
                        .entry(slot.subject_title.clone())
                        .or_default()
                        .extend(format::parse_marks(raw));
                }
            }
        }
    }
    marks
}

pub(crate) fn extract_marks_dated(
    cache: &WeekCache,
    quarters: &[Option<usize>],
    quarter: usize,
    subject: &str,
) -> Vec<(u64, String, Vec<f64>)> {
    let mut marks = Vec::new();
    for (index, days) in cache {
        if !belongs_to_quarter(*index, quarters, quarter) {
            continue;
        }
        for day in days {
            for slot in &day.slots {
                if slot.subject_title != subject {
                    continue;
                }
                let Some(raw) = slot
                    .lesson_mark
                    .as_ref()
                    .and_then(|mark| mark.mark.as_ref())
                else {
                    continue;
                };
                let parsed = format::parse_marks(raw);
                if !parsed.is_empty() {
                    marks.push((day.date, raw.clone(), parsed));
                }
            }
        }
    }
    marks.sort_by_key(|entry| entry.0);
    marks
}

pub(super) fn parse_final_marks(
    raw: &str,
    uuid_to_title: &std::collections::HashMap<String, String>,
) -> Option<FinalMarks> {
    let document: serde_json::Value = serde_json::from_str(raw).ok()?;
    let by_subject = document.get("marks")?.as_object()?;
    let mut final_marks = FinalMarks::new();

    for (subject_uuid, periods) in by_subject {
        let Some(subject_title) = uuid_to_title.get(subject_uuid) else {
            continue;
        };
        let Some(periods) = periods.as_object() else {
            continue;
        };
        for (period, cell) in periods {
            let mark = cell
                .get("mark")
                .and_then(|mark| mark.as_str())
                .or_else(|| cell.as_str())
                .filter(|mark| !mark.is_empty());
            if let Some(mark) = mark {
                final_marks
                    .entry(subject_title.clone())
                    .or_default()
                    .insert(period.clone(), mark.to_string());
            }
        }
    }
    Some(final_marks)
}

fn belongs_to_quarter(index: i32, quarters: &[Option<usize>], quarter: usize) -> bool {
    quarter >= 4 || quarters.get(index as usize).copied().flatten() == Some(quarter)
}
