use crate::app::AppState;
use crate::res;
use day::prelude::*;

/// Shared profile avatar. The circle follows the current theme and the SVG
/// artwork follows the user's accent color.
pub fn render(state: AppState, size: f64) -> impl Piece {
    zstack((
        spacer()
            .frame(size, size)
            .background(move || {
                if crate::app::preferences::colors::app_dark_theme() {
                    Color::hex(0x000000)
                } else {
                    Color::hex(0xFFFFFF)
                }
            })
            .corner_radius(size / 2.0),
        vector(res::vectors::avatar)
            .frame(size, size)
            .tint(move || Color::hex(state.accent_color.get()))
            .any(),
    ))
    .frame(size, size)
    .corner_radius(size / 2.0)
}
