//! Gesture and transition state for the weekly schedule pager.

use crate::app::AppState;
use day::prelude::*;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

const SWIPE_THRESHOLD: f64 = 36.0;
const AXIS_LOCK: f64 = 8.0;
const EDGE_DAMPING: f64 = 0.3;

static SWIPE_GENERATION: AtomicU64 = AtomicU64::new(0);
static PENDING_DAY: AtomicI32 = AtomicI32::new(-1);

pub(super) fn select_day(
    state: AppState,
    drag_x: Signal<f64>,
    page_width: Signal<f64>,
    target: u32,
) {
    let current = state.schedule_day.get();
    if current == target {
        return;
    }
    if let Some(direction) = adjacent_day_direction(current, target) {
        start_swipe_to(drag_x, page_width, target as i32, direction, 180);
    } else {
        select_distant_day(state, drag_x, target);
    }
}

pub(super) fn drag_handler(
    drag_x: Signal<f64>,
    page_width: Signal<f64>,
    state: AppState,
) -> impl Fn(Drag) + 'static {
    let axis: Signal<Option<bool>> = Signal::new(None);
    move |drag: Drag| {
        let dx = drag.translation.x;
        let dy = drag.translation.y;
        match drag.phase {
            DragPhase::Began => {
                axis.set(None);
                drag_x.set(0.0);
            }
            DragPhase::Changed => {
                let mut horizontal = axis.get();
                if horizontal.is_none() && (dx.abs() > AXIS_LOCK || dy.abs() > AXIS_LOCK) {
                    horizontal = Some(dx.abs() >= dy.abs() * 0.5);
                    axis.set(horizontal);
                }
                if horizontal == Some(false) && dx.abs() > 20.0 && dx.abs() > dy.abs() {
                    horizontal = Some(true);
                    axis.set(horizontal);
                }
                if horizontal == Some(true) {
                    let pending = PENDING_DAY.load(Ordering::Relaxed);
                    let base = if pending >= 0 {
                        pending
                    } else {
                        state.schedule_day.get() as i32
                    };
                    let mut x = dx;
                    if base <= 1 && x > 0.0 || base >= 7 && x < 0.0 {
                        x *= EDGE_DAMPING;
                    }
                    drag_x.set(x);
                }
            }
            DragPhase::Ended => {
                let mut was_horizontal = axis.get() == Some(true);
                let mut actual_dx = drag_x.get();
                if !was_horizontal
                    && axis.get().is_none()
                    && dx.abs() >= SWIPE_THRESHOLD
                    && dx.abs() > dy.abs()
                {
                    was_horizontal = true;
                    actual_dx = dx;
                    drag_x.set(dx);
                }
                axis.set(None);
                if was_horizontal && actual_dx.abs() >= SWIPE_THRESHOLD {
                    let direction = if actual_dx < 0.0 { 1 } else { -1 };
                    start_swipe(state, drag_x, page_width, direction, 140);
                    return;
                }
                if was_horizontal {
                    with_animation(AnimSpec::ease_out(180), move || drag_x.set(0.0));
                }
            }
        }
    }
}

fn adjacent_day_direction(current: u32, target: u32) -> Option<i32> {
    match target as i32 - current as i32 {
        1 => Some(1),
        -1 => Some(-1),
        _ => None,
    }
}

fn select_distant_day(state: AppState, drag_x: Signal<f64>, target: u32) {
    SWIPE_GENERATION.fetch_add(1, Ordering::Relaxed);
    PENDING_DAY.store(-1, Ordering::Relaxed);
    day::reactive::batch(|| {
        drag_x.set(0.0);
        state.schedule_day.set(target);
    });
}

fn start_swipe_to(
    drag_x: Signal<f64>,
    page_width: Signal<f64>,
    target: i32,
    direction: i32,
    duration_ms: u32,
) {
    if !(1..=7).contains(&target) {
        return;
    }
    PENDING_DAY.store(target, Ordering::Relaxed);
    let generation = SWIPE_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let width = page_width.get();
    let translation = if direction > 0 { -width } else { width };
    with_animation(AnimSpec::ease_out(duration_ms), || drag_x.set(translation));
    finish_swipe_after(drag_x.setter(), duration_ms, target, generation);
}

fn start_swipe(
    state: AppState,
    drag_x: Signal<f64>,
    page_width: Signal<f64>,
    direction: i32,
    duration_ms: u32,
) {
    let pending = PENDING_DAY.load(Ordering::Relaxed);
    let base = if pending >= 0 {
        pending
    } else {
        state.schedule_day.get() as i32
    };
    let target = base + direction;
    if !(1..=7).contains(&target) {
        if pending < 0 {
            with_animation(AnimSpec::ease_out(180), || drag_x.set(0.0));
        }
        return;
    }
    start_swipe_to(drag_x, page_width, target, direction, duration_ms);
}

fn finish_swipe_after(drag_x: Setter<f64>, duration_ms: u32, target: i32, generation: u64) {
    let recovery_drag = drag_x;
    crate::app::data::worker::spawn_guarded(
        "schedule-day-slide",
        move || {
            std::thread::sleep(std::time::Duration::from_millis(duration_ms as u64));
            day::reactive::on_main(move || {
                if SWIPE_GENERATION.load(Ordering::Relaxed) != generation {
                    return;
                }
                day::reactive::batch(|| {
                    if let Some(state) = AppState::get_main() {
                        state.schedule_day.set(target as u32);
                    }
                    drag_x.set(0.0);
                });
                PENDING_DAY.store(-1, Ordering::Relaxed);
            });
        },
        move || {
            if SWIPE_GENERATION.load(Ordering::Relaxed) == generation {
                recovery_drag.set(0.0);
                PENDING_DAY.store(-1, Ordering::Relaxed);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::adjacent_day_direction;

    #[test]
    fn only_neighboring_days_use_the_pager_transition() {
        assert_eq!(adjacent_day_direction(3, 4), Some(1));
        assert_eq!(adjacent_day_direction(3, 2), Some(-1));
        assert_eq!(adjacent_day_direction(1, 7), None);
        assert_eq!(adjacent_day_direction(5, 5), None);
    }
}
