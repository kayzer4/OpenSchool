use super::serde_helpers::{
    flexible_bool, flexible_u32, flexible_u64, null_string, optional_null_string,
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LessonMark {
    #[serde(default, deserialize_with = "optional_null_string")]
    pub mark: Option<String>,
    #[serde(default, deserialize_with = "optional_null_string")]
    pub kind: Option<String>,
    #[serde(default, deserialize_with = "optional_null_string")]
    pub comment: Option<String>,
    #[serde(default, deserialize_with = "optional_null_string")]
    pub author: Option<String>,
    #[serde(default, deserialize_with = "optional_null_string")]
    pub uuid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LessonSlot {
    #[serde(
        default,
        deserialize_with = "null_string",
        alias = "uuid",
        alias = "id"
    )]
    pub lesson_uuid: String,
    #[serde(default, deserialize_with = "null_string")]
    pub lesson_template_id: String,
    #[serde(default, deserialize_with = "null_string")]
    pub subject_id: String,
    #[serde(default, deserialize_with = "null_string")]
    pub subject_title: String,
    #[serde(default, deserialize_with = "null_string")]
    pub teacher_id: String,
    #[serde(rename = "type")]
    #[serde(default)]
    pub lesson_type: Option<String>,
    #[serde(default, deserialize_with = "flexible_u32")]
    pub number: u32,
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default)]
    pub homework: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default, deserialize_with = "null_string")]
    pub start_time: String,
    #[serde(
        default,
        deserialize_with = "flexible_bool",
        alias = "has_attachments",
        alias = "has_attachment",
        alias = "hasAttachments",
        alias = "has_files",
        alias = "has_links",
        alias = "hasAttachmentsOrLinks"
    )]
    pub has_attachments_or_links: bool,
    #[serde(default)]
    pub homework_source_id: Option<serde_json::Value>,
    #[serde(default)]
    pub lesson_mark: Option<LessonMark>,
    #[serde(default)]
    pub substitution: Option<serde_json::Value>,
    #[serde(default)]
    pub attachments: Option<serde_json::Value>,
    #[serde(default)]
    pub files: Option<serde_json::Value>,
    #[serde(default)]
    pub links: Option<serde_json::Value>,
}

impl LessonSlot {
    pub fn has_attachments(&self) -> bool {
        if self.has_attachments_or_links {
            return true;
        }
        if let Some(att) = &self.attachments {
            if let Some(arr) = att.as_array() {
                if !arr.is_empty() {
                    return true;
                }
            } else if !att.is_null() && att.as_bool() != Some(false) {
                return true;
            }
        }
        if let Some(f) = &self.files {
            if let Some(arr) = f.as_array() {
                if !arr.is_empty() {
                    return true;
                }
            } else if !f.is_null() && f.as_bool() != Some(false) {
                return true;
            }
        }
        if let Some(l) = &self.links {
            if let Some(arr) = l.as_array() {
                if !arr.is_empty() {
                    return true;
                }
            } else if !l.is_null() && l.as_bool() != Some(false) {
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaySchedule {
    #[serde(deserialize_with = "flexible_u32")]
    pub day_of_week: u32,
    #[serde(deserialize_with = "flexible_u64")]
    pub date: u64,
    pub slots: Vec<LessonSlot>,
}

#[cfg(test)]
mod tests {
    use super::{DaySchedule, LessonMark};

    #[test]
    fn lesson_marks_accept_string_and_numeric_values() {
        let numeric: LessonMark =
            serde_json::from_str(r#"{"mark": 9, "uuid": 123}"#).expect("numeric mark");
        let text: LessonMark = serde_json::from_str(r#"{"mark": "8/10"}"#).expect("text mark");
        let absent: LessonMark = serde_json::from_str(r#"{"mark": null}"#).expect("null mark");

        assert_eq!(numeric.mark.as_deref(), Some("9"));
        assert_eq!(numeric.uuid.as_deref(), Some("123"));
        assert_eq!(text.mark.as_deref(), Some("8/10"));
        assert_eq!(absent.mark, None);
    }

    #[test]
    fn schedule_accepts_numeric_fields_as_strings() {
        let schedule: DaySchedule = serde_json::from_str(
            r#"{"day_of_week":"1","date":"1735689600000","slots":[{"number":"3"}]}"#,
        )
        .expect("schedule with string numbers");

        assert_eq!(schedule.day_of_week, 1);
        assert_eq!(schedule.date, 1_735_689_600_000);
        assert_eq!(schedule.slots[0].number, 3);

        assert!(
            serde_json::from_str::<DaySchedule>(r#"{"day_of_week":"Monday","date":0,"slots":[]}"#)
                .is_err()
        );
    }
}
