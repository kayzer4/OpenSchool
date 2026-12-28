use crate::app::preferences::colors;
use crate::app::AppState;
use crate::ios::layout_diag::PosLogExt;
use crate::pages::pin::security as pin;
use crate::res;
use animation::success_scale;
use day::prelude::*;
#[path = "animation.rs"]
mod animation;
#[path = "keypad.rs"]
mod keypad;

const PIN_LENGTH: usize = 4;

fn remove_last_pin_digit(input: &mut String) -> bool {
    input.pop().is_some()
}

pub fn open_setup(state: AppState) {
    state.pin_setup_active.set(true);
}

pub fn close_setup(state: AppState) {
    state.pin_setup_active.set(false);
    state.tabs_revision.update(|revision| *revision += 1);
}

/// Cancels a successful-PIN callback that is still waiting for its feedback
/// animation. Called when the app enters the background while locked.
pub fn cancel_pending_unlock() {
    keypad::cancel_pending_unlock();
}

pub fn render(state: AppState) -> impl Piece {
    render_unlock(state)
}

pub fn render_unlock(state: AppState) -> impl Piece {
    let shake = Signal::new(0.0);
    let success_clock = Signal::new(-1.0);

    column((
        spacer().grow(Dimension::Both),
        column((
            label(move || res::str::app_title().format())
                .font(Font::LargeTitle)
                .bold()
                .align(TextAlign::Center),
            when(
                move || state.pin_error.get(),
                move || {
                    let msg = if let Some(secs) = pin::remaining_lockout_secs() {
                        format!(
                            "{} ({secs} {})",
                            res::str::pin_locked().format(),
                            res::str::pin_seconds_short().format()
                        )
                    } else {
                        res::str::pin_incorrect().format()
                    };
                    label(move || msg.clone())
                        .font(Font::Subheadline)
                        .color(colors::ERROR)
                        .align(TextAlign::Center)
                        .padding(Insets {
                            top: 6.0,
                            leading: 0.0,
                            bottom: 0.0,
                            trailing: 0.0,
                        })
                },
            )
            .otherwise(move || {
                when(
                    move || state.pin_input.get().len() == PIN_LENGTH,
                    move || {
                        label(res::str::pin_welcome())
                            .font(Font::Subheadline)
                            .color(Color::hex(state.accent_color.get()))
                            .align(TextAlign::Center)
                            .padding(Insets {
                                top: 6.0,
                                leading: 0.0,
                                bottom: 0.0,
                                trailing: 0.0,
                            })
                    },
                )
                .otherwise(|| {
                    label(res::str::pin_enter())
                        .font(Font::Subheadline)
                        .secondary()
                        .align(TextAlign::Center)
                        .padding(Insets {
                            top: 6.0,
                            leading: 0.0,
                            bottom: 0.0,
                            trailing: 0.0,
                        })
                })
                .any()
            }),
        ))
        .spacing(4.0)
        .align(HAlign::Center),
        {
            let s = state;
            let clk = success_clock;
            row((
                dot(0, s, clk),
                dot(1, s, clk),
                dot(2, s, clk),
                dot(3, s, clk),
            ))
            .spacing(24.0)
            .padding(Insets {
                top: 20.0,
                leading: 0.0,
                bottom: 8.0,
                trailing: 0.0,
            })
            .align(VAlign::Center)
            .translation(move || shake.get(), 0.0)
            .log_pos("PinUnlock:DotsRow")
        },
        keypad::numpad(state, shake, success_clock).log_pos("PinUnlock:Numpad"),
        spacer().grow(Dimension::Both),
    ))
    .spacing(8.0)
    .align(HAlign::Center)
    .padding(Insets {
        top: 24.0,
        leading: 24.0,
        bottom: 24.0,
        trailing: 24.0,
    })
    .log_pos("PinUnlock:Root")
    .grow(Dimension::Both)
    .any()
}

pub fn render_setup(state: AppState) -> impl Piece {
    let step = Signal::new(0u8); // 0 = first input, 1 = confirm
    let input = Signal::new(String::new());
    let first_pin = Signal::new(String::new());
    let error_msg = Signal::new(String::new());
    let shake = Signal::new(0.0);
    let success_clock = Signal::new(-1.0);

    column((
        spacer().grow(Dimension::Both),
        column((when(
            move || !error_msg.get().is_empty(),
            move || {
                label(move || error_msg.get())
                    .font(Font::Subheadline)
                    .color(colors::ERROR)
                    .align(TextAlign::Center)
                    .padding(Insets {
                        top: 6.0,
                        leading: 0.0,
                        bottom: 0.0,
                        trailing: 0.0,
                    })
            },
        )
        .otherwise(move || {
            label(move || {
                if step.get() == 0 {
                    res::str::pin_create().format()
                } else {
                    res::str::pin_repeat().format()
                }
            })
            .font(Font::Subheadline)
            .secondary()
            .align(TextAlign::Center)
            .padding(Insets {
                top: 6.0,
                leading: 0.0,
                bottom: 0.0,
                trailing: 0.0,
            })
        }),))
        .spacing(4.0)
        .align(HAlign::Center)
        .log_pos("PinSetup:Title"),
        {
            let inp = input;
            let err = error_msg;
            let s = state;
            let clk = success_clock;
            row((
                setup_dot(0, s, inp, err, clk),
                setup_dot(1, s, inp, err, clk),
                setup_dot(2, s, inp, err, clk),
                setup_dot(3, s, inp, err, clk),
            ))
            .spacing(24.0)
            .padding(Insets {
                top: 20.0,
                leading: 0.0,
                bottom: 8.0,
                trailing: 0.0,
            })
            .align(VAlign::Center)
            .translation(move || shake.get(), 0.0)
            .log_pos("PinSetup:DotsRow")
        },
        keypad::setup_numpad(
            state,
            step,
            input,
            first_pin,
            error_msg,
            shake,
            success_clock,
        )
        .log_pos("PinSetup:Numpad"),
        button(res::str::pin_cancel())
            .action(move || {
                crate::app::preferences::haptics::tick();
                close_setup(state);
            })
            .id(day::id!(pin_setup_cancel))
            .log_pos("PinSetup:Cancel")
            .padding(Insets {
                top: 12.0,
                leading: 24.0,
                bottom: 0.0,
                trailing: 24.0,
            }),
        spacer().grow(Dimension::Both),
    ))
    .spacing(8.0)
    .align(HAlign::Center)
    .padding(Insets {
        top: 24.0,
        leading: 24.0,
        bottom: 24.0,
        trailing: 24.0,
    })
    .background(move || {
        if crate::app::preferences::colors::app_dark_theme() {
            Color::hex(0x000000)
        } else {
            Color::hex(0xFFFFFF)
        }
    })
    .grow(Dimension::Width)
    .grow(Dimension::Both)
    .log_pos("PinSetup:Root")
    .grow(Dimension::Both)
    .any()
}

fn dot(index: usize, state: AppState, clock: Signal<f64>) -> impl Piece {
    let filled = move || {
        let input = state.pin_input.get();
        input.len() > index
    };
    let error = state.pin_error;
    let s_accent = state;

    when(
        move || error.get() || filled(),
        move || {
            circle()
                .fill(move || {
                    if error.get() {
                        colors::ERROR
                    } else {
                        Color::hex(s_accent.accent_color.get())
                    }
                })
                .frame(16.0, 16.0)
                .any()
        },
    )
    .otherwise(move || {
        circle()
            .stroke(move || Color::hex(s_accent.accent_color.get()), 1.5)
            .frame(16.0, 16.0)
            .any()
    })
    .scale(move || success_scale(index, clock.get()))
}

fn setup_dot(
    index: usize,
    state: AppState,
    input: Signal<String>,
    error_msg: Signal<String>,
    clock: Signal<f64>,
) -> impl Piece {
    let filled = move || input.get().len() > index;
    let s_accent = state;

    when(
        move || !error_msg.get().is_empty() || filled(),
        move || {
            circle()
                .fill(move || {
                    if !error_msg.get().is_empty() {
                        colors::ERROR
                    } else {
                        Color::hex(s_accent.accent_color.get())
                    }
                })
                .frame(16.0, 16.0)
                .any()
        },
    )
    .otherwise(move || {
        circle()
            .stroke(move || Color::hex(s_accent.accent_color.get()), 1.5)
            .frame(16.0, 16.0)
            .any()
    })
    .scale(move || success_scale(index, clock.get()))
}

#[cfg(test)]
mod tests {
    use super::{keypad::unlock_callback_is_current, remove_last_pin_digit};

    #[test]
    fn backspace_removes_a_digit_even_when_pin_is_complete() {
        let mut pin = "1234".to_string();
        assert!(remove_last_pin_digit(&mut pin));
        assert_eq!(pin, "123");
    }

    #[test]
    fn backspace_on_empty_pin_is_a_noop() {
        let mut pin = String::new();
        assert!(!remove_last_pin_digit(&mut pin));
        assert!(pin.is_empty());
    }

    #[test]
    fn invalidated_unlock_generation_cannot_complete() {
        assert!(unlock_callback_is_current(4, 4));
        assert!(!unlock_callback_is_current(5, 4));
    }
}
