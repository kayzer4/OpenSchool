//! PIN feedback animations.
//!
//! The PIN page only supplies signals and generation counters. Keeping the
//! timing loops here prevents animation details from obscuring input and
//! security state transitions.

use day::prelude::{Setter, Signal};
use std::sync::atomic::{AtomicU32, Ordering};

const SHAKE_MS: u32 = 450;
const SHAKE_FRAME_MS: u32 = 16;
const SHAKE_AMPLITUDE: f64 = 3.0;
const SHAKE_PERIOD_MS: f64 = 80.0;

pub(super) fn run_shake(shake: Signal<f64>, generation_counter: &'static AtomicU32) {
    let generation = generation_counter.fetch_add(1, Ordering::SeqCst) + 1;
    shake.set(0.0);
    schedule_shake_frame(
        shake.setter(),
        generation_counter,
        generation,
        std::time::Instant::now(),
    );
}

fn schedule_shake_frame(
    shake: Setter<f64>,
    generation_counter: &'static AtomicU32,
    generation: u32,
    started: std::time::Instant,
) {
    day::reactive::on_main_delayed(SHAKE_FRAME_MS, move || {
        if generation_counter.load(Ordering::SeqCst) != generation {
            return;
        }
        let elapsed = started.elapsed().as_millis() as u32;
        if elapsed >= SHAKE_MS {
            shake.set(0.0);
            return;
        }
        let decay = 1.0 - elapsed as f64 / SHAKE_MS as f64;
        let phase = elapsed as f64 / SHAKE_PERIOD_MS * std::f64::consts::TAU;
        shake.set(SHAKE_AMPLITUDE * decay * phase.sin());
        schedule_shake_frame(shake, generation_counter, generation, started);
    });
}

pub(super) fn shake_total_ms() -> u32 {
    SHAKE_MS + 80
}

const SUCCESS_START_MS: f64 = 60.0;
const SUCCESS_STAGGER_MS: f64 = 70.0;
const SUCCESS_DOT_MS: f64 = 480.0;
const SUCCESS_TOTAL_MS: f64 = SUCCESS_START_MS + 3.0 * SUCCESS_STAGGER_MS + SUCCESS_DOT_MS;
const SUCCESS_BUMP: f64 = 0.35;

pub(super) fn success_scale(index: usize, elapsed_ms: f64) -> f64 {
    if elapsed_ms < 0.0 {
        return 1.0;
    }
    let start = SUCCESS_START_MS + index as f64 * SUCCESS_STAGGER_MS;
    let progress = (elapsed_ms - start) / SUCCESS_DOT_MS;
    if !(0.0..1.0).contains(&progress) {
        return 1.0;
    }
    1.0 + SUCCESS_BUMP * (std::f64::consts::PI * progress).sin()
}

pub(super) fn run_success_pulse(clock: Signal<f64>, generation_counter: &'static AtomicU32) {
    let generation = generation_counter.fetch_add(1, Ordering::SeqCst) + 1;
    clock.set(0.0);
    schedule_success_frame(
        clock.setter(),
        generation_counter,
        generation,
        std::time::Instant::now(),
    );
}

fn schedule_success_frame(
    clock: Setter<f64>,
    generation_counter: &'static AtomicU32,
    generation: u32,
    started: std::time::Instant,
) {
    day::reactive::on_main_delayed(16, move || {
        if generation_counter.load(Ordering::SeqCst) != generation {
            return;
        }
        let elapsed = started.elapsed().as_millis() as f64;
        clock.set(elapsed);
        if elapsed < SUCCESS_TOTAL_MS {
            schedule_success_frame(clock, generation_counter, generation, started);
        }
    });
}
