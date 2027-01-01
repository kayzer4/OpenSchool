#[cfg(feature = "material")]
mod android_chrome;
#[cfg(feature = "material")]
mod android_input;
pub mod auth;
#[cfg(feature = "gtk")]
mod gtk_input;
pub(crate) mod lottie_view;
mod page;
mod session;
mod viewport;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AuthRole {
    Student,
    Parent,
    Teacher,
}
pub use page::*;
