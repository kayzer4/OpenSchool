pub mod app;
pub mod components;
pub mod ios;
pub mod pages;

pub mod swiftui {
    include!(concat!(env!("OUT_DIR"), "/day_swiftui.rs"));
}

pub use app::window::{root, window};
pub use app::{AppState, Section};

day::day_start!(options: app::window(), app::root);

day::resources!();

pub(crate) const THEME_KEY: &str = "app.theme";
pub(crate) const LOCALE_KEY: &str = "app.locale";
