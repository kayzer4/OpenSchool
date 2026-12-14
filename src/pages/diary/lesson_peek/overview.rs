//! Formatting helpers for the lesson detail overview.

use crate::app::format;
use crate::res;

pub(super) fn time_range(start_time: &str, end_time: Option<&str>) -> String {
    let start = format::strip_seconds(start_time);
    end_time
        .map(|end| format!("{} – {}", start, format::strip_seconds(end)))
        .unwrap_or(start)
}

pub(super) fn number_label(number: u32) -> String {
    if day::locale().get_untracked().starts_with("en") {
        format!("{} {number}", res::str::lesson_number().format())
    } else {
        format!("{number} {}", res::str::lesson_number().format())
    }
}

#[cfg(test)]
mod tests {
    use super::time_range;

    #[test]
    fn time_range_omits_seconds_and_handles_missing_end_time() {
        assert_eq!(time_range("08:15:00", Some("09:00:30")), "08:15 – 09:00");
        assert_eq!(time_range("08:15:00", None), "08:15");
    }
}
