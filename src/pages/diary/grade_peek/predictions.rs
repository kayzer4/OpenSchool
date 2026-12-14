//! Interactive chips for adding and removing predicted grades.

use super::{Peek, accent_tint};
use crate::app::AppState;
use day::prelude::*;

const MAX_PREDICTIONS: usize = 10;

pub(super) fn digit_chip(state: AppState, peek: Peek, value: u8) -> AnyPiece {
    column((label(format!("{value}"))
        .font(Font::Subheadline)
        .color(move || Color::hex(state.accent_color.get())),))
    .padding(Insets {
        top: 5.0,
        leading: 9.0,
        bottom: 5.0,
        trailing: 9.0,
    })
    .background(move || accent_tint(state.accent_color.get(), 0.12))
    .corner_radius(14.0)
    .on_tap(move || {
        let mut predictions = peek.preds.get();
        if predictions.len() < MAX_PREDICTIONS {
            predictions.push(value as f64);
            peek.preds.set(predictions);
        }
    })
    .any()
}

pub(super) fn prediction_slot(state: AppState, peek: Peek, index: usize) -> AnyPiece {
    when(
        move || peek.preds.get().len() > index,
        move || {
            column((
                label(crate::res::str::grade_predicted())
                    .font(Font::Caption2)
                    .color(move || Color::hex(state.accent_color.get())),
                label(move || {
                    peek.preds
                        .get()
                        .get(index)
                        .map(|value| format!("~{}", value.round()))
                        .unwrap_or_default()
                })
                .font(Font::Subheadline)
                .color(move || Color::hex(state.accent_color.get())),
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
            .background(move || accent_tint(state.accent_color.get(), 0.16))
            .corner_radius(8.0)
            .grow(Dimension::Width)
            .on_tap(move || {
                let mut predictions = peek.preds.get();
                if index < predictions.len() {
                    predictions.remove(index);
                    peek.preds.set(predictions);
                }
            })
            .any()
        },
    )
    .any()
}
