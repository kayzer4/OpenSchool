// Mobile toolkits host the application through their native entry point and
// call the exported Rust library; they do not expose `day::launch`. Desktop,
// web and mock targets still use the conventional binary entry point.
#[cfg(any(
    feature = "appkit",
    feature = "gtk",
    feature = "qt",
    feature = "mock",
    all(feature = "uikit", target_os = "ios"),
    all(feature = "xaml", windows),
    all(feature = "dom", target_arch = "wasm32"),
))]
fn main() {
    day::launch(dayapp::window(), dayapp::root);
}

// Android Material and Harmony ArkUI launch the exported library from their
// generated native hosts. Keeping a no-op binary lets `cargo check` validate
// their Rust configuration without inventing a desktop launch path.
#[cfg(not(any(
    feature = "appkit",
    feature = "gtk",
    feature = "qt",
    feature = "mock",
    all(feature = "uikit", target_os = "ios"),
    all(feature = "xaml", windows),
    all(feature = "dom", target_arch = "wasm32"),
)))]
fn main() {}
