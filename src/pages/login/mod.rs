pub mod auth;
#[cfg(feature = "material")]
mod android_chrome;
#[cfg(feature = "material")]
mod android_input;
pub(crate) mod lottie_view;
mod page;
mod session;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AuthRole {
    Student,
    Parent,
    Teacher,
}
pub use page::*;
