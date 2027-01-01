use day::prelude::*;

/// Keep the sticker large on a full screen and leave room for credentials
/// and the dock as the window or keyboard reduces the available height.
fn duck_size(available_height: f64) -> f64 {
    (available_height * 0.32)
        .min(200.0)
        .min((available_height * 0.56 - 144.0).max(48.0))
        .max(48.0)
}

pub(super) fn animated_duck_size(viewport_height: Signal<f64>) -> day::tween::Tweened<f64> {
    let target = move || {
        let keyboard = crate::ios::keyboard::keyboard_height_signal().get();
        duck_size((viewport_height.get() - keyboard).max(0.0))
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
        cx.on(node, move |event| {
            if let day_spec::Event::FrameChanged(size) = event {
                report(*size);
            }
        });
        node
    }
}
