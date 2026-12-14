//! Lesson attachment parsing, secure downloading, and native presentation.
//!
//! URL validation and download limits live next to the transport code. UI
//! actions call [`open_or_preview_attachment`] or [`share_attachment`], while
//! the shared [`use_attachment`] path handles cache hits, loading indicators,
//! cancellation tickets, and worker recovery consistently.

use crate::app::AppState;
use std::path::{Path, PathBuf};

mod parser;
pub(crate) use parser::parse_attachments;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LessonAttachment {
    pub id: String,
    pub title: String,
    pub url: String,
    pub is_link: bool,
    pub file_size: Option<String>,
}

#[cfg(any(feature = "uikit", feature = "appkit"))]
unsafe extern "C" {
    fn openschool_quicklook_file(path: *const std::ffi::c_char);
    fn openschool_share_file(path: *const std::ffi::c_char);
    fn openschool_open_url(url: *const std::ffi::c_char);
}

pub(crate) fn native_quicklook(path: &str) {
    crate::ios::nslog::nslog("[Attachments] Opening local preview");
    #[cfg(feature = "material")]
    let _ = path;
    #[cfg(any(feature = "uikit", feature = "appkit"))]
    {
        if let Ok(c_path) = std::ffi::CString::new(path) {
            unsafe { openschool_quicklook_file(c_path.as_ptr()) };
            return;
        }
    }
    #[cfg(not(feature = "material"))]
    let p = path.to_string();
    #[cfg(not(feature = "material"))]
    day::task(async move {
        if let Ok(url) = reqwest::Url::from_file_path(&p) {
            day::prelude::open_url(url.as_str());
        }
    });
}

pub(crate) fn native_share(path: &str) {
    crate::ios::nslog::nslog("[Attachments] Sharing local file");
    #[cfg(feature = "material")]
    let _ = path;
    #[cfg(any(feature = "uikit", feature = "appkit"))]
    {
        if let Ok(c_path) = std::ffi::CString::new(path) {
            unsafe { openschool_share_file(c_path.as_ptr()) };
            return;
        }
    }
    #[cfg(not(feature = "material"))]
    let p = path.to_string();
    #[cfg(not(feature = "material"))]
    day::task(async move {
        if let Ok(url) = reqwest::Url::from_file_path(&p)
            && !day::share_url(url.as_str(), "")
        {
            day::prelude::open_url(url.as_str());
        }
    });
}

pub(crate) fn native_open_url(url: &str) {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        crate::ios::nslog::nslog("[Attachments] Refused malformed external URL");
        return;
    };
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        crate::ios::nslog::nslog("[Attachments] Refused non-HTTPS external URL");
        return;
    }
    crate::ios::nslog::nslog(&format!(
        "[Attachments] Opening HTTPS host: {}",
        parsed.host_str().unwrap_or("unknown")
    ));
    #[cfg(any(feature = "uikit", feature = "appkit"))]
    {
        if let Ok(c_url) = std::ffi::CString::new(url) {
            unsafe { openschool_open_url(c_url.as_ptr()) };
            return;
        }
    }
    day::prelude::open_url(url);
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c == '/'
                || c == '\\'
                || c == ':'
                || c == '*'
                || c == '?'
                || c == '"'
                || c == '<'
                || c == '>'
                || c == '|'
                || c == '\0'
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = clean.trim().trim_start_matches('.').trim();
    let sanitized = if trimmed.is_empty() || trimmed == ".." {
        "file".to_string()
    } else {
        trimmed.replace("..", "_")
    };
    let mut end = sanitized.len().min(180);
    while !sanitized.is_char_boundary(end) {
        end -= 1;
    }
    sanitized[..end].to_string()
}

/// The only origin trusted with both authenticated requests and downloaded
/// lesson files. Keep this check shared: widening one path but not the other
/// would create an inconsistent token or file-origin policy.
fn is_trusted_school_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("diary.e-schools.by")
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
}

fn download_to_path(
    token: &str,
    file_url: &str,
    dest_path: &Path,
    should_continue: impl Fn() -> bool,
) -> Result<String, String> {
    let full_url = if file_url.starts_with("http://") || file_url.starts_with("https://") {
        file_url.to_string()
    } else if file_url.starts_with('/') {
        format!("https://diary.e-schools.by{file_url}")
    } else {
        format!("https://diary.e-schools.by/{file_url}")
    };

    let url = reqwest::Url::parse(&full_url).map_err(|_| "Invalid attachment URL".to_string())?;
    if !is_trusted_school_url(&url) {
        return Err("Attachment download URL is outside the school origin".into());
    }
    crate::ios::nslog::nslog(&format!(
        "[Attachments] Downloading from HTTPS host: {}",
        url.host_str().unwrap_or("unknown")
    ));

    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Directory create error: {e}"))?;
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 10 {
                attempt.error("Too many redirects")
            } else if attempt.url().scheme() != "https" {
                attempt.error("Insecure attachment redirect")
            } else if !is_trusted_school_url(attempt.url()) {
                attempt.error("Cross-origin attachment redirect")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|_| "Attachment client initialization failed".to_string())?;

    let mut req = client.get(url.clone());
    if !token.is_empty() && is_trusted_school_url(&url) {
        req = req.header(reqwest::header::AUTHORIZATION, token);
    }

    let resp = req
        .send()
        .map_err(|_| "Attachment download request failed".to_string())?;

    if !resp.status().is_success() {
        return Err(format!("Download returned HTTP {}", resp.status()));
    }

    use std::io::{Read, Write};
    let limit = 100 * 1024 * 1024;
    if resp.content_length().is_some_and(|size| size > limit) {
        return Err("Attachment exceeds 100 MB".into());
    }
    let temp_path = dest_path.with_extension(format!("{}.part", rand::random::<u64>()));
    let result: Result<u64, String> = (|| {
        let mut file =
            std::fs::File::create(&temp_path).map_err(|e| format!("File create error: {e}"))?;
        let mut limited_reader = resp.take(limit + 1);
        let mut buffer = [0u8; 16 * 1024];
        let mut bytes = 0u64;
        loop {
            if !should_continue() {
                return Err("Attachment download cancelled".into());
            }
            let read = limited_reader
                .read(&mut buffer)
                .map_err(|e| format!("File read error: {e}"))?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])
                .map_err(|e| format!("File write error: {e}"))?;
            bytes = bytes.saturating_add(read as u64);
        }
        if bytes > limit {
            return Err("Attachment exceeds 100 MB".into());
        }
        if bytes == 0 {
            return Err("Attachment is empty".into());
        }
        file.sync_all()
            .map_err(|e| format!("File sync error: {e}"))?;
        std::fs::rename(&temp_path, dest_path).map_err(|e| format!("File rename error: {e}"))?;
        Ok(bytes)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    let bytes_copied = result?;

    crate::ios::nslog::nslog(&format!(
        "[Attachments] Successfully saved {bytes_copied} bytes"
    ));

    dest_path
        .to_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "Invalid UTF-8 in destination path".to_string())
}

pub(crate) fn get_local_path_for_attachment(att: &LessonAttachment) -> PathBuf {
    let base_dir = attachment_cache_root();

    let mut safe_name = sanitize_filename(&att.title);
    if !safe_name.contains('.')
        && let Some(ext) = Path::new(&att.url).extension().and_then(|e| e.to_str())
    {
        let clean_ext: String = ext.chars().take_while(|c| c.is_alphanumeric()).collect();
        if !clean_ext.is_empty() {
            safe_name = format!("{safe_name}.{clean_ext}");
        }
    }
    use sha2::{Digest, Sha256};
    let identity = serde_json::to_vec(&(
        crate::app::data::credentials::load("auth.account_id"),
        crate::app::data::credentials::load("auth.school_id"),
        crate::app::data::credentials::load("auth.profile_id"),
        &att.id,
        &att.url,
    ))
    .unwrap_or_default();
    base_dir
        .join(format!("{:x}", Sha256::digest(identity)))
        .join(&safe_name)
}

fn attachment_cache_root() -> PathBuf {
    #[cfg(feature = "uikit")]
    let base_dir = {
        let ns_str = objc2_foundation::NSTemporaryDirectory();
        PathBuf::from(ns_str.to_string()).join("openschool_attachments")
    };
    #[cfg(not(feature = "uikit"))]
    let base_dir = std::env::temp_dir().join("openschool_attachments");
    base_dir
}

pub(crate) fn clear_download_cache() {
    let root = attachment_cache_root();
    if let Err(error) = std::fs::remove_dir_all(&root)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        crate::ios::nslog::nslog(&format!("[Attachments] Cache cleanup failed: {error}"));
    }
}

pub(crate) fn is_attachment_downloaded(att: &LessonAttachment) -> bool {
    let p = get_local_path_for_attachment(att);
    p.exists() && std::fs::metadata(&p).map(|m| m.len() > 0).unwrap_or(false)
}

pub(crate) fn open_or_preview_attachment(state: AppState, att: &LessonAttachment) {
    use_attachment(state, att, AttachmentUse::Preview);
}

pub(crate) fn share_attachment(state: AppState, att: &LessonAttachment) {
    use_attachment(state, att, AttachmentUse::Share);
}

#[derive(Clone, Copy)]
enum AttachmentUse {
    Preview,
    Share,
}

impl AttachmentUse {
    fn present(self, path: &str) {
        match self {
            Self::Preview => native_quicklook(path),
            Self::Share => native_share(path),
        }
    }

    fn failure_message(self) -> &'static str {
        match self {
            Self::Preview => "[Attachments] Download failed",
            Self::Share => "[Attachments] Download for share failed",
        }
    }
}

/// Opens a link immediately or ensures a downloadable attachment exists
/// locally before passing it to the selected native action.
fn use_attachment(state: AppState, attachment: &LessonAttachment, use_as: AttachmentUse) {
    if attachment.is_link {
        native_open_url(&attachment.url);
        return;
    }

    let target_path = get_local_path_for_attachment(attachment);
    if is_attachment_downloaded(attachment) {
        if let Some(path) = target_path.to_str() {
            use_as.present(path);
        }
        return;
    }

    let Some(token) = crate::pages::login::auth::get_token().filter(|token| !token.is_empty())
    else {
        state
            .error_msg
            .set("http.unauthorized: session expired".into());
        return;
    };

    let attachment_id = attachment_identifier(attachment);
    if state
        .downloading_files
        .with(|downloads| downloads.contains(&attachment_id))
    {
        return;
    }
    state.downloading_files.update(|downloads| {
        downloads.insert(attachment_id.clone());
    });

    let url = attachment.url.clone();
    let ticket = crate::app::data::session::ticket();
    let panic_ticket = ticket;
    let completed_id = attachment_id.clone();
    let panic_id = attachment_id;

    crate::app::data::worker::spawn_guarded(
        "attachment-download",
        move || {
            if !ticket.is_current() {
                return;
            }
            let result = download_to_path(&token, &url, &target_path, || ticket.is_current());
            if !ticket.is_current() {
                if let Ok(path) = &result {
                    let _ = std::fs::remove_file(path);
                }
                return;
            }
            ticket.publish(move |state| {
                finish_attachment_download(state, &completed_id);
                match result {
                    Ok(path) => use_as.present(&path),
                    Err(_) => {
                        crate::ios::nslog::nslog(use_as.failure_message());
                        state.error_msg.set("attachment.download_failed".into());
                    }
                }
            });
        },
        move || {
            panic_ticket.publish(move |state| {
                finish_attachment_download(state, &panic_id);
                state.error_msg.set("attachment.download_failed".into());
            });
        },
    );
}

/// Stable per-lesson identifier used for both download de-duplication and UI
/// loading state. Some API items have no id, in which case their URL is the
/// only stable identity available.
pub(crate) fn attachment_identifier(attachment: &LessonAttachment) -> String {
    if attachment.id.is_empty() {
        attachment.url.clone()
    } else {
        attachment.id.clone()
    }
}

fn finish_attachment_download(state: AppState, attachment_id: &str) {
    state.downloading_files.update(|downloads| {
        downloads.remove(attachment_id);
    });
}

pub(crate) fn fetch_attachments_async(state: AppState, lesson_uuid: &str) {
    if lesson_uuid.is_empty() {
        return;
    }
    let uuid = lesson_uuid.to_string();

    if state.lesson_attachments.with(|m| m.contains_key(&uuid)) {
        return;
    }
    if state.attachments_loading.with(|s| s.contains(&uuid)) {
        return;
    }

    let mut loading = state.attachments_loading.get();
    loading.insert(uuid.clone());
    state.attachments_loading.set(loading);

    let token = crate::app::data::credentials::load("auth.token").unwrap_or_default();
    let school_id = crate::app::data::credentials::load("auth.school_id").unwrap_or_default();
    let class_id = crate::app::data::credentials::load("auth.class_id").unwrap_or_default();
    let profile_id = crate::app::data::credentials::load("auth.profile_id").unwrap_or_default();
    if !has_attachment_context(&token, &school_id, &class_id, &profile_id) {
        state.attachments_loading.update(|loading| {
            loading.remove(&uuid);
        });
        crate::ios::nslog::nslog("[Attachments] Missing session context for metadata fetch");
        state
            .error_msg
            .set("api.config: session context unavailable".into());
        return;
    }

    let request = crate::app::data::session::ticket();
    let panic_request = request;
    let panic_uuid = uuid.clone();
    crate::app::data::worker::spawn_guarded(
        "attachment-metadata-fetch",
        move || {
            let path = openschool_api::client::endpoints::attachments(
                &school_id,
                &class_id,
                &profile_id,
                &uuid,
            );
            crate::ios::nslog::nslog("[Attachments] Fetching attachment metadata");

            let result = openschool_api::client::blocking::build_client(&token)
                .and_then(|client| openschool_api::client::blocking::api_get_raw(&client, &path));
            match result {
                Ok(raw) => {
                    crate::ios::nslog::nslog(&format!(
                        "[Attachments] Metadata response ({} bytes)",
                        raw.len()
                    ));
                    let parsed = parse_attachments(&raw);
                    crate::ios::nslog::nslog(&format!(
                        "[Attachments] Parsed {} items",
                        parsed.len()
                    ));

                    request.publish(move |state| {
                        let mut atts = state.lesson_attachments.get();
                        atts.insert(uuid.clone(), parsed);
                        state.lesson_attachments.set(atts);

                        let mut loading = state.attachments_loading.get();
                        loading.remove(&uuid);
                        state.attachments_loading.set(loading);
                    });
                }
                Err(_) => {
                    crate::ios::nslog::nslog("[Attachments] Metadata fetch failed");
                    request.publish(move |state| {
                        let mut loading = state.attachments_loading.get();
                        loading.remove(&uuid);
                        state.attachments_loading.set(loading);
                        state.error_msg.set("attachment.fetch_failed".into());
                    });
                }
            }
        },
        move || {
            panic_request.publish(move |state| {
                let mut loading = state.attachments_loading.get();
                loading.remove(&panic_uuid);
                state.attachments_loading.set(loading);
                state.error_msg.set("attachment.fetch_failed".into());
            });
        },
    );
}

fn has_attachment_context(token: &str, school_id: &str, class_id: &str, profile_id: &str) -> bool {
    !token.is_empty() && !school_id.is_empty() && !class_id.is_empty() && !profile_id.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_only_sent_to_the_exact_https_origin() {
        for url in [
            "https://example.com/schools.by/file",
            "https://diary.e-schools.by.evil.test/file",
            "https://diary.e-schools.by@evil.test/file",
            "http://diary.e-schools.by/file",
            "https://diary.e-schools.by:8443/file",
        ] {
            assert!(
                !is_trusted_school_url(&reqwest::Url::parse(url).unwrap()),
                "{url}"
            );
        }
        assert!(is_trusted_school_url(
            &reqwest::Url::parse("https://diary.e-schools.by/file").unwrap()
        ));
    }

    #[test]
    fn attachment_metadata_requires_complete_session_context() {
        assert!(has_attachment_context(
            "token", "school", "class", "profile"
        ));
        for context in [
            ("", "school", "class", "profile"),
            ("token", "", "class", "profile"),
            ("token", "school", "", "profile"),
            ("token", "school", "class", ""),
        ] {
            assert!(!has_attachment_context(
                context.0, context.1, context.2, context.3
            ));
        }
    }

    #[test]
    fn downloaded_files_are_confined_to_the_school_https_origin() {
        for url in [
            "https://diary.e-schools.by/file",
            "https://diary.e-schools.by:443/file",
        ] {
            assert!(is_trusted_school_url(&reqwest::Url::parse(url).unwrap()));
        }
        for url in [
            "http://diary.e-schools.by/file",
            "https://files.e-schools.by/file",
            "https://diary.e-schools.by.evil.test/file",
            "https://diary.e-schools.by@evil.test/file",
        ] {
            assert!(
                !is_trusted_school_url(&reqwest::Url::parse(url).unwrap()),
                "{url}"
            );
        }
    }

    #[test]
    fn identically_named_attachments_do_not_share_a_file() {
        let a = LessonAttachment {
            id: "a".into(),
            title: "Задание.pdf".into(),
            url: "https://diary.e-schools.by/a".into(),
            is_link: false,
            file_size: None,
        };
        let mut b = a.clone();
        b.id = "b".into();
        b.url = "https://diary.e-schools.by/b".into();
        assert_ne!(
            get_local_path_for_attachment(&a),
            get_local_path_for_attachment(&b)
        );
        assert_eq!(
            get_local_path_for_attachment(&a),
            get_local_path_for_attachment(&a)
        );
    }

    #[test]
    fn attachment_identifier_uses_id_then_url() {
        let with_id = LessonAttachment {
            id: "server-id".into(),
            title: "file".into(),
            url: "https://diary.e-schools.by/file".into(),
            is_link: false,
            file_size: None,
        };
        assert_eq!(attachment_identifier(&with_id), "server-id");

        let without_id = LessonAttachment {
            id: String::new(),
            ..with_id
        };
        assert_eq!(
            attachment_identifier(&without_id),
            "https://diary.e-schools.by/file"
        );
    }
}
