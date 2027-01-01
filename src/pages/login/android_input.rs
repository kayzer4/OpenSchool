//! Day 0.7.1 exposes the Android TextInputLayout as a native handle but has no
//! declarative start/end icon API. Keep this small Material-only adapter at the
//! text field leaf; UIKit and desktop retain their existing composed fields.

day_toolkit_material::java_class! {
    AuthInput => dev.daybrite.openschool.AuthInput,
    methods {
        static fn configure(view: android.view.View, password: jboolean),
    },
}

fn configure(node: day::RNode, is_password: bool) {
    let _ = day_toolkit_material::with_native(node, move |view, _, env| {
        let _ = day_toolkit_material::java_in(env, |env| {
            AuthInput::configure(env, view.as_obj(), is_password)
        });
    });
}

pub(super) fn username(node: day::RNode) {
    configure(node, false);
}

pub(super) fn password(node: day::RNode) {
    configure(node, true);
}
