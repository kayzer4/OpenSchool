//! Day's Material navigation title follows the theme's centred-toolbar style.
//! The login flow keeps the native bar but uses a leading title, as on iOS.

day_toolkit_material::java_class! {
    AuthChrome => dev.daybrite.openschool.AuthChrome,
    methods {
        static fn alignTitle(view: android.view.View),
    },
}

pub(super) fn align_title(node: day::RNode) {
    let _ = day_toolkit_material::with_native(node, |view, _, env| {
        let _ = day_toolkit_material::java_in(env, |env| {
            AuthChrome::alignTitle(env, view.as_obj())
        });
    });
}
