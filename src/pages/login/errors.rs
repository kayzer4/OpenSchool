use super::*;

pub(super) struct AuthErrorInfo {
    title: String,
    message: String,
}

/// Stable codes shared with `openschool-api` and app-side validation.
///
/// The API never produces user-facing text: it renders failures as
/// `"<code>: <technical detail>"`. Matching these codes replaces the old
/// heuristic that guessed the failure class from Russian substrings, which broke
/// silently whenever API wording changed.
pub(super) const EMPTY_LOGIN_CODE: &str = "auth.empty_login";
pub(super) const EMPTY_PASSWORD_CODE: &str = "auth.empty_password";

const STABLE_CODES: &[(&str, &str)] = &[
    ("auth.credentials", "credentials"),
    ("auth.empty_login", "empty_login"),
    ("auth.empty_password", "empty_password"),
    ("http.unauthorized", "credentials"),
    ("http.forbidden", "forbidden"),
    ("http.server", "server"),
    ("net.timeout", "timeout"),
    ("net.offline", "network"),
    ("net.error", "network"),
    ("api.unexpected", "server"),
    ("api.parse", "server"),
    ("api.config", "generic"),
];

/// Finds a stable code anywhere in the message, ignoring surrounding text.
///
/// Messages may be prefixed with app-authored context
/// (`"Пароль изменён. Войдите с новым паролем: <code>: ..."`), so every
/// whitespace-separated token is checked instead of only the first one.
pub(super) fn stable_error_code(raw: &str) -> Option<&'static str> {
    raw.split_whitespace()
        .filter(|token| token.contains('.'))
        .find_map(|token| {
            let token = token.trim_end_matches([':', ',', '.', ';', '(', ')']);
            STABLE_CODES
                .iter()
                .find(|(code, _)| *code == token)
                .map(|(_, kind)| *kind)
        })
}

pub(super) fn auth_error_code(raw: &str) -> &'static str {
    if let Some(kind) = stable_error_code(raw) {
        return kind;
    }
    // Fallback for free-form app messages that carry no code
    // (field validation in `flow.rs`, session guards, password rules).
    let lower = raw.to_lowercase();
    if lower.contains("введите логин") || lower.contains("введите имя") {
        "empty_login"
    } else if lower.contains("введите пароль") {
        "empty_password"
    } else if lower.contains("403") || lower.contains("заблокир") || lower.contains("forbidden")
    {
        "forbidden"
    } else if lower.contains("таймаут") || lower.contains("timeout") || lower.contains("timed out")
    {
        "timeout"
    } else if ["500", "502", "503", "504", "internal server"]
        .iter()
        .any(|s| lower.contains(s))
    {
        "server"
    } else if [
        "error sending request",
        "не удалось подключиться",
        "dns",
        "connection refused",
        "failed to connect",
        "network",
        "connection reset",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        "network"
    } else if [
        "401",
        "неверн",
        "unauthorized",
        "invalid credentials",
        "invalid password",
        "invalid login",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        "credentials"
    } else {
        "generic"
    }
}

pub(super) fn parse_auth_error(raw: &str) -> AuthErrorInfo {
    let (title, message) = match auth_error_code(raw) {
        "empty_login" => (
            res::str::auth_error_login_title().format(),
            res::str::auth_error_login_message().format(),
        ),
        "empty_password" => (
            res::str::auth_error_password_title().format(),
            res::str::auth_error_password_message().format(),
        ),
        "forbidden" => (
            res::str::auth_error_forbidden_title().format(),
            res::str::auth_error_forbidden_message().format(),
        ),
        "timeout" => (
            res::str::auth_error_timeout_title().format(),
            res::str::auth_error_timeout_message().format(),
        ),
        "server" => (
            res::str::auth_error_server_title().format(),
            res::str::auth_error_server_message().format(),
        ),
        "network" => (
            res::str::auth_error_network_title().format(),
            res::str::auth_error_network_message().format(),
        ),
        "credentials" => (
            res::str::auth_error_credentials_title().format(),
            res::str::auth_error_credentials_message().format(),
        ),
        _ => (
            res::str::auth_error_generic_title().format(),
            res::str::auth_error_generic_message().format(),
        ),
    };
    AuthErrorInfo { title, message }
}

pub fn error_notice(raw: &str) -> crate::components::notice::Notice {
    let error = parse_auth_error(raw);
    crate::components::notice::Notice::error(error.title, error.message)
}
