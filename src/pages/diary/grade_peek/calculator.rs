//! Pure grade-goal calculation used by the prediction sheet.

use super::{PEEK_FLOOR, PEEK_MAX, PEEK_MIN};

#[derive(Debug, PartialEq)]
pub(super) enum GoalOutcome {
    NoMarks,
    Current { average: f64, achieved: bool },
    FloorEnough { average: f64 },
    Impossible { average: f64 },
    Needed { per_mark: f64, rounded_mark: f64 },
}

pub(super) fn calculate_goal(marks: &[f64], target: f64, remaining: usize) -> GoalOutcome {
    if marks.is_empty() {
        return GoalOutcome::NoMarks;
    }
    let count = marks.len() as f64;
    let sum: f64 = marks.iter().sum();
    let threshold = target - 0.5;
    let remaining = remaining as f64;
    if remaining == 0.0 {
        let average = sum / count;
        return GoalOutcome::Current {
            average,
            achieved: average >= threshold - 1e-9,
        };
    }

    let per_mark = (threshold * (count + remaining) - sum) / remaining;
    if per_mark <= PEEK_FLOOR + 1e-9 {
        return GoalOutcome::FloorEnough {
            average: (sum + PEEK_FLOOR * remaining) / (count + remaining),
        };
    }
    if per_mark > PEEK_MAX + 1e-9 {
        return GoalOutcome::Impossible {
            average: (sum + PEEK_MAX * remaining) / (count + remaining),
        };
    }

    GoalOutcome::Needed {
        per_mark,
        rounded_mark: per_mark.ceil().clamp(PEEK_MIN, PEEK_MAX),
    }
}
