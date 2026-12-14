//! Relative API routes used by the blocking client and authentication flow.
//!
//! Route construction stays centralized here so callers cannot drift into
//! hand-written URLs. Dynamic query values are encoded at the boundary before
//! they reach [`super::blocking::validate_and_build_url`].

pub const AUTH_ME: &str = "/api/v1/admin/auth/me";
pub const LOGIN_STUDENT: &str = "/api/v1/admin/auth/login/student";
pub const LOGIN_PARENT: &str = "/api/v1/auth/login/parent";
pub const AUTH_LOGIN: &str = "/api/v1/auth/login";
pub const AUTH_REFRESH: &str = "/api/v1/auth/refresh";
pub const IC_LOGIN: &str = "/api/ic/login";

fn path_segment(value: &str) -> String {
    urlencoding::encode(value).into_owned()
}

pub fn data_for_login(uuid: &str) -> String {
    format!("/api/v1/admin/auth/data_for_login/{}", path_segment(uuid))
}

pub fn auth_callback(code: &str) -> String {
    format!(
        "/api/v1/admin/auth/callback?code={}",
        urlencoding::encode(code)
    )
}

pub fn auth_login(token: &str) -> String {
    format!("{AUTH_LOGIN}?token={}", urlencoding::encode(token))
}

pub fn parent_details(parent_uuid: &str) -> String {
    format!(
        "/api/v1/admin/schools/parents/{}",
        path_segment(parent_uuid)
    )
}

pub fn change_temp_password(parent_uuid: &str) -> String {
    format!(
        "/api/v1/admin/schools/parents/{}/change/temppassword",
        path_segment(parent_uuid)
    )
}

pub fn change_password(parent_uuid: &str) -> String {
    format!(
        "/api/v1/admin/schools/parents/{}/change/password",
        path_segment(parent_uuid)
    )
}

pub const FORGOT_PASSWORD: &str = "/api/v1/admin/schools/parents/forgot-password";
pub const RESET_PASSWORD: &str = "/api/v1/admin/schools/parents/reset-password";
pub const RESET_PASSWORD_VALIDATE: &str = "/api/v1/admin/schools/parents/reset-password/validate";

pub fn child_representative(parent_uuid: &str) -> String {
    format!(
        "/api/v1/institution/child_representatives/{}",
        path_segment(parent_uuid)
    )
}

pub const INSTITUTION_SCHOOLS: &str = "/api/v1/institution/schools";

pub fn school_by_id(school_id: &str) -> String {
    let query = serde_json::json!({
        "expr": {
            "units": [{
                "field": "uuid",
                "operator": "EQUAL",
                "operands": [school_id]
            }],
            "operator": "AND"
        }
    });
    format!(
        "/api/v1/institution/schools?q={}",
        urlencoding::encode(&query.to_string())
    )
}

pub const SCHOOL_YEAR: &str = "/api/v1/education/diary/school_year";
pub const TIME_ACTIVITIES: &str = "/api/v1/education/diary/time_activities";
pub const WEEK_ACTIVITIES: &str = "/api/v1/education/diary/time_activities/week_activities";

pub fn classes(school_id: &str, profile_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/students/{}/classes",
        path_segment(school_id),
        path_segment(profile_id)
    )
}

pub fn lessons(school_id: &str, class_id: &str, profile_id: &str, week_uuid: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/lessons?week_activity_uuid={}",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id),
        urlencoding::encode(week_uuid)
    )
}

pub fn attachments(school_id: &str, class_id: &str, profile_id: &str, lesson_uuid: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/lessons/{}/attachments_and_links",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id),
        path_segment(lesson_uuid)
    )
}

pub fn final_marks(school_id: &str, class_id: &str, profile_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/final/whole",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id)
    )
}

pub fn diary_signatures_weekly(school_id: &str, class_id: &str, profile_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/diary_signatures/weekly",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id)
    )
}

pub fn diary_signatures_weekly_activity(
    school_id: &str,
    class_id: &str,
    profile_id: &str,
    activity_id: &str,
) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/diary_signatures/weekly/activities/{}",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id),
        path_segment(activity_id)
    )
}

pub fn diary_signatures_final(
    school_id: &str,
    class_id: &str,
    profile_id: &str,
    period_uuid: &str,
) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/diary_signatures/final/activities/{}",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id),
        path_segment(period_uuid)
    )
}

pub fn educational_subjects(school_id: &str, class_id: &str, profile_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/educational_subjects",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id)
    )
}

pub fn subjects(school_id: &str, profile_id: &str, class_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/students/{}/classes/{}/subjects",
        path_segment(school_id),
        path_segment(profile_id),
        path_segment(class_id)
    )
}

pub fn employee_fio(school_id: &str, employee_uuid: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/employees/{}/fio",
        path_segment(school_id),
        path_segment(employee_uuid)
    )
}

pub fn bells(school_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/bells/whole",
        path_segment(school_id)
    )
}

pub fn timetable(school_id: &str, class_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/timetables/whole",
        path_segment(school_id),
        path_segment(class_id)
    )
}

pub fn timetable_by_level(school_id: &str, level: u32) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/levels/{level}/timetables/whole",
        path_segment(school_id)
    )
}

pub fn master_messages(school_id: &str, class_id: &str, profile_id: &str) -> String {
    format!(
        "/api/v1/education/diary/schools/{}/classes/{}/students/{}/master_messages",
        path_segment(school_id),
        path_segment(class_id),
        path_segment(profile_id)
    )
}

pub const OAUTH_URL: &str = "https://oauth.rios.unibel.by";
pub const CLIENT_ID: &str = "oauth_diary_echools";
pub const REDIRECT_URI: &str = "https://diary.e-schools.by/api/v1/admin/auth/callback";
pub const SCOPE: &str = "openid profile offline_access organization.write person.write person.write.all person.read persons.read dictionaries.read organization.read";

#[cfg(test)]
mod tests {
    use super::{auth_callback, auth_login, lessons, parent_details, school_by_id};

    #[test]
    fn oauth_callback_code_is_query_encoded() {
        assert_eq!(
            auth_callback("a+b&c=d"),
            "/api/v1/admin/auth/callback?code=a%2Bb%26c%3Dd"
        );
    }

    #[test]
    fn login_token_is_query_encoded() {
        assert_eq!(
            auth_login("abc+/= &"),
            "/api/v1/auth/login?token=abc%2B%2F%3D%20%26"
        );
    }

    #[test]
    fn dynamic_path_and_query_values_are_encoded() {
        assert_eq!(
            parent_details("parent/id?next"),
            "/api/v1/admin/schools/parents/parent%2Fid%3Fnext"
        );
        assert_eq!(
            lessons("school/id", "class?", "profile&", "week/value"),
            "/api/v1/education/diary/schools/school%2Fid/classes/class%3F/students/profile%26/lessons?week_activity_uuid=week%2Fvalue"
        );
        let query = school_by_id("school\"id&next");
        assert!(query.contains("school%5C%22id%26next"), "{query}");
    }
}
