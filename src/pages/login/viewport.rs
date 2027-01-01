use day::prelude::*;

/// Reserve the measured controls first. The duck gets only the remaining
/// viewport height, so the action stays inside Android's resized window.
pub(super) fn duck_zone_height(
    viewport_height: Signal<f64>,
    credentials_height: Signal<f64>,
    action_height: Signal<f64>,
) -> f64 {
    let keyboard = crate::ios::keyboard::keyboard_height_signal().get();
    let available = (viewport_height.get() - keyboard).max(0.0);
    let remaining = (available - credentials_height.get() - action_height.get() - 8.0).max(0.0);
    (available * 0.40).min(remaining)
}

pub(super) fn animated_duck_size(
    viewport_height: Signal<f64>,
    credentials_height: Signal<f64>,
    action_height: Signal<f64>,
) -> day::tween::Tweened<f64> {
    let target = move || {
        (duck_zone_height(viewport_height, credentials_height, action_height) * 0.88).min(200.0)
    };
    let size = day::tween::Tweened::new(target());
    let animated = size.clone();
    day::reactive::watch(target, move |next, _| {
        if (animated.target() - *next).abs() > 0.5 {
            animated.animate_to(*next, AnimSpec::ease_out(220));
        }
    });
    let cleanup = size.clone();
    Scope::child().on_cleanup(move || cleanup.set(cleanup.get_untracked()));
    size
}

pub(super) struct FrameHeightReporter<P> {
    content: P,
    height: Signal<f64>,
}

pub(super) fn report_frame_height<P: Piece>(
    content: P,
    height: Signal<f64>,
) -> FrameHeightReporter<P> {
    FrameHeightReporter { content, height }
}

impl<P: Piece> Piece for FrameHeightReporter<P> {
    fn build(self, cx: &mut day::BuildCx) -> day::RNode {
        let node = self.content.build(cx);
        cx.on(node, move |event| {
            if let day_spec::Event::FrameChanged(size) = event {
                if size.height > 0.0 && (self.height.get_untracked() - size.height).abs() > 0.5 {
                    self.height.set(size.height);
                }
            }
        });
        node
    }
}

pub(super) struct ViewportHeightReporter<P> {
    content: P,
    height: Signal<f64>,
}

pub(super) fn report_height<P: Piece>(
    content: P,
    height: Signal<f64>,
) -> ViewportHeightReporter<P> {
    ViewportHeightReporter { content, height }
}

impl<P: Piece> Piece for ViewportHeightReporter<P> {
    fn build(self, cx: &mut day::BuildCx) -> day::RNode {
        let node = self.content.build(cx);
        let mut current = cx.parent();
        let root = day_core::with_tree(|tree| {
            loop {
                let Some(parent) = tree.parent_of(current) else {
                    break current;
                };
                current = parent;
            }
        });
        let report = move |size: Size| {
            if size.height > 0.0 && (self.height.get_untracked() - size.height).abs() > 0.5 {
                self.height.set(size.height);
            }
        };
        let report_window = report.clone();
        cx.on(root, move |event| {
            if let day_spec::Event::WindowResized(size) = event {
                report_window(*size);
            }
        });
        // Android's DayFixed reports its resized content bounds through
        // WindowResized when the IME opens. A child frame can be taller than
        // that viewport while the layout is settling, so do not feed it back.
        #[cfg(not(feature = "material"))]
        cx.on(node, move |event| {
            if let day_spec::Event::FrameChanged(size) = event {
                report(*size);
            }
        });
        #[cfg(feature = "material")]
        let _ = report;
        node
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_viewport_reserves_the_controls_before_the_duck() {
        Scope::root().enter(|| {
            let keyboard = crate::ios::keyboard::get_keyboard_height();
            let viewport = Signal::new(320.0 + keyboard);
            let credentials = Signal::new(170.0);
            let action = Signal::new(60.0);
            for height in [320.0, 280.0, 240.0] {
                viewport.set(height + keyboard);
                let zone = duck_zone_height(viewport, credentials, action);
                assert!(zone + credentials.get() + action.get() + 8.0 <= height + 0.001);
            }
        });
    }
}
