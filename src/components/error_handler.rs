use crate::app::AppState;
use crate::components::notice::{self, Notice};
use crate::res;

pub(crate) fn bind(state: AppState) {
    notice::bind_error(state, state.error_msg, move |raw| {
        if !state.is_authenticated.get_untracked()
            && !state.setup_new_password_active.get_untracked()
        {
            crate::pages::login::error_notice(raw)
        } else {
            // Authenticated failures often contain endpoint names, response
            // previews or parser details. They belong in diagnostics, never in
            // a user-facing notice (even when the detail happens to be short).
            Notice::error(
                res::str::notice_error_title().format(),
                res::str::notice_error_message().format(),
            )
        }
    });
}
