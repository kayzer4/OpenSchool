#[path = "pager_gesture.rs"]
mod gesture;
#[cfg(any(feature = "uikit", test))]
pub(in crate::pages::diary) use gesture::{pager_drag, summary_drag};

#[cfg(feature = "uikit")]
use self::gesture::lessons_at;
#[cfg(feature = "uikit")]
use self::gesture::pager_go;
#[cfg(feature = "uikit")]
use super::PAD;
#[cfg(feature = "uikit")]
use super::period::selected_quarter_has_current_week;
#[cfg(feature = "uikit")]
use super::{SWIPE_GEN, SWIPE_PENDING};
use crate::app::AppState;
use crate::{app::format, components};
use day::prelude::*;
use openschool_api::entities::DaySchedule;
#[cfg(any(feature = "uikit", test))]
use openschool_api::entities::LessonSlot;
#[cfg(feature = "uikit")]
use std::sync::atomic::Ordering;

pub(super) fn week_view(state: AppState, period_revision: Signal<u64>) -> impl Piece {
    // The UIKit pager needs the exact viewport width for its sibling-page
    // translations.  Desktop toolkits lay scroll content out at the actual
    // window width, while `viewport::get_screen_width()` intentionally has no
    // desktop window API and returns the iPhone fallback (390pt).  Giving that
    // fallback a fixed width makes GTK centre the diary in a wide window.
    #[cfg(not(feature = "uikit"))]
    {
        let _ = period_revision;
        desktop_weeks_view(state)
    }

    #[cfg(feature = "uikit")]
    {
        Scope::current().on_cleanup(|| {
            SWIPE_GEN.fetch_add(1, Ordering::AcqRel);
            SWIPE_PENDING.store(-1, Ordering::Release);
        });
        let page_width = Signal::new(crate::ios::viewport::get_screen_width());
        let drag_x = Signal::new(0.0);
        day::reactive::watch(
            move || {
                (
                    state.current_week_index.get(),
                    state.current_quarter.get(),
                    period_revision.get(),
                )
            },
            move |_, _| drag_x.set(0.0),
        );
        let s_prev = state;
        let s_cur = state;
        let s_next = state;
        let header_state = state;
        let header_width = page_width;
        let header_dx = drag_x;
        let w = page_width.get();
        column((
            when(
                move || selected_quarter_has_current_week(state),
                move || week_header(header_state, header_width, header_dx),
            ),
            when(
                move || selected_quarter_has_current_week(state),
                move || {
                    crate::ios::drag::horizontal_pager(
                        zstack((
                            when(
                                move || s_prev.current_week_index.get() > 0,
                                move || {
                                    week_page(s_prev, -1, w)
                                        .translation(move || drag_x.get() - w, 0.0)
                                },
                            ),
                            when(
                                move || {
                                    s_next.current_week_index.get() + 1
                                        < s_next.all_weeks.get().len() as i32
                                },
                                move || {
                                    week_page(s_next, 1, w)
                                        .translation(move || drag_x.get() + w, 0.0)
                                },
                            ),
                            week_page(s_cur, 0, w).translation(move || drag_x.get(), 0.0),
                        ))
                        .align(Alignment::TopLeading),
                        pager_drag(drag_x, page_width, state),
                    )
                    .width(w)
                },
            )
            .otherwise(move || {
                label(crate::res::str::diary_no_data_period())
                    .font(Font::Body)
                    .secondary()
                    .align(TextAlign::Center)
                    .padding(Insets {
                        top: 80.0,
                        leading: PAD,
                        bottom: 80.0,
                        trailing: PAD,
                    })
            }),
        ))
        .spacing(0.0)
        .width(w)
        .grow(Dimension::Height)
    }
}

#[cfg(not(feature = "uikit"))]
// The unit of a desktop diary is still a phone-sized week. On a wide monitor
// we add columns instead of inflating one week into an unreadable billboard.
const DESKTOP_WEEK_WIDTH: f64 = 390.0;
#[cfg(not(feature = "uikit"))]
const DESKTOP_WEEK_GAP: f64 = 12.0;
#[cfg(not(feature = "uikit"))]
const DESKTOP_OUTER_MARGIN: f64 = 12.0;
#[cfg(not(feature = "uikit"))]
const DESKTOP_LESSON_HEIGHT: f64 = 52.0;

#[cfg(not(feature = "uikit"))]
fn desktop_week_count_for(viewport_width: f64) -> usize {
    // A new column appears only when a complete standard-width week fits. Do
    // not derive this from coarse size classes: e.g. a 1600pt and a 2560pt
    // GTK window are both ExtraLarge, but only the latter has room for more
    // than one 936pt week.
    let available = (viewport_width - 2.0 * DESKTOP_OUTER_MARGIN + DESKTOP_WEEK_GAP).max(0.0);
    (available / (DESKTOP_WEEK_WIDTH + DESKTOP_WEEK_GAP))
        .floor()
        .max(1.0) as usize
}

#[cfg(not(feature = "uikit"))]
fn desktop_cell_width_for(viewport_width: f64) -> f64 {
    let available = (viewport_width - 2.0 * DESKTOP_OUTER_MARGIN).max(0.0);
    let count = desktop_week_count_for(viewport_width) as f64;
    ((available - DESKTOP_WEEK_GAP * (count - 1.0)) / count).max(0.0)
}

#[cfg(all(test, not(feature = "uikit")))]
mod desktop_layout_tests {
    use super::*;

    #[test]
    fn desktop_weeks_keep_the_standard_window_width() {
        assert_eq!(desktop_week_count_for(414.0), 1);
        assert_eq!(desktop_week_count_for(816.0), 2);
        assert_eq!(desktop_week_count_for(1_218.0), 3);
        assert_eq!(desktop_week_count_for(2_826.0), 7);
        assert_eq!(desktop_cell_width_for(414.0), 390.0);
        assert_eq!(desktop_cell_width_for(816.0), 390.0);
        assert_eq!(desktop_cell_width_for(2_400.0), 465.6);
    }

    #[test]
    fn desktop_grid_has_a_shared_row_for_each_visible_lesson_number() {
        let state = AppState::create();
        state.all_weeks.set(
            (0..2)
                .map(|index| openschool_api::entities::WeekActivity {
                    uuid: format!("week-{index}"),
                    summary: String::new(),
                    time_activity_id: String::new(),
                    start_ts: 0,
                    end_ts: 0,
                })
                .collect(),
        );
        state.week_cache.set(std::collections::HashMap::from([
            (
                0,
                vec![DaySchedule {
                    day_of_week: 1,
                    date: 0,
                    slots: vec![serde_json::from_value(serde_json::json!({
                        "number": 1, "subject_title": "A"
                    }))
                    .unwrap()],
                }],
            ),
            (
                1,
                vec![DaySchedule {
                    day_of_week: 1,
                    date: 0,
                    slots: vec![serde_json::from_value(serde_json::json!({
                        "number": 3, "subject_title": "B"
                    }))
                    .unwrap()],
                }],
            ),
        ]));
        let rows = desktop_grid_rows(state, 1_908.0);
        assert_eq!(
            &rows[..3],
            &[
                DesktopGridRow::DayHeader(1),
                DesktopGridRow::Lesson {
                    weekday: 1,
                    number: 1,
                },
                DesktopGridRow::Lesson {
                    weekday: 1,
                    number: 3,
                },
            ],
            "one empty cell is inserted for each missing lesson so columns cannot drift"
        );
    }

    #[cfg(feature = "mock")]
    #[test]
    fn adjacent_weeks_align_days_with_different_lesson_counts() {
        day_core::uninstall_tree();
        let (mock, probe) = day_mock::MockToolkit::new();
        day_core::launch_with(
            mock,
            day_spec::WindowOptions {
                size: Size::new(2000.0, 1000.0),
                ..Default::default()
            },
            || {
                let state = AppState::create();
                state.all_weeks.set(
                    (0..2)
                        .map(|i| openschool_api::entities::WeekActivity {
                            uuid: format!("week-{i}"),
                            summary: format!("Week {i}"),
                            time_activity_id: String::new(),
                            start_ts: 0,
                            end_ts: 0,
                        })
                        .collect(),
                );
                for week in 0..2 {
                    let lessons = (1..=if week == 0 { 1 } else { 4 }).map(|number| {
                    serde_json::from_value::<LessonSlot>(serde_json::json!({
                        "number": number, "subject_title": "Subject", "homework": "long homework ".repeat(40)
                    })).unwrap()
                }).collect();
                    state.week_cache.update(|cache| {
                        cache.insert(
                            week,
                            vec![
                                DaySchedule {
                                    day_of_week: 1,
                                    date: (week as u64 * 7 + 1) * 86_400_000,
                                    slots: lessons,
                                },
                                DaySchedule {
                                    day_of_week: 2,
                                    date: (week as u64 * 7 + 2) * 86_400_000,
                                    slots: vec![],
                                },
                            ],
                        );
                    });
                }
                with_environment(state, move || {
                    desktop_weeks_grid(state, Signal::new(2000.0), Signal::new(false))
                })
                .any()
            },
        );
        day::reactive::flush_sync();
        let widgets = probe.state.borrow();
        let y = |text: String| {
            let (mut id, widget) = widgets
                .widgets
                .iter()
                .find(|(_, w)| w.text == text)
                .expect("day heading");
            let mut y = widget.frame.origin.y;
            while let Some((parent, widget)) = widgets
                .widgets
                .iter()
                .find(|(_, w)| w.children.contains(id))
            {
                y += widget.frame.origin.y;
                id = parent;
            }
            y
        };
        let first = y(format::format_date_header(2, 2 * 86_400_000));
        let second = y(format::format_date_header(2, 9 * 86_400_000));
        assert!(
            (first - second).abs() < 0.1,
            "Tuesday headings differ: {first} vs {second}"
        );
        assert!(first > y(format::format_date_header(1, 86_400_000)));
        drop(widgets);
        day_core::uninstall_tree();
    }

    #[cfg(feature = "mock")]
    #[test]
    fn viewport_measurement_receives_layout_generated_events() {
        day_core::uninstall_tree();
        let (mock, _) = day_mock::MockToolkit::new();
        let width = Signal::new(960.0);
        day_core::launch_with(
            mock,
            day_spec::WindowOptions {
                size: Size::new(2000.0, 640.0),
                ..Default::default()
            },
            move || {
                viewport_width_reporter(canvas(|_, _| {}), width)
                    .height(0.0)
                    .grow(Dimension::Width)
                    .any()
            },
        );
        day::reactive::flush_sync();
        assert_eq!(width.get(), 2000.0);
        day_core::uninstall_tree();
    }

    #[cfg(feature = "mock")]
    #[test]
    fn viewport_measurement_follows_every_window_resize() {
        day_core::uninstall_tree();
        let (mock, probe) = day_mock::MockToolkit::new();
        let width = Signal::new(320.0);
        day_core::launch_with(mock, day_spec::WindowOptions::default(), move || {
            viewport_width_reporter(canvas(|_, _| {}), width)
                .height(1.0)
                .grow(Dimension::Width)
                .any()
        });
        probe.emit(
            day_spec::WINDOW_NODE,
            day_spec::Event::WindowResized(Size::new(1_200.0, 700.0)),
        );
        day::reactive::flush_sync();
        assert_eq!(width.get(), 1_200.0);
        day_core::uninstall_tree();
    }

    #[cfg(feature = "mock")]
    #[test]
    fn measured_viewport_updates_after_expanding_and_shrinking() {
        day_core::uninstall_tree();
        let (mock, probe) = day_mock::MockToolkit::new();
        let width = Signal::new(960.0);
        day_core::launch_with(mock, day_spec::WindowOptions::default(), move || {
            viewport_width_reporter(canvas(|_, _| {}), width)
                .height(0.0)
                .grow(Dimension::Width)
                .any()
        });
        let node = probe
            .state
            .borrow()
            .widgets
            .values()
            .find(|widget| widget.kind == day_spec::kinds::CANVAS)
            .expect("native measurement canvas")
            .node;
        for (size, count) in [(816.0, 2), (1_620.0, 4), (414.0, 1), (320.0, 1)] {
            probe.emit(
                day_spec::NodeId(node),
                day_spec::Event::FrameChanged(Size::new(size, 0.0)),
            );
            day::reactive::flush_sync();
            assert_eq!(width.get(), size);
            assert_eq!(desktop_week_count_for(width.get()), count);
        }
        day_core::uninstall_tree();
    }
}

#[cfg(not(feature = "uikit"))]
fn desktop_week_indices(state: AppState, viewport_width: f64) -> Vec<i32> {
    let total = state.all_weeks.get().len();
    if total == 0 {
        return Vec::new();
    }
    let selected_quarter = state.current_quarter.get();
    let quarters = state.week_quarters.get();
    // A completely unknown period map is normal during the first load. Once
    // it has data, an empty selected quarter must not leak the old week.
    let has_period_data = quarters.iter().any(Option::is_some);
    let eligible = (0..total)
        .filter(|index| {
            selected_quarter == crate::app::state::YEAR_QUARTER
                || !has_period_data
                || quarters.get(*index).copied().flatten() == Some(selected_quarter)
        })
        .map(|index| index as i32)
        .collect::<Vec<_>>();
    if eligible.is_empty() {
        return eligible;
    }
    let count = desktop_week_count_for(viewport_width).min(eligible.len());
    let current = state.current_week_index.get();
    let pivot = eligible
        .iter()
        .position(|index| *index == current)
        .unwrap_or(0);
    let start = pivot.saturating_sub(count / 2).min(eligible.len() - count);
    eligible[start..start + count].to_vec()
}

#[cfg(not(feature = "uikit"))]
fn warm_desktop_weeks(state: AppState, viewport_width: f64) {
    for index in desktop_week_indices(state, viewport_width) {
        crate::pages::diary::data::prefetch_week(state, index);
    }
}

#[cfg(not(feature = "uikit"))]
fn desktop_weeks_view(state: AppState) -> impl Piece {
    // This is the actual width of the diary viewport, not a coarse size class.
    // It starts at the normal-window width, then a native FrameChanged event
    // updates it whenever GTK resizes the page.
    // Begin at the minimum supported width. Starting at 960 makes the grid
    // impose that intrinsic width before GTK has allocated its page, so a
    // just-opened 400pt window is already horizontally oversized.
    let viewport_width = Signal::new(320.0);
    warm_desktop_weeks(state, viewport_width.get());
    day::reactive::watch(
        move || (state.current_week_index.get(), viewport_width.get()),
        move |_, _| warm_desktop_weeks(state, viewport_width.get()),
    );

    let drag_consumed = Signal::new(false);
    zstack((
        viewport_width_reporter(canvas(|_, _| {}), viewport_width)
            // GTK does not allocate a zero-height native canvas reliably;
            // a transparent one-point probe receives every allocation change.
            .height(1.0)
            .grow(Dimension::Width),
        when(
            move || desktop_week_indices(state, viewport_width.get()).is_empty(),
            || {
                label(crate::res::str::diary_no_data_period())
                    .font(Font::Body)
                    .secondary()
                    .align(TextAlign::Center)
                    .padding(Insets {
                        top: 80.0,
                        leading: 20.0,
                        bottom: 80.0,
                        trailing: 20.0,
                    })
                    .grow(Dimension::Width)
            },
        )
        .otherwise(move || {
            crate::ios::drag::horizontal_pager(
                column((desktop_weeks_grid(state, viewport_width, drag_consumed)
                    .grow(Dimension::Width)
                    .padding(Insets {
                    top: 0.0,
                    leading: DESKTOP_OUTER_MARGIN,
                    bottom: DESKTOP_OUTER_MARGIN,
                    trailing: DESKTOP_OUTER_MARGIN,
                }),))
                .align(HAlign::Leading)
                .grow(Dimension::Width),
                desktop_pager_drag(state, drag_consumed),
            )
        }),
    ))
    .align(Alignment::TopLeading)
    .grow(Dimension::Width)
}

#[cfg(not(feature = "uikit"))]
fn desktop_weeks_grid(
    state: AppState,
    viewport_width: Signal<f64>,
    drag_consumed: Signal<bool>,
) -> impl Piece {
    let cell_width = move || desktop_cell_width_for(viewport_width.get());
    grid((
        grid_row((each(
            items(
                move || desktop_week_indices(state, viewport_width.get()),
                |index| *index,
            ),
            move |index| desktop_week_header(state, index).width(cell_width).any(),
        ),)),
        each(
            items(
                move || desktop_grid_rows(state, viewport_width.get()),
                |row| row.key(),
            ),
            move |row| match row.with(Clone::clone) {
                DesktopGridRow::DayHeader(weekday) => grid_row((each(
                    items(
                        move || desktop_week_indices(state, viewport_width.get()),
                        |index| *index,
                    ),
                    move |index| {
                        desktop_day_header(state, index, weekday)
                            .width(cell_width)
                            .any()
                    },
                ),))
                .any(),
                DesktopGridRow::Lesson { weekday, number } => grid_row((each(
                    items(
                        move || desktop_week_indices(state, viewport_width.get()),
                        |index| *index,
                    ),
                    move |index| {
                        desktop_lesson_cell(state, index, weekday, number, drag_consumed)
                            .width(cell_width)
                            .any()
                    },
                ),))
                .any(),
            },
        ),
    ))
    .column_spacing(DESKTOP_WEEK_GAP)
    .align(Alignment::TopLeading)
}

#[cfg(not(feature = "uikit"))]
#[derive(Clone, Debug, PartialEq, Eq)]
enum DesktopGridRow {
    DayHeader(u32),
    Lesson { weekday: u32, number: u32 },
}

#[cfg(not(feature = "uikit"))]
impl DesktopGridRow {
    fn key(&self) -> String {
        match self {
            Self::DayHeader(day) => format!("day-{day}"),
            Self::Lesson { weekday, number } => format!("lesson-{weekday}-{number}"),
        }
    }
}

#[cfg(not(feature = "uikit"))]
fn desktop_grid_rows(state: AppState, viewport_width: f64) -> Vec<DesktopGridRow> {
    let weeks = desktop_week_indices(state, viewport_width);
    (1..=7)
        .flat_map(|weekday| {
            std::iter::once(DesktopGridRow::DayHeader(weekday)).chain(
                desktop_slot_numbers(state, &weeks, weekday)
                    .into_iter()
                    .map(move |number| DesktopGridRow::Lesson { weekday, number }),
            )
        })
        .collect()
}

#[cfg(not(feature = "uikit"))]
struct ViewportWidthReporter<P> {
    content: P,
    width: Signal<f64>,
}

#[cfg(not(feature = "uikit"))]
fn viewport_width_reporter<P: Piece>(content: P, width: Signal<f64>) -> ViewportWidthReporter<P> {
    ViewportWidthReporter { content, width }
}

#[cfg(not(feature = "uikit"))]
impl<P: Piece> Piece for ViewportWidthReporter<P> {
    fn build(self, cx: &mut day::BuildCx) -> day::RNode {
        let node = self.content.build(cx);
        // Subscribe to the window root, not a child allocation. A vertical
        // GTK scroll may retain an oversized content allocation while its
        // viewport is being narrowed; `WindowResized` is delivered by Day on
        // every native edge drag before any child layout decision is made.
        let mut current = cx.parent();
        let target = day_core::with_tree(|tree| loop {
            let Some(parent) = tree.parent_of(current) else {
                break current;
            };
            current = parent;
        });
        let report = move |size: Size| {
            if size.width > 0.0 && (self.width.get_untracked() - size.width).abs() > f64::EPSILON
            {
                crate::ios::nslog::nslog(&format!(
                    "[Diary] desktop viewport: {:.0}",
                    size.width
                ));
                self.width.set(size.width);
            }
        };
        let report_window = report.clone();
        cx.on(target, move |event| {
            if let day_spec::Event::WindowResized(size) = event {
                report_window(*size);
            }
        });
        // Retain a child-frame fallback for toolkits/tests that do not route
        // a window resize, but never rely on it for GTK live resizing.
        cx.on(node, move |event| {
            if let day_spec::Event::FrameChanged(size) = event {
                report(*size);
            }
        });
        node
    }
}

#[cfg(not(feature = "uikit"))]
fn desktop_week_header(state: AppState, index: ItemSlot<i32, i32>) -> impl Piece {
    let title_index = index;
    let active_index = index;
    let select_index = index;
    let loaded_index = index;
    let loaded = move || {
        let week = loaded_index.with(|index| *index);
        state.week_cache.with(|cache| cache.contains_key(&week))
    };

    column((
        button(move || {
            let week = title_index.with(|index| *index);
            state
                .all_weeks
                .with(|weeks| weeks.get(week as usize).map(|item| item.summary.clone()))
                .unwrap_or_default()
        })
        .enabled(move || active_index.with(|index| *index) != state.current_week_index.get())
        .action(move || {
            crate::pages::diary::data::load_week(state, select_index.with(|index| *index));
        })
        .grow(Dimension::Width),
        when(
            move || !loaded(),
            move || {
                column((components::spinner::render(state, 11.0),))
                    .align(HAlign::Center)
                    .padding(Insets {
                        top: 40.0,
                        leading: 0.0,
                        bottom: 40.0,
                        trailing: 0.0,
                    })
                    .any()
            },
        ),
    ))
    .spacing(4.0)
}

#[cfg(not(feature = "uikit"))]
fn desktop_day(state: AppState, week: i32, weekday: u32) -> Option<DaySchedule> {
    state.week_cache.with(|cache| {
        cache
            .get(&week)
            .and_then(|days| days.iter().find(|day| day.day_of_week == weekday))
            .cloned()
    })
}

#[cfg(not(feature = "uikit"))]
fn desktop_slot_numbers(state: AppState, weeks: &[i32], weekday: u32) -> Vec<u32> {
    let mut numbers = weeks
        .iter()
        .filter_map(|week| desktop_day(state, *week, weekday))
        .flat_map(|day| day.slots.into_iter().map(|lesson| lesson.number))
        .collect::<Vec<_>>();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

#[cfg(not(feature = "uikit"))]
fn desktop_day_header(
    state: AppState,
    week: ItemSlot<i32, i32>,
    weekday: u32,
) -> impl Piece {
    let w_title = week;
    let w_empty = week;
    column((
        label(move || {
            let week = w_title.with(|value| *value);
            desktop_day(state, week, weekday)
                .map(|day| format::format_date_header(day.day_of_week, day.date))
                .unwrap_or_default()
        })
        .font(Font::Subheadline)
        .weight(FontWeight::Semibold)
        .color(move || Color::hex(state.accent_color.get()))
        .single_line(),
        label(move || {
            let week = w_empty.with(|value| *value);
            match desktop_day(state, week, weekday) {
                Some(day) if day.slots.is_empty() && weekday >= 6 => {
                    crate::res::str::schedule_day_off().format()
                }
                Some(day) if day.slots.is_empty() => crate::res::str::schedule_no_lessons().format(),
                _ => String::new(),
            }
        })
        .font(Font::Caption)
        .secondary()
        .single_line(),
    ))
    .padding(Insets {
        top: 12.0,
        leading: 10.0,
        bottom: 4.0,
        trailing: 8.0,
    })
    .height(48.0)
    .spacing(1.0)
}

#[cfg(not(feature = "uikit"))]
fn desktop_lesson_cell(
    state: AppState,
    week: ItemSlot<i32, i32>,
    weekday: u32,
    number: u32,
    drag_consumed: Signal<bool>,
) -> impl Piece {
    let w_exists = week;
    let get_lesson = move || {
        let week = w_exists.with(|value| *value);
        desktop_day(state, week, weekday).and_then(|day| {
            day.slots
                .into_iter()
                .find(|lesson| lesson.number == number)
        })
    };
    let w_date = week;
    when(move || get_lesson().is_some(), move || {
        let lesson_date = desktop_day(
            state,
            w_date.with(|value| *value),
            weekday,
        )
        .map(|day| format::format_date_full(day.day_of_week, day.date))
        .unwrap_or_default();
        each(
            items(move || get_lesson().into_iter().collect::<Vec<_>>(), |lesson| lesson.number),
            move |lesson| {
                crate::pages::diary::lesson_row::desktop_render(
                    lesson,
                    lesson_date.clone(),
                    drag_consumed,
                )
                .any()
            },
        )
    })
    .otherwise(|| column(()).height(DESKTOP_LESSON_HEIGHT))
}

#[cfg(not(feature = "uikit"))]
fn desktop_pager_drag(state: AppState, drag_consumed: Signal<bool>) -> impl Fn(Drag) + 'static {
    let axis = Signal::new(None::<bool>);
    move |drag| match drag.phase {
        DragPhase::Began => {
            axis.set(None);
            drag_consumed.set(false);
        }
        DragPhase::Changed => {
            let dx = drag.translation.x;
            let dy = drag.translation.y;
            if axis.get().is_none() && (dx.abs() > 8.0 || dy.abs() > 8.0) {
                axis.set(Some(dx.abs() > dy.abs()));
            }
            if axis.get() == Some(true) && dx.abs() >= 8.0 {
                drag_consumed.set(true);
            }
        }
        DragPhase::Ended => {
            let horizontal = axis.get() == Some(true);
            let dx = drag.translation.x;
            axis.set(None);
            if horizontal && dx.abs() >= 36.0 {
                let direction = if dx < 0.0 { 1 } else { -1 };
                let next = state.current_week_index.get() + direction;
                if next >= 0 && next < state.all_weeks.get().len() as i32 {
                    crate::app::preferences::haptics::tick();
                    crate::pages::diary::data::load_week(state, next);
                }
            }
            if drag_consumed.get() {
                let clear = drag_consumed.setter();
                crate::app::data::worker::spawn_guarded(
                    "desktop-week-swipe-click-guard",
                    move || {
                        std::thread::sleep(std::time::Duration::from_millis(120));
                        day::reactive::on_main(move || clear.set(false));
                    },
                    || {},
                );
            }
        }
    }
}

#[cfg(feature = "uikit")]
fn week_page(state: AppState, offset: i32, w: f64) -> impl Piece {
    week_page_content(state, offset).width(w)
}

#[cfg(feature = "uikit")]
fn week_page_content(state: AppState, offset: i32) -> impl Piece {
    let get_lessons = move || lessons_at(state, offset);
    let target_idx = move || state.current_week_index.get() + offset;
    let is_valid_week = move || {
        let ti = target_idx();
        let total = state.all_weeks.get().len() as i32;
        ti >= 0 && ti < total
    };
    let is_loaded = move || {
        let ti = target_idx();
        let total = state.all_weeks.get().len() as i32;
        if ti < 0 || ti >= total {
            return true;
        }
        if offset == 0 {
            !state.lessons.get().is_empty() || !state.lessons_loading.get()
        } else {
            state.week_cache.with(|c| c.contains_key(&ti))
        }
    };

    column((
        when(
            move || true,
            move || crate::pages::diary::week_summary::render(state, get_lessons),
        ),
        when(
            move || is_valid_week() && !is_loaded(),
            move || {
                column((components::spinner::render(state, 11.0),))
                    .align(HAlign::Center)
                    .padding(Insets {
                        top: 80.0,
                        leading: 0.0,
                        bottom: 80.0,
                        trailing: 0.0,
                    })
            },
        ),
        when(
            move || is_loaded() && get_lessons().is_empty(),
            || {
                label(crate::res::str::diary_no_data_period())
                    .font(Font::Body)
                    .secondary()
                    .align(TextAlign::Center)
                    .padding(Insets {
                        top: 80.0,
                        leading: PAD,
                        bottom: 80.0,
                        trailing: PAD,
                    })
            },
        ),
        diary_list_with(state, get_lessons),
    ))
    .spacing(0.0)
}

#[cfg(feature = "uikit")]
fn week_header(state: AppState, page_width: Signal<f64>, drag_x: Signal<f64>) -> impl Piece {
    let s1 = state;
    let pw1 = page_width;
    let dx1 = drag_x;
    let s2 = state;
    let pw2 = page_width;
    let dx2 = drag_x;
    row((
        button("‹")
            .enabled(move || state.current_week_index.get() > 0)
            .action(move || pager_go(s1, pw1, dx1, -1))
            .id(day::id!(wk_prev))
            .frame(44.0, 36.0),
        spacer().grow(Dimension::Both),
        label(move || strip_week_summary(&state.current_week.get()))
            .font(Font::Headline)
            .align(TextAlign::Center),
        spacer().grow(Dimension::Both),
        button("›")
            .enabled(move || {
                state.current_week_index.get() + 1 < state.all_weeks.get().len() as i32
            })
            .action(move || pager_go(s2, pw2, dx2, 1))
            .id(day::id!(wk_next))
            .frame(44.0, 36.0),
    ))
    .spacing(8.0)
    .padding(Insets {
        top: 0.0,
        leading: 16.0,
        bottom: 6.0,
        trailing: 16.0,
    })
}

#[cfg(feature = "uikit")]
fn strip_week_summary(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let mut i = 0;
    while i < len {
        if chars[i].is_ascii_digit() {
            let mut started = false;
            while i < len && chars[i].is_ascii_digit() {
                if chars[i] != '0' || started {
                    started = true;
                    result.push(chars[i]);
                }
                i += 1;
            }
            if !started {
                result.push('0');
            }
        } else {
            result.push(chars[i]);
            i += 1;
        }
    }
    result.trim().to_string()
}

#[cfg(feature = "uikit")]
fn diary_list_with(
    state: AppState,
    get_lessons: impl Fn() -> Vec<DaySchedule> + Copy + 'static,
) -> impl Piece {
    each(
        items(get_lessons, |d: &DaySchedule| d.date),
        move |day_slot| day_card_with(state, day_slot).any(),
    )
}

#[cfg(feature = "uikit")]
fn day_card_with(state: AppState, day_slot: ItemSlot<DaySchedule, u64>) -> impl Piece {
    let s_header = day_slot;
    let s_slots = day_slot;
    let s_empty = day_slot;
    let s_date_for_row = day_slot;
    let get_slots = move || s_slots.with(|d| d.slots.clone());

    column((
        label(move || s_header.with(|d| format::format_date_header(d.day_of_week, d.date)))
            .font(Font::Headline)
            .color(move || Color::hex(state.accent_color.get()))
            .padding(Insets {
                top: 16.0,
                leading: PAD,
                bottom: 6.0,
                trailing: PAD,
            })
            .align(TextAlign::Leading),
        when(
            move || s_empty.with(|d| d.slots.is_empty()),
            move || {
                let s_dow = s_empty;
                label(move || {
                    let dow = s_dow.with(|d| d.day_of_week);
                    if dow >= 6 {
                        crate::res::str::schedule_day_off().format()
                    } else {
                        crate::res::str::schedule_no_lessons().format()
                    }
                })
                .font(Font::Subheadline)
                .secondary()
                .padding(Insets {
                    top: 2.0,
                    leading: PAD,
                    bottom: 8.0,
                    trailing: PAD,
                })
                .align(TextAlign::Leading)
            },
        ),
        each(items(get_slots, |s: &LessonSlot| s.number), move |slot| {
            let date_str = s_date_for_row.with(|d| format::format_date_full(d.day_of_week, d.date));
            crate::pages::diary::lesson_row::render(slot, date_str).any()
        }),
    ))
    .spacing(0.0)
    .padding(Insets {
        top: 0.0,
        leading: 0.0,
        bottom: 8.0,
        trailing: 0.0,
    })
}
