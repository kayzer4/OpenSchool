//! JSON normalization for lesson attachments and external links.

use super::LessonAttachment;

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub(crate) fn parse_attachments(raw_json: &str) -> Vec<LessonAttachment> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return Vec::new();
    };

    let mut attachments = Vec::new();
    match &value {
        serde_json::Value::Array(items) => {
            attachments.extend(items.iter().filter_map(|item| parse_item(item, false)));
        }
        serde_json::Value::Object(map) => {
            for key in ["attachments", "files", "items"] {
                if let Some(serde_json::Value::Array(items)) = map.get(key) {
                    attachments.extend(items.iter().filter_map(|item| parse_item(item, false)));
                }
            }
            if let Some(serde_json::Value::Array(items)) = map.get("links") {
                attachments.extend(items.iter().filter_map(|item| parse_item(item, true)));
            }
            if attachments.is_empty()
                && let Some(item) = parse_item(&value, false)
            {
                attachments.push(item);
            }
        }
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => {}
    }
    attachments
}

fn parse_item(item: &serde_json::Value, default_is_link: bool) -> Option<LessonAttachment> {
    let id = item
        .get("id")
        .or_else(|| item.get("uuid"))
        .and_then(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .or_else(|| value.as_i64().map(|number| number.to_string()))
        })
        .unwrap_or_default();
    let title = [
        "title",
        "name",
        "file_name",
        "filename",
        "original_filename",
        "description",
    ]
    .iter()
    .find_map(|key| item.get(*key).and_then(serde_json::Value::as_str))
    .unwrap_or_default();
    let raw_url = [
        "url",
        "file_url",
        "file",
        "link",
        "download_url",
        "href",
        "src",
        "path",
    ]
    .iter()
    .find_map(|key| item.get(*key).and_then(serde_json::Value::as_str))
    .unwrap_or_default();
    if raw_url.is_empty() && title.is_empty() {
        return None;
    }

    let mut is_link = default_is_link;
    match item.get("type").and_then(serde_json::Value::as_str) {
        Some("link" | "url") => is_link = true,
        Some("file" | "attachment") => is_link = false,
        _ => {}
    }
    if item
        .get("is_link")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        is_link = true;
    }
    let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
        raw_url.to_owned()
    } else if raw_url.starts_with('/') {
        format!("https://diary.e-schools.by{raw_url}")
    } else if raw_url.is_empty() {
        String::new()
    } else {
        format!("https://diary.e-schools.by/{raw_url}")
    };
    let title = if title.trim().is_empty() {
        url.split('/')
            .next_back()
            .filter(|part| !part.is_empty())
            .map(|part| {
                urlencoding::decode(part)
                    .map(std::borrow::Cow::into_owned)
                    .unwrap_or_else(|_| part.to_owned())
            })
            .unwrap_or_else(|| crate::res::str::lesson_file_fallback().format())
    } else {
        title.trim().to_owned()
    };
    let file_size = ["file_size", "size", "bytes"]
        .iter()
        .find_map(|key| item.get(*key).and_then(serde_json::Value::as_u64))
        .map(format_size);

    Some(LessonAttachment {
        id,
        title,
        url,
        is_link,
        file_size,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_attachments;

    #[test]
    fn normalizes_nested_files_and_links() {
        let parsed = parse_attachments(
            r#"{"files":[{"id":7,"file_name":"plan.pdf","path":"/files/plan.pdf","bytes":2048}],"links":[{"title":"Portal","url":"https://example.test","type":"link"}]}"#,
        );

        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "7");
        assert_eq!(parsed[0].title, "plan.pdf");
        assert_eq!(parsed[0].file_size.as_deref(), Some("2.0 KB"));
        assert!(!parsed[0].is_link);
        assert!(parsed[1].is_link);
    }

    #[test]
    fn derives_a_title_from_the_encoded_url() {
        let parsed = parse_attachments(r#"[{"url":"/files/%D0%BE%D1%82%D1%87%D1%91%D1%82.pdf"}]"#);
        assert_eq!(parsed[0].title, "отчёт.pdf");
    }

    #[test]
    fn malformed_or_empty_values_are_ignored() {
        assert!(parse_attachments("not json").is_empty());
        assert!(parse_attachments(r#"[{"title":"","url":""}]"#).is_empty());
    }
}
