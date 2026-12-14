//! Transport-level errors with stable machine codes.
//!
//! The API crate never produces user-facing text. Every failure carries an
//! [`ApiErrorKind`] and a technical `detail`; the UI layer maps the kind to a
//! localized message, so wording changes here cannot silently break error
//! classification in the app.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

static URL_IN_DETAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"https?://[^\s\"'<>]+"#).expect("constant URL redaction expression")
});

/// Machine-readable failure class. `code()` is a stable contract with the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiErrorKind {
    /// Login or password rejected by the school service.
    InvalidCredentials,
    /// HTTP 401 on an authenticated request.
    Unauthorized,
    /// HTTP 403, or an account blocked by the school.
    Forbidden,
    /// Request timed out.
    Timeout,
    /// Connection could not be established / DNS / reset.
    Offline,
    /// Other transport failure.
    Network,
    /// HTTP 5xx.
    Server,
    /// The service answered with a page/body the client could not follow
    /// (missing redirect, missing CSRF token, unexpected HTML).
    UnexpectedResponse,
    /// Deserialization failed.
    Parse,
    /// Local configuration problem (URL rejected, client build failed).
    Config,
}

impl ApiErrorKind {
    /// Stable code. The UI matches these exact strings, never human wording.
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidCredentials => "auth.credentials",
            Self::Unauthorized => "http.unauthorized",
            Self::Forbidden => "http.forbidden",
            Self::Timeout => "net.timeout",
            Self::Offline => "net.offline",
            Self::Network => "net.error",
            Self::Server => "http.server",
            Self::UnexpectedResponse => "api.unexpected",
            Self::Parse => "api.parse",
            Self::Config => "api.config",
        }
    }
}

/// A failed API call: a kind plus a technical, non-localized detail.
#[derive(Debug, Clone)]
pub struct ApiError {
    kind: ApiErrorKind,
    detail: String,
}

impl ApiError {
    pub fn new(kind: ApiErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: redact_urls(&detail.into()),
        }
    }

    pub fn kind(&self) -> ApiErrorKind {
        self.kind
    }

    /// Technical detail. May contain a status code and a server body preview,
    /// so it is meant for logs and diagnostics only, never for the UI.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    pub fn is_unauthorized(&self) -> bool {
        self.kind == ApiErrorKind::Unauthorized
    }

    pub fn is_invalid_credentials(&self) -> bool {
        self.kind == ApiErrorKind::InvalidCredentials
    }

    /// Maps a non-success HTTP status and its (already truncated) body preview.
    pub fn from_status(status: u16, body: &str) -> Self {
        let kind = match status {
            401 => ApiErrorKind::Unauthorized,
            403 => ApiErrorKind::Forbidden,
            408 | 504 => ApiErrorKind::Timeout,
            500..=599 => ApiErrorKind::Server,
            _ => ApiErrorKind::UnexpectedResponse,
        };
        let preview = preview(body, 300);
        let detail = if preview.is_empty() {
            format!("HTTP {status}")
        } else {
            format!("HTTP {status}: {preview}")
        };
        Self::new(kind, detail)
    }

    /// Classifies a `reqwest` failure.
    pub fn from_reqwest(context: &str, error: &reqwest::Error) -> Self {
        let kind = if error.is_timeout() {
            ApiErrorKind::Timeout
        } else if error.is_connect() {
            ApiErrorKind::Offline
        } else if error.is_decode() {
            ApiErrorKind::Parse
        } else if error.is_body() || error.is_request() {
            ApiErrorKind::Network
        } else {
            ApiErrorKind::UnexpectedResponse
        };
        // `reqwest` messages can include request URLs. In the student OAuth
        // flow, one such URL contains a short-lived token, so the error keeps
        // the useful chain while redacting each URL before it reaches logs.
        let mut chain = Vec::new();
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(error);
        while let Some(err) = current {
            let text = err.to_string();
            if !chain.contains(&text) {
                chain.push(text);
            }
            current = err.source();
        }
        Self::new(kind, format!("{context}: {}", chain.join(" — ")))
    }
}

fn redact_urls(text: &str) -> String {
    URL_IN_DETAIL.replace_all(text, "<url>").into_owned()
}

impl fmt::Display for ApiError {
    /// `"<code>: <detail>"`. Prefixed with a stable code so callers can classify
    /// without reading the detail.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.code(), self.detail)
    }
}

impl std::error::Error for ApiError {}

/// Bridges into code that still carries `Result<_, String>`.
///
/// The rendered string keeps the stable code prefix, so callers on the other
/// side of the boundary can still classify it without parsing human wording.
impl From<ApiError> for String {
    fn from(err: ApiError) -> Self {
        err.to_string()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Character-safe preview of a response body for diagnostics.
///
/// Slicing a `&str` by byte index panics when the index lands inside a
/// multi-byte character, which is guaranteed to happen with Cyrillic error
/// pages. This helper always cuts on a character boundary.
pub fn preview(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_never_splits_a_character() {
        let body = format!("{}—{}", "ошибка ".repeat(40), "конец".repeat(40));
        let cut = preview(&body, 300);
        assert!(cut.chars().count() <= 301);
        assert!(cut.contains('—'), "preview lost the dash: {cut}");
        // The old implementation (`&body[..300]`) panicked here.
        assert_eq!(cut.chars().count(), 301);
    }

    #[test]
    fn preview_keeps_short_text_unchanged() {
        assert_eq!(preview("  ok  ", 300), "ok");
        assert_eq!(preview("", 10), "");
    }

    #[test]
    fn error_display_starts_with_stable_code() {
        let err = ApiError::from_status(401, "<html>нет доступа</html>");
        assert!(err.to_string().starts_with("http.unauthorized: "));
        assert!(err.is_unauthorized());
        assert_eq!(err.kind().code(), "http.unauthorized");
    }

    #[test]
    fn error_details_never_keep_urls_or_query_tokens() {
        let err = ApiError::new(
            ApiErrorKind::Network,
            "request failed for https://diary.e-schools.by/auth?token=secret-value",
        );
        assert_eq!(err.detail(), "request failed for <url>");
        assert!(!err.to_string().contains("secret-value"));
    }

    #[test]
    fn error_status_classification() {
        assert_eq!(
            ApiError::from_status(403, "").kind(),
            ApiErrorKind::Forbidden
        );
        assert_eq!(ApiError::from_status(502, "").kind(), ApiErrorKind::Server);
        assert_eq!(ApiError::from_status(504, "").kind(), ApiErrorKind::Timeout);
        assert_eq!(
            ApiError::from_status(400, "").kind(),
            ApiErrorKind::UnexpectedResponse
        );
    }
}
