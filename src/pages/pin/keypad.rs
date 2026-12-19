//! Numeric keypad behavior for PIN unlock and PIN setup.

use super::animation::{run_shake, run_success_pulse, shake_total_ms};
use super::{remove_last_pin_digit, PIN_LENGTH};
use crate::app::AppState;
use crate::ios::nslog;
use crate::pages::pin::security as pin;
use crate::res;
use day::prelude::*;

static UNLOCK_SHAKE_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static UNLOCK_SUCCESS_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SETUP_SHAKE_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SETUP_SUCCESS_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(super) fn cancel_pending_unlock() {
    // The successful-unlock callback intentionally waits for the feedback
    // animation. A background transition must invalidate that callback: UIKit
    // may suspend the queue and deliver it only after the app returns.
    UNLOCK_SUCCESS_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

pub(super) fn unlock_callback_is_current(current: u32, expected: u32) -> bool {
    current == expected
}

pub(super) fn numpad(state: AppState, shake: Signal<f64>, clock: Signal<f64>) -> impl Piece {
    column((
        numpad_row(state, shake, clock, &["1", "2", "3"]),
        numpad_row(state, shake, clock, &["4", "5", "6"]),
        numpad_row(state, shake, clock, &["7", "8", "9"]),
        numpad_row(state, shake, clock, &["", "0", "⌫"]),
    ))
    .spacing(12.0)
    .align(HAlign::Center)
}

fn numpad_row(
    state: AppState,
    shake: Signal<f64>,
    clock: Signal<f64>,
    keys: &[&str],
) -> impl Piece {
    let s1 = state;
    let s2 = state;
    let s3 = state;
    let k1 = keys[0];
    let k2 = keys[1];
    let k3 = keys[2];

    row((
        numpad_key(s1, shake, clock, k1),
        numpad_key(s2, shake, clock, k2),
        numpad_key(s3, shake, clock, k3),
    ))
    .spacing(24.0)
    .align(VAlign::Center)
}

fn numpad_key(state: AppState, shake: Signal<f64>, clock: Signal<f64>, key: &str) -> impl Piece {
    let key_str = key.to_string();
    let key_clone = key_str.clone();
    let key_clone2 = key_str.clone();
    let s = state;

    if key_str.is_empty() {
        spacer().frame(72.0, 72.0).any()
    } else if key_str == "⌫" {
        button("⌫")
            .action(move || {
                crate::app::preferences::haptics::tick();
                let mut input = s.pin_input.get();
                if remove_last_pin_digit(&mut input) {
                    s.pin_input.set(input);
                    s.pin_error.set(false);
                }
            })
            .id(day::id!(pin_backspace))
            .frame(72.0, 72.0)
            .any()
    } else {
        button(move || key_clone2.clone())
            .action(move || {
                crate::app::preferences::haptics::tick();
                if pin::remaining_lockout_secs().is_some() {
                    s.pin_error.set(true);
                    run_shake(shake, &UNLOCK_SHAKE_GEN);
                    return;
                }
                let mut input = s.pin_input.get();
                if input.len() >= PIN_LENGTH {
                    return;
                }
                input.push_str(&key_clone);
                s.pin_input.set(input.clone());
                s.pin_error.set(false);

                if input.len() == PIN_LENGTH {
                    if pin::verify(&input) {
                        crate::app::preferences::haptics::pop();
                        run_success_pulse(clock, &UNLOCK_SUCCESS_GEN);
                        let success_generation =
                            UNLOCK_SUCCESS_GEN.load(std::sync::atomic::Ordering::SeqCst);
                        let unlock = s.pin_lock_active.setter();
                        let auth = s.is_authenticated.setter();
                        let clear = s.pin_input.setter();
                        let ticket = crate::app::data::session::ticket();
                        day::reactive::on_main_delayed(800, move || {
                            if !unlock_callback_is_current(
                                UNLOCK_SUCCESS_GEN.load(std::sync::atomic::Ordering::SeqCst),
                                success_generation,
                            ) || !ticket.is_current()
                                || crate::pages::login::auth::get_token().is_none()
                            {
                                return;
                            }
                            unlock.set(false);
                            auth.set(true);
                            clear.set(String::new());
                        });
                    } else {
                        s.pin_error.set(true);
                        run_shake(shake, &UNLOCK_SHAKE_GEN);
                        let clear = s.pin_input.setter();
                        let err = s.pin_error.setter();
                        day::reactive::on_main_delayed(shake_total_ms(), move || {
                            clear.set(String::new());
                            err.set(false);
                        });
                    }
                }
            })
            .id(day::id!(pin_key, key_str))
            .frame(72.0, 72.0)
            .any()
    }
}

pub(super) fn setup_numpad(
    state: AppState,
    step: Signal<u8>,
    input: Signal<String>,
    first_pin: Signal<String>,
    error_msg: Signal<String>,
    shake: Signal<f64>,
    clock: Signal<f64>,
) -> impl Piece {
    let context = SetupNumpadContext {
        state,
        step,
        input,
        first_pin,
        error_msg,
        shake,
        clock,
    };
    column((
        setup_numpad_row(context, &["1", "2", "3"]),
        setup_numpad_row(context, &["4", "5", "6"]),
        setup_numpad_row(context, &["7", "8", "9"]),
        setup_numpad_row(context, &["", "0", "⌫"]),
    ))
    .spacing(12.0)
    .align(HAlign::Center)
}

#[derive(Clone, Copy)]
struct SetupNumpadContext {
    state: AppState,
    step: Signal<u8>,
    input: Signal<String>,
    first_pin: Signal<String>,
    error_msg: Signal<String>,
    shake: Signal<f64>,
    clock: Signal<f64>,
}

fn setup_numpad_row(context: SetupNumpadContext, keys: &[&str]) -> impl Piece {
    row((
        setup_numpad_key(context, keys[0]),
        setup_numpad_key(context, keys[1]),
        setup_numpad_key(context, keys[2]),
    ))
    .spacing(24.0)
    .align(VAlign::Center)
}

fn setup_numpad_key(context: SetupNumpadContext, key: &str) -> impl Piece {
    let SetupNumpadContext {
        state,
        step,
        input,
        first_pin,
        error_msg,
        shake,
        clock,
    } = context;
    let key_str = key.to_string();
    let key_clone = key_str.clone();
    let key_clone2 = key_str.clone();

    if key_str.is_empty() {
        spacer().frame(72.0, 72.0).any()
    } else if key_str == "⌫" {
        button("⌫")
            .action(move || {
                crate::app::preferences::haptics::tick();
                let mut v = input.get();
                if remove_last_pin_digit(&mut v) {
                    input.set(v);
                    error_msg.set(String::new());
                }
            })
            .id(day::id!(pin_setup_backspace))
            .frame(72.0, 72.0)
            .any()
    } else {
        button(move || key_clone2.clone())
            .action(move || {
                crate::app::preferences::haptics::tick();
                let mut v = input.get();
                if v.len() >= PIN_LENGTH {
                    return;
                }
                v.push_str(&key_clone);
                input.set(v.clone());
                error_msg.set(String::new());

                if v.len() == PIN_LENGTH {
                    if step.get() == 0 {
                        crate::app::preferences::haptics::pop();
                        first_pin.set(v);
                        step.set(1);
                        input.set(String::new());
                    } else {
                        let expected = first_pin.get();
                        if v == expected {
                            crate::app::preferences::haptics::pop();
                            match pin::save_pin(&v) {
                                Ok(()) => {
                                    run_success_pulse(clock, &SETUP_SUCCESS_GEN);
                                    nslog::nslog("[PIN] New PIN set successfully");
                                    let setup_active = state.pin_setup_active.setter();
                                    let tabs_revision = state.tabs_revision.setter();
                                    let next_tabs_revision = state.tabs_revision.get().saturating_add(1);
                                    day::reactive::on_main_delayed(800, move || {
                                        setup_active.set(false);
                                        tabs_revision.set(next_tabs_revision);
                                    });
                                }
                                Err(error) => {
                                    nslog::nslog(&format!("[PIN] Secure storage failed: {error}"));
                                    error_msg.set(res::str::pin_secure_store_failed().format());
                                    run_shake(shake, &SETUP_SHAKE_GEN);
                                }
                            }
                        } else {
                            nslog::nslog("[PIN] Mismatch in confirmation");
                            error_msg.set(res::str::pin_mismatch().format());
                            run_shake(shake, &SETUP_SHAKE_GEN);
                            let inp = input.setter();
                            let st = step.setter();
                            let fp = first_pin.setter();
                            let err = error_msg.setter();
                            day::reactive::on_main_delayed(shake_total_ms(), move || {
                                inp.set(String::new());
                                fp.set(String::new());
                                st.set(0);
                                err.set(String::new());
                            });
                        }
                    }
                }
            })
            .id(day::id!(pin_setup_key, key_str))
            .frame(72.0, 72.0)
            .any()
    }
}
