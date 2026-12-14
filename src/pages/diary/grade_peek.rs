use crate::app::AppState;
use crate::app::format;
use crate::app::preferences::colors;
use crate::app::preferences::haptics;
use day::prelude::*;

mod calculator;
mod predictions;
use calculator::{GoalOutcome, calculate_goal};
use predictions::{digit_chip, prediction_slot};

const PEEK_MIN: f64 = 1.0;
const PEEK_MAX: f64 = 10.0;
const PEEK_FLOOR: f64 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    None,
    Predictions,
    Goal,
}

#[derive(Clone, Copy)]
pub(super) struct Peek {
    subject: Signal<Option<String>>,
    quarter: Signal<usize>,
    preds: Signal<Vec<f64>>,
    panel: Signal<Panel>,
    target: Signal<f64>,
    k: Signal<usize>,
}

impl Peek {
    fn new() -> Self {
        Self {
            subject: Signal::new(None),
            quarter: Signal::new(0),
            preds: Signal::new(Vec::new()),
            panel: Signal::new(Panel::None),
            target: Signal::new(5.0),
            k: Signal::new(5),
        }
    }

    fn open(&self, subject: String, quarter: usize) {
        crate::ios::nslog::nslog(&format!("[GradePeek] open: quarter={quarter}"));
        self.quarter.set(quarter);
        self.preds.set(Vec::new());
        self.panel.set(Panel::None);
        self.target.set(5.0);
        self.k.set(5);
        self.subject.set(Some(subject));
    }

    fn close(&self) {
        crate::ios::nslog::nslog("[GradePeek] close: setting subject=None");
        self.subject.set(None);
    }
}

thread_local! {
    static PEEK: std::cell::Cell<Option<Peek>> = const { std::cell::Cell::new(None) };
}

fn peek() -> Peek {
    PEEK.with(|c| match c.get() {
        Some(p) => p,
        None => {
            let p = Scope::root().enter(Peek::new);
            c.set(Some(p));
            p
        }
    })
}

pub fn open(subject: String, quarter: usize) {
    haptics::pop();
    peek().open(subject, quarter);
}

fn subject_marks(state: AppState, subject: &str, quarter: usize) -> Vec<f64> {
    state.week_cache.with(|c| {
        let dated = crate::pages::diary::data::extract_marks_dated(
            c,
            &state.week_quarters.get(),
            quarter,
            subject,
        );
        dated
            .iter()
            .flat_map(|(_, _, p)| p.iter().copied())
            .collect()
    })
}

fn avg_of(v: &[f64]) -> Option<f64> {
    if v.is_empty() {
        None
    } else {
        Some(v.iter().sum::<f64>() / v.len() as f64)
    }
}

fn average_with_predictions(marks: &[f64], predictions: &[f64]) -> Option<f64> {
    let count = marks.len() + predictions.len();
    (count > 0)
        .then(|| (marks.iter().sum::<f64>() + predictions.iter().sum::<f64>()) / count as f64)
}

pub(super) fn accent_tint(hex: u32, alpha: f64) -> Color {
    Color::rgba(
        ((hex >> 16) & 0xff) as f64 / 255.0,
        ((hex >> 8) & 0xff) as f64 / 255.0,
        (hex & 0xff) as f64 / 255.0,
        alpha,
    )
}

struct GoalReport {
    big: String,
    hint: String,
    color: Color,
}

fn goal_report(state: AppState, pk: Peek) -> GoalReport {
    let quarter = pk.quarter.get();
    let subject = pk.subject.get().unwrap_or_default();
    let marks = subject_marks(state, &subject, quarter);
    let target = pk.target.get();
    let remaining = pk.k.get();
    match calculate_goal(&marks, target, remaining) {
        GoalOutcome::NoMarks => GoalReport {
            big: "—".into(),
            hint: crate::res::str::grade_no_grades_hint().format(),
            color: colors::SECONDARY,
        },
        GoalOutcome::Current { average, achieved } => GoalReport {
            big: format!("{average:.1}"),
            hint: if achieved {
                crate::res::str::grade_no_remaining_met(crate::res::str::GradeNoRemainingMet {
                    current: format!("{average:.1}"),
                    rounded: format!("{:.0}", average.round()),
                    target: format!("{target:.0}"),
                })
            } else {
                crate::res::str::grade_no_remaining_missed(
                    crate::res::str::GradeNoRemainingMissed {
                        current: format!("{average:.1}"),
                        rounded: format!("{:.0}", average.round()),
                        target: format!("{target:.0}"),
                    },
                )
            }
            .format(),
            color: if achieved {
                colors::SUCCESS
            } else {
                colors::ERROR
            },
        },
        GoalOutcome::FloorEnough { average } => GoalReport {
            big: "2".into(),
            hint: crate::res::str::grade_floor_enough(crate::res::str::GradeFloorEnough {
                average: format!("{average:.2}"),
                rounded: format!("{:.0}", average.round()),
                target: format!("{target:.0}"),
            })
            .format(),
            color: colors::SUCCESS,
        },
        GoalOutcome::Impossible { average } => GoalReport {
            big: "10+".into(),
            hint: crate::res::str::grade_goal_impossible(crate::res::str::GradeGoalImpossible {
                average: format!("{average:.2}"),
                rounded: format!("{:.0}", average.round()),
                target: format!("{target:.0}"),
            })
            .format(),
            color: colors::ERROR,
        },
        GoalOutcome::Needed {
            per_mark,
            rounded_mark,
        } => {
            let color = if rounded_mark <= 6.0 {
                colors::SUCCESS
            } else if rounded_mark <= 8.0 {
                colors::SECONDARY
            } else {
                colors::ERROR
            };
            GoalReport {
                big: format!("{rounded_mark:.0}"),
                hint: crate::res::str::grade_each_needed(crate::res::str::GradeEachNeeded {
                    count: remaining as i64,
                    needed: format!("{rounded_mark:.0}"),
                    average: format!("{per_mark:.2}"),
                })
                .format(),
                color,
            }
        }
    }
}

pub fn modal(state: AppState) -> impl Piece {
    let pk = peek();
    let min_h = crate::ios::viewport::get_screen_height() * 0.5;
    crate::components::modal::modal_window(pk.subject, min_h, move |_subj| {
        crate::ios::nslog::nslog("[GradePeek] build_card invoked");
        build_card(state, pk)
    })
}

fn build_card(state: AppState, pk: Peek) -> impl Piece {
    let st_avg = state;
    let st_avg_col = state;
    let st_sum = state;

    let header = row((
        label(move || pk.subject.get().unwrap_or_default())
            .font(Font::Title3)
            .grow(Dimension::Width),
        column((label("✕").font(Font::Subheadline),))
            .padding(Insets {
                top: 6.0,
                leading: 9.0,
                bottom: 6.0,
                trailing: 9.0,
            })
            .background(Color::rgba(0.0, 0.0, 0.0, 0.07))
            .corner_radius(8.0)
            .on_tap(move || peek().close()),
    ))
    .spacing(8.0)
    .align(VAlign::Center);

    let real_chips: Vec<AnyPiece> = {
        let q = pk.quarter.get();
        let subj = pk.subject.get().unwrap_or_default();
        state
            .week_cache
            .with(|c| {
                crate::pages::diary::data::extract_marks_dated(
                    c,
                    &state.week_quarters.get(),
                    q,
                    &subj,
                )
            })
            .into_iter()
            .map(|(date, raw, parsed)| {
                let pavg = parsed.iter().sum::<f64>() / parsed.len().max(1) as f64;
                column((
                    label(format::format_date_short(date))
                        .font(Font::Caption2)
                        .color(colors::SECONDARY),
                    label(raw)
                        .font(Font::Subheadline)
                        .color(format::avg_grade_color(pavg)),
                ))
                .spacing(1.0)
                .align(HAlign::Center)
                .grow(Dimension::Width)
                .padding(Insets {
                    top: 4.0,
                    leading: 6.0,
                    bottom: 4.0,
                    trailing: 6.0,
                })
                .background(Color::rgba(0.0, 0.0, 0.0, 0.07))
                .corner_radius(8.0)
                .grow(Dimension::Width)
                .any()
            })
            .collect()
    };

    let pred_slots: Vec<AnyPiece> = (0..10).map(|i| prediction_slot(state, pk, i)).collect();

    let avg_chip = column((
        label(crate::res::str::grade_average_label())
            .font(Font::Caption2)
            .color(colors::SECONDARY),
        label(move || {
            let q = pk.quarter.get();
            let subj = pk.subject.get().unwrap_or_default();
            let marks = subject_marks(st_avg, &subj, q);
            let preds = pk.preds.get();
            average_with_predictions(&marks, &preds)
                .map(|average| format!("{average:.2}"))
                .unwrap_or_else(|| "—".into())
        })
        .font(Font::Headline)
        .color(move || {
            if !pk.preds.get().is_empty() {
                return Color::hex(st_avg_col.accent_color.get());
            }
            let q = pk.quarter.get();
            let subj = pk.subject.get().unwrap_or_default();
            let marks = subject_marks(st_avg_col, &subj, q);
            avg_of(&marks)
                .map(format::avg_grade_color)
                .unwrap_or(colors::SECONDARY)
        })
        .align(TextAlign::Center),
    ))
    .spacing(1.0)
    .align(HAlign::Center)
    .grow(Dimension::Width)
    .padding(Insets {
        top: 4.0,
        leading: 8.0,
        bottom: 4.0,
        trailing: 8.0,
    })
    .background(Color::rgba(0.0, 0.0, 0.0, 0.13))
    .corner_radius(8.0)
    .grow(Dimension::Width);

    let plus_chip = column((zstack((
        column((
            label(" ").font(Font::Caption2).color(colors::SECONDARY),
            label(" ").font(Font::Subheadline),
        ))
        .spacing(1.0),
        label("+").font(Font::Subheadline),
    )),))
    .spacing(1.0)
    .align(HAlign::Center)
    .grow(Dimension::Width)
    .padding(Insets {
        top: 4.0,
        leading: 6.0,
        bottom: 4.0,
        trailing: 6.0,
    })
    .background(move || {
        if pk.panel.get() == Panel::Predictions {
            accent_tint(state.accent_color.get(), 0.14)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.07)
        }
    })
    .corner_radius(8.0)
    .grow(Dimension::Width)
    .on_tap(move || {
        haptics::pop();
        pk.panel.set(if pk.panel.get() == Panel::Predictions {
            Panel::None
        } else {
            Panel::Predictions
        });
    });

    let mut cells = real_chips;
    cells.extend(pred_slots);
    cells.push(avg_chip.any());
    cells.push(plus_chip.any());
    let strip = row(cells)
        .spacing(6.0)
        .fit(RowFit::WrapColumns { run_spacing: 6.0 });

    let summary = when(
        move || !pk.preds.get().is_empty(),
        move || {
            label(move || {
                let q = pk.quarter.get();
                let subj = pk.subject.get().unwrap_or_default();
                let marks = subject_marks(st_sum, &subj, q);
                let preds = pk.preds.get();
                let cur = avg_of(&marks);
                let predicted = average_with_predictions(&marks, &preds)
                    .map(|average| format!("{average:.2}"))
                    .unwrap_or_else(|| "—".into());
                format!(
                    "{} {} → {} {}",
                    crate::res::str::grade_now().format(),
                    cur.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into()),
                    crate::res::str::grade_with_predictions().format(),
                    predicted
                )
            })
            .font(Font::Footnote)
            .color(move || Color::hex(st_sum.accent_color.get()))
            .grow(Dimension::Width)
        },
    );

    let goal_btn = column((label(crate::res::str::grade_goal())
        .font(Font::Subheadline)
        .color(move || {
            if pk.panel.get() == Panel::Goal {
                Color::hex(state.accent_color.get())
            } else {
                colors::SECONDARY
            }
        }),))
    .grow(Dimension::Width)
    .padding(Insets {
        top: 8.0,
        leading: 12.0,
        bottom: 8.0,
        trailing: 12.0,
    })
    .background(move || {
        if pk.panel.get() == Panel::Goal {
            accent_tint(state.accent_color.get(), 0.14)
        } else {
            Color::rgba(0.0, 0.0, 0.0, 0.06)
        }
    })
    .corner_radius(14.0)
    .grow(Dimension::Width)
    .on_tap(move || {
        if pk.panel.get() == Panel::Goal {
            pk.panel.set(Panel::None);
        } else {
            let q = pk.quarter.get();
            let subj = pk.subject.get().unwrap_or_default();
            if let Some(a) = avg_of(&subject_marks(state, &subj, q)) {
                pk.target.set(a.round().clamp(PEEK_MIN, PEEK_MAX));
            }
            pk.panel.set(Panel::Goal);
        }
    });

    let predict_ui = when(
        move || pk.panel.get() == Panel::Predictions,
        move || {
            let chips: Vec<AnyPiece> = (1..=10u8).map(|v| digit_chip(state, pk, v)).collect();
            crate::components::centered_wrap::centered_wrap(chips, 6.0, 6.0).grow(Dimension::Width)
        },
    );

    let goal_ui = when(
        move || pk.panel.get() == Panel::Goal,
        move || {
            column((
                row((
                    label(move || format!("{}:", crate::res::str::grade_final_goal().format()))
                        .grow(Dimension::Width),
                    button("−").action(move || {
                        let v = pk.target.get() - 1.0;
                        pk.target.set(v.max(PEEK_MIN));
                    }),
                    column((label(move || format!("{:.0}", pk.target.get())).font(Font::Title3),))
                        .width(44.0),
                    button("+").action(move || {
                        let v = pk.target.get() + 1.0;
                        pk.target.set(v.min(PEEK_MAX));
                    }),
                ))
                .spacing(8.0)
                .align(VAlign::Center)
                .grow(Dimension::Width),
                row((
                    label(move || format!("{}:", crate::res::str::grade_remaining().format()))
                        .grow(Dimension::Width),
                    button("−").action(move || {
                        let k = pk.k.get();
                        if k > 0 {
                            pk.k.set(k - 1);
                        }
                    }),
                    column((label(move || format!("{}", pk.k.get())).font(Font::Headline),))
                        .width(32.0),
                    button("+").action(move || {
                        let k = pk.k.get();
                        if k < 40 {
                            pk.k.set(k + 1);
                        }
                    }),
                ))
                .spacing(8.0)
                .align(VAlign::Center)
                .grow(Dimension::Width),
            ))
            .spacing(10.0)
            .grow(Dimension::Width)
        },
    );

    let verdict = when(
        move || pk.panel.get() == Panel::Goal,
        move || {
            let st_big = state;
            let st_big_col = state;
            let st_hint = state;
            column((
                label(move || goal_report(st_big, pk).big)
                    .font(Font::Title2)
                    .color(move || goal_report(st_big_col, pk).color),
                label(move || goal_report(st_hint, pk).hint)
                    .font(Font::Footnote)
                    .color(colors::SECONDARY),
            ))
            .spacing(4.0)
            .grow(Dimension::Width)
        },
    );

    column((
        header, strip, summary, goal_btn, predict_ui, goal_ui, verdict,
    ))
    .spacing(10.0)
    .grow(Dimension::Width)
}

pub fn close() {
    peek().close();
}

#[cfg(test)]
mod tests {
    use super::{GoalOutcome, average_with_predictions, calculate_goal};

    #[test]
    fn predicted_average_handles_empty_and_combined_marks() {
        assert_eq!(average_with_predictions(&[], &[]), None);
        assert_eq!(average_with_predictions(&[6.0, 8.0], &[10.0]), Some(8.0));
    }

    #[test]
    fn goal_math_covers_empty_and_completed_quarters() {
        assert_eq!(calculate_goal(&[], 8.0, 3), GoalOutcome::NoMarks);
        assert_eq!(
            calculate_goal(&[8.0], 8.0, 0),
            GoalOutcome::Current {
                average: 8.0,
                achieved: true,
            }
        );
        assert_eq!(
            calculate_goal(&[7.0], 8.0, 0),
            GoalOutcome::Current {
                average: 7.0,
                achieved: false,
            }
        );
    }

    #[test]
    fn goal_math_identifies_floor_impossible_and_needed_marks() {
        assert_eq!(
            calculate_goal(&[8.0], 4.0, 2),
            GoalOutcome::FloorEnough { average: 4.0 }
        );
        assert_eq!(
            calculate_goal(&[2.0], 10.0, 1),
            GoalOutcome::Impossible { average: 6.0 }
        );
        assert_eq!(
            calculate_goal(&[8.0], 9.0, 2),
            GoalOutcome::Needed {
                per_mark: 8.75,
                rounded_mark: 9.0,
            }
        );
    }
}
