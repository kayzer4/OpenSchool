//! PIN and biometric settings, including synchronization with secure storage.

use crate::app::AppState;
use crate::app::preferences::colors;
use crate::pages::pin::biometric;
use crate::pages::pin::security as pin;
use crate::res;
use day::prelude::*;

/// Creates the settings-facing PIN state and keeps it aligned with setup and
/// deletion results. Secure-storage failures restore the visible toggle rather
/// than claiming that a lock was disabled.
pub(super) fn pin_enabled(state: AppState) -> Signal<bool> {
    let enabled = Signal::new(pin::is_enabled());

    day::reactive::watch(
        move || enabled.get(),
        move |on, old| {
            if old == Some(&false) && *on && !pin::is_enabled() {
                crate::pages::pin::open_setup(state);
            }
        },
    );
    let toggle = enabled;
    day::reactive::watch(
        move || enabled.get(),
        move |on, old| {
            if old == Some(&true) && !*on {
                if !pin::delete_pin() {
                    toggle.set(true);
                    return;
                }
                let _ = biometric::set_enabled(false);
                crate::ios::nslog::nslog("[PIN] Disabled, Face ID also disabled");
            }
        },
    );
    let toggle = enabled;
    day::reactive::watch(
        move || state.pin_setup_active.get(),
        move |active, old| {
            if old == Some(&true) && !*active {
                toggle.set(pin::is_enabled());
            }
        },
    );
    enabled
}

pub(super) fn inline_pin_row(state: AppState) -> impl Piece {
    let enabled = pin_enabled(state);
    column((
        row((
            super::page::settings_icon(crate::res::vectors::lock, colors::PURPLE),
            label(res::str::settings_pin_login()).grow(Dimension::Both),
            toggle(enabled),
        ))
        .align(VAlign::Center)
        .spacing(10.0),
        when(
            move || enabled.get(),
            move || {
                row((
                    label(res::str::settings_pin_active())
                        .font(Font::Caption)
                        .secondary()
                        .grow(Dimension::Both),
                    button(res::str::settings_change()).action(move || {
                        crate::app::preferences::haptics::tick();
                        crate::pages::pin::open_setup(state);
                    }),
                ))
            },
        ),
    ))
    .spacing(6.0)
}

pub(super) fn inline_biometric_row(state: AppState) -> impl Piece {
    let pin_enabled = pin_enabled(state);
    let available = biometric::is_available();
    let biometric_on = Signal::new(biometric::is_enabled());
    let notices = crate::components::notice::presenter(state);

    day::reactive::watch(
        move || pin_enabled.get(),
        move |on, old| {
            if old == Some(&true) && !*on {
                biometric_on.set(false);
                let _ = biometric::set_enabled(false);
            }
        },
    );
    day::reactive::watch(
        move || biometric_on.get(),
        move |value, old| {
            if old.is_some() {
                if pin::is_enabled() {
                    if !biometric::set_enabled(*value) {
                        biometric_on.set(biometric::is_enabled());
                    }
                } else if *value {
                    biometric_on.set(false);
                    notices.show(crate::components::notice::Notice {
                        title: res::str::notice_pin_title().format(),
                        message: res::str::notice_pin_message().format(),
                        kind: crate::components::notice::NoticeKind::Info,
                    });
                }
            }
        },
    );

    column((
        when(
            move || available,
            move || {
                row((
                    super::page::settings_icon(crate::res::vectors::face_id, colors::BLUE),
                    label(res::str::settings_biometric_login()).grow(Dimension::Both),
                    toggle(biometric_on),
                ))
                .align(VAlign::Center)
                .spacing(10.0)
            },
        ),
        when(
            move || !available && pin_enabled.get(),
            || {
                label(res::str::settings_biometric_unavailable())
                    .font(Font::Body)
                    .secondary()
            },
        ),
        when(
            move || !pin_enabled.get() && available,
            || {
                label(res::str::settings_enable_pin_first())
                    .font(Font::Caption)
                    .secondary()
                    .color(colors::WARNING)
            },
        ),
    ))
    .spacing(4.0)
}
