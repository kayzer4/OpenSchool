//! Parsing helpers for the school's HTML-based OAuth redirect flow.

use crate::error::{ApiError, ApiErrorKind, ApiResult};

pub(super) fn extract_csrf(html: &str) -> Option<String> {
    let re = regex::Regex::new(r#"name="__RequestVerificationToken"[^>]*value="([^"]+)""#).ok()?;
    let caps = re.captures(html)?;
    Some(caps.get(1)?.as_str().to_string())
}

pub(super) fn extract_return_url(html: &str) -> Option<String> {
    let re = regex::Regex::new(r#"name="Input\.ReturnUrl"\s+value="([^"]+)""#).ok()?;
    let caps = re.captures(html)?;
    Some(decode_entities(caps.get(1)?.as_str()))
}

pub(super) fn extract_origin(url: &str) -> String {
    let scheme_end = url.find("://").unwrap_or(0) + 3;
    let host_end = url[scheme_end..]
        .find('/')
        .map(|index| scheme_end + index)
        .unwrap_or(url.len());
    url[..host_end].to_string()
}

pub(super) fn validate_https_origin(url: &str, expected_host: &str) -> ApiResult<()> {
    let parsed = reqwest::Url::parse(url).map_err(|error| {
        ApiError::new(
            ApiErrorKind::UnexpectedResponse,
            format!("invalid redirect URL: {error}"),
        )
    })?;
    if parsed.scheme() != "https"
        || parsed.host_str() != Some(expected_host)
        || parsed.port_or_known_default() != Some(443)
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(ApiError::new(
            ApiErrorKind::UnexpectedResponse,
            format!("redirect left expected origin {expected_host}"),
        ));
    }
    Ok(())
}

pub(super) fn extract_uuid(url: &str) -> Option<String> {
    let re = regex::Regex::new(r"preauthorized\?data=([^&]+)").ok()?;
    let caps = re.captures(url)?;
    let encoded = caps.get(1)?.as_str();
    let decoded = urlencoding::decode(encoded).ok()?.into_owned();
    if decoded.is_empty() || decoded.chars().any(char::is_control) {
        return None;
    }
    Some(decoded)
}

/// Some OAuth steps return an HTML page with a meta refresh instead of a
/// `Location` header. Browsers follow it automatically; the native client
/// must extract the next URL explicitly.
pub(super) fn extract_meta_refresh(html: &str) -> Option<String> {
    let tag_re = regex::Regex::new(r"(?is)<meta\b[^>]*>").ok()?;
    let content_re = regex::Regex::new(r#"(?is)content\s*=\s*["']([^"']*)["']"#).ok()?;
    for tag in tag_re.find_iter(html) {
        let tag = tag.as_str();
        if !tag.to_ascii_lowercase().contains("refresh") {
            continue;
        }
        let Some(caps) = content_re.captures(tag) else {
            continue;
        };
        let content = caps.get(1)?.as_str();
        let Some(position) = content.to_ascii_lowercase().find("url=") else {
            continue;
        };
        let url = content[position + "url=".len()..].trim();
        if !url.is_empty() {
            return Some(decode_html_entities(url));
        }
    }
    None
}

pub(super) fn decode_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
}

pub(super) fn decode_html_entities(text: &str) -> String {
    let mut out = decode_entities(text);
    for (pattern, radix) in [(r"&#x([0-9a-fA-F]+);", 16), (r"&#([0-9]+);", 10)] {
        let Ok(regex) = regex::Regex::new(pattern) else {
            continue;
        };
        out = regex
            .replace_all(&out, |caps: &regex::Captures| {
                u32::from_str_radix(&caps[1], radix)
                    .ok()
                    .and_then(char::from_u32)
                    .map(|character| character.to_string())
                    .unwrap_or_else(|| caps[0].to_string())
            })
            .to_string();
    }
    out
}

pub(super) fn extract_login_error(html: &str) -> Option<String> {
    let re = regex::Regex::new(
        r#"(?s)<div[^>]*class="[^"]*(?:validation-summary-errors|alert-danger)[^"]*"[^>]*>.*?<li>([^<]+)</li>"#,
    )
    .ok()?;
    let caps = re.captures(html)?;
    let decoded = decode_html_entities(caps.get(1)?.as_str().trim());
    (!decoded.is_empty()).then_some(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_html_entities() {
        assert_eq!(
            decode_html_entities(
                "&#x41D;&#x435;&#x432;&#x435;&#x440;&#x43D;&#x43E;&#x435; &amp; test"
            ),
            "Неверное & test"
        );
    }

    #[test]
    fn extracts_login_error() {
        let html = r#"<div class="alert alert-danger"><ul><li>&#x41D;&#x435;&#x432;&#x435;&#x440;&#x43D;&#x43E;&#x435;</li></ul></div>"#;
        assert_eq!(extract_login_error(html), Some("Неверное".into()));
    }

    #[test]
    fn parses_meta_refresh_variants() {
        assert_eq!(
            extract_meta_refresh(
                r#"<meta content='0; URL=/callback?x=1&#x26;y=2' http-equiv=refresh>"#
            ),
            Some("/callback?x=1&y=2".to_string())
        );
        assert_eq!(extract_meta_refresh("<title>no redirect</title>"), None);
    }

    #[test]
    fn rejects_redirects_outside_the_expected_origin() {
        assert!(
            validate_https_origin(
                "https://oauth.rios.unibel.by/Account/Login",
                "oauth.rios.unibel.by"
            )
            .is_ok()
        );
        assert!(
            validate_https_origin(
                "https://oauth.rios.unibel.by@evil.test/",
                "oauth.rios.unibel.by"
            )
            .is_err()
        );
    }
}
