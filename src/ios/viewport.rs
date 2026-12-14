pub(crate) fn get_screen_width() -> f64 {
    #[cfg(feature = "uikit")]
    {
        use objc2::MainThreadMarker;
        if let Some(mtm) = MainThreadMarker::new() {
            if let Some((width, _, side_insets)) = window_geometry(mtm) {
                let width = width - side_insets;
                if width > 50.0 {
                    return width;
                }
            }
        }
    }
    390.0
}

#[cfg(feature = "uikit")]
#[allow(deprecated)] // Day 0.7.1 does not expose the active UIWindowScene yet.
fn window_geometry(mtm: objc2::MainThreadMarker) -> Option<(f64, f64, f64)> {
    use objc2_ui_kit::UIApplication;
    let app = UIApplication::sharedApplication(mtm);
    let window = app.keyWindow()?;
    let bounds = window.bounds();
    let insets = window.safeAreaInsets();
    Some((
        bounds.size.width as f64,
        bounds.size.height as f64,
        (insets.left + insets.right) as f64,
    ))
}

pub(crate) fn get_screen_height() -> f64 {
    #[cfg(feature = "uikit")]
    {
        use objc2::MainThreadMarker;
        if let Some(mtm) = MainThreadMarker::new() {
            if let Some((_, height, _)) = window_geometry(mtm)
                && height > 50.0
            {
                return height;
            }
        }
    }
    844.0
}
