use day::prelude::Color;

use crate::app::preferences::colors;

/// Locales the app ships strings for. Date names used to be Russian-only, so the
/// diary showed Russian weekdays and months even in the English or Belarusian
/// interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lang {
    Ru,
    Be,
    En,
}

fn lang_for_tag(tag: &str) -> Lang {
    let tag = tag.to_ascii_lowercase();
    if tag.starts_with("en") {
        Lang::En
    } else if tag.starts_with("be") {
        Lang::Be
    } else {
        Lang::Ru
    }
}

fn current_lang() -> Lang {
    lang_for_tag(&day::locale().get_untracked())
}

const WEEKDAY_SHORT: [[&str; 7]; 3] = [
    // Ru
    ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
    // Be
    ["Пн", "Аў", "Ср", "Чц", "Пт", "Сб", "Нд"],
    // En
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
];

const WEEKDAY_NAME: [[&str; 7]; 3] = [
    [
        "Понедельник",
        "Вторник",
        "Среда",
        "Четверг",
        "Пятница",
        "Суббота",
        "Воскресенье",
    ],
    [
        "Панядзелак",
        "Аўторак",
        "Серада",
        "Чацвер",
        "Пятніца",
        "Субота",
        "Нядзеля",
    ],
    [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ],
];

const MONTH_GENITIVE: [[&str; 12]; 3] = [
    [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ],
    [
        "студзеня",
        "лютага",
        "сакавіка",
        "красавіка",
        "мая",
        "чэрвеня",
        "ліпеня",
        "жніўня",
        "верасня",
        "кастрычніка",
        "лістапада",
        "снежня",
    ],
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
];

const MILLIS_PER_DAY: u64 = 86_400_000;
const DATE_MIDDAY_OFFSET_MS: u64 = 12 * 3_600_000;

fn slot(lang: Lang) -> usize {
    match lang {
        Lang::Ru => 0,
        Lang::Be => 1,
        Lang::En => 2,
    }
}

fn weekday_index(dow: u32) -> usize {
    // 1 = Monday .. 7 = Sunday
    (dow.clamp(1, 7) - 1) as usize
}

pub fn weekday_short(dow: u32) -> &'static str {
    weekday_short_in(current_lang(), dow)
}

fn weekday_short_in(lang: Lang, dow: u32) -> &'static str {
    WEEKDAY_SHORT[slot(lang)][weekday_index(dow)]
}

pub fn weekday_name(dow: u32) -> &'static str {
    weekday_name_in(current_lang(), dow)
}

fn weekday_name_in(lang: Lang, dow: u32) -> &'static str {
    WEEKDAY_NAME[slot(lang)][weekday_index(dow)]
}

fn month_name_in(lang: Lang, month: u8) -> &'static str {
    let idx = (month.clamp(1, 12) - 1) as usize;
    MONTH_GENITIVE[slot(lang)][idx]
}

/// Lesson dates are stored at a day boundary. Shift to local midday before
/// converting so a boundary timestamp stays in the intended school day.
fn calendar_day(ts: u64) -> day::datetime::DayDate {
    let epoch_days = ((ts + DATE_MIDDAY_OFFSET_MS) / MILLIS_PER_DAY) as i64;
    day::datetime::DayDate::from_epoch_days(epoch_days)
}

fn weekday_from_timestamp(ts: u64, fallback: u32) -> u32 {
    let epoch_days = ((ts + DATE_MIDDAY_OFFSET_MS) / MILLIS_PER_DAY) as i64;
    let calculated = ((epoch_days + 3) % 7 + 1) as u32;
    if (1..=7).contains(&calculated) {
        calculated
    } else {
        fallback
    }
}

pub fn format_date_short(ts: u64) -> String {
    let d = calendar_day(ts);
    format!("{}.{:02}", d.day, d.month)
}

pub fn format_date_header(dow: u32, ts: u64) -> String {
    let dow_name = weekday_name(weekday_from_timestamp(ts, dow));
    format!("{}, {}", dow_name, format_date_short(ts))
}

pub fn format_date_full(dow: u32, ts: u64) -> String {
    format_date_full_in(current_lang(), dow, ts)
}

fn format_date_full_in(lang: Lang, dow: u32, ts: u64) -> String {
    let dow_name = weekday_name_in(lang, weekday_from_timestamp(ts, dow));
    let d = calendar_day(ts);
    let month_name = month_name_in(lang, d.month);
    if lang == Lang::En {
        format!("{dow_name}, {month_name} {}", d.day)
    } else {
        format!("{}, {} {}", dow_name, d.day, month_name)
    }
}

pub fn today_dow() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    weekday_at(secs)
}

fn weekday_at(secs: u64) -> u32 {
    let epoch_days = ((secs + 3 * 3600) / 86_400) as i64;
    (((epoch_days + 3) % 7 + 1) as u32).clamp(1, 7)
}

pub fn grade_color(mark: &str) -> Color {
    match mark.trim().parse::<u32>() {
        Ok(9..=10) => colors::GRADE_EXCELLENT,
        Ok(7..=8) => colors::GRADE_GOOD,
        Ok(5..=6) => colors::GRADE_SATISFACTORY,
        Ok(3..=4) => colors::GRADE_POOR,
        Ok(1..=2) => colors::GRADE_FAILING,
        _ => colors::GRAY_400,
    }
}

pub fn avg_grade_color(avg: f64) -> Color {
    if avg >= 8.5 {
        colors::GRADE_EXCELLENT
    } else if avg >= 6.5 {
        colors::GRADE_GOOD
    } else if avg >= 4.5 {
        colors::GRADE_SATISFACTORY
    } else if avg >= 2.5 {
        colors::GRADE_POOR
    } else {
        colors::GRADE_FAILING
    }
}

pub fn parse_marks(mark_str: &str) -> Vec<f64> {
    let mut result = Vec::new();
    for part in mark_str.split(['/', ',', ';', ' ', '(', ')']) {
        let trimmed = part.trim();
        if let Ok(val) = trimmed.parse::<f64>()
            && (1.0..=10.0).contains(&val)
        {
            result.push(val);
        }
    }
    result
}

pub fn strip_seconds(t: &str) -> String {
    t.get(..5).unwrap_or(t).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minsk_weekday_changes_at_local_midnight() {
        let monday = 20_766 * 86_400;
        assert_eq!(weekday_at(monday + 12 * 3600), 1); // 15:00 Monday
        assert_eq!(weekday_at(monday + 21 * 3600 - 1), 1);
        assert_eq!(weekday_at(monday + 21 * 3600), 2);
    }

    #[test]
    fn weekday_names_follow_the_interface_locale() {
        assert_eq!(weekday_name_in(Lang::Ru, 1), "Понедельник");
        assert_eq!(weekday_name_in(Lang::Be, 1), "Панядзелак");
        assert_eq!(weekday_name_in(Lang::En, 1), "Monday");
        assert_eq!(weekday_short_in(Lang::En, 7), "Sun");
        assert_eq!(weekday_short_in(Lang::Be, 7), "Нд");
    }

    #[test]
    fn english_dates_do_not_contain_russian_month_names() {
        let january_12 = 20_000 * 86_400;
        let ru = format_date_full_in(Lang::Ru, 1, january_12);
        let en = format_date_full_in(Lang::En, 1, january_12);
        assert!(ru.contains("января"), "ru date was {ru}");
        assert!(en.contains("January"), "en date was {en}");
        assert!(
            !en.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            "english date still had cyrillic: {en}"
        );
    }

    #[test]
    fn locale_tags_map_to_shipped_languages() {
        assert_eq!(lang_for_tag("en-GB"), Lang::En);
        assert_eq!(lang_for_tag("be"), Lang::Be);
        assert_eq!(lang_for_tag("ru-RU"), Lang::Ru);
        assert_eq!(lang_for_tag("de"), Lang::Ru);
    }
}
