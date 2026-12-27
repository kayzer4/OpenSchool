//! Blocking API loaders used by the diary coordinator.
//!
//! This module deliberately contains no reactive state changes. It fetches and
//! normalizes the authenticated diary payload; the parent module decides how
//! to publish it and how to handle stale responses.

use super::calendar::{academic_year, find_current_week, now_ms};
use super::marks::parse_final_marks;
use crate::pages::login::auth;
use openschool_api::client::{blocking, endpoints};
use openschool_api::entities::*;
use std::collections::HashMap;

pub(crate) struct Loaded {
    pub(crate) user: UserInfo,
    pub(crate) child_idx: usize,
    pub(crate) school: String,
    pub(crate) profile: String,
    pub(crate) name: String,
    pub(crate) school_name: String,
    pub(crate) class: Class,
    pub(crate) weeks: Vec<WeekActivity>,
    pub(crate) periods: Vec<TimeActivity>,
    pub(crate) current: Option<(usize, Vec<DaySchedule>)>,
    pub(crate) bells: Option<Vec<BellTime>>,
    pub(crate) timetable: Option<Vec<TimetableDay>>,
    pub(crate) teachers: Option<Vec<SubjectWithTeacher>>,
    pub(crate) finals: Option<crate::app::FinalMarks>,
    pub(crate) partial_error: Option<String>,
}

pub(crate) fn fetch_all(
    token: &str,
    selected: usize,
    stored_profile: &str,
) -> Result<Loaded, String> {
    // The initial diary load can happen before the minute-based background
    // refresh wakes up. Never send an already-expired access token on that
    // first request; recover the remembered session first.
    let active_token = if auth::token_is_expiring(token) {
        auth::try_refresh_token().ok_or("auth.session_refresh_failed")?
    } else {
        token.to_string()
    };
    let mut client = blocking::build_client(&active_token).map_err(String::from)?;
    let user = match blocking::get_user_me(&client) {
        Ok(user) => user,
        Err(error) if error.is_unauthorized() => {
            crate::ios::nslog::nslog(&format!(
                "[Auth] authenticated request rejected ({}); attempting session recovery",
                error.kind().code()
            ));
            let token = auth::try_refresh_token().ok_or("auth.session_refresh_failed")?;
            client = blocking::build_client(&token).map_err(String::from)?;
            blocking::get_user_me(&client)?
        }
        Err(error) if error.kind() == openschool_api::ApiErrorKind::Forbidden => {
            crate::ios::nslog::nslog("[Auth] authenticated request returned 403; forcing full sign-in");
            let token = auth::force_remembered_sign_in().ok_or("auth.session_refresh_failed")?;
            client = blocking::build_client(&token).map_err(String::from)?;
            blocking::get_user_me(&client)?
        }
        Err(error) => return Err(error.to_string()),
    };

    let children = user.children();
    let child_idx = children
        .iter()
        .position(|child| child.profile_id == stored_profile)
        .unwrap_or(selected.min(children.len().saturating_sub(1)));
    let (school, profile, name, school_name) = if user.is_parent() {
        let child = children
            .get(child_idx)
            .ok_or("api.unexpected: account has no students")?;
        let name = blocking::get_school_by_id(&client, &child.school_id)
            .ok()
            .flatten()
            .and_then(|school| school.short_name.or(school.short_name_be))
            .unwrap_or_else(|| user.school_name.clone());
        (
            child.school_id.clone(),
            child.profile_id.clone(),
            child.full_name.clone(),
            name,
        )
    } else {
        (
            user.school_id.clone(),
            user.profile_id.clone(),
            user.full_name.clone(),
            user.school_name.clone(),
        )
    };

    let year = blocking::api_get::<SchoolYear>(&client, endpoints::SCHOOL_YEAR).ok();
    let today = day::datetime::DayDate::today();
    let (start, end) = year
        .as_ref()
        .map(|year| (year.start_year, year.end_year))
        .unwrap_or_else(|| academic_year(today.year as u32, today.month as u32));
    let body = serde_json::json!({
        "school_period": year.as_ref().map(|year| &year.uuid),
        "from": format!("01.09.{start:04}"),
        "to": format!("31.05.{end:04}"),
    });
    let classes =
        blocking::api_post::<ClassesByDate>(&client, &endpoints::classes(&school, &profile), &body)
            .map(|classes| classes.classes)
            .or_else(|_| {
                blocking::api_get::<Vec<Class>>(&client, &endpoints::classes(&school, &profile))
            })?;
    let class = classes
        .into_iter()
        .next()
        .ok_or("api.unexpected: class not found")?;
    let weeks = blocking::api_get::<Vec<WeekActivity>>(&client, endpoints::WEEK_ACTIVITIES)?;
    let periods = blocking::api_get::<Vec<TimeActivity>>(&client, endpoints::TIME_ACTIVITIES)
        .unwrap_or_default();

    let mut partial_error = None;
    let current = find_current_week(&weeks, now_ms()).and_then(|idx| {
        match fetch_week(&client, &school, &class.uuid, &profile, &weeks[idx].uuid) {
            Ok(days) => Some((idx, days)),
            Err(error) => {
                partial_error = Some(error);
                None
            }
        }
    });
    let mut optional = |error: String| {
        if partial_error.is_none() {
            partial_error = Some(error);
        }
    };
    let mut take_error = |error: openschool_api::ApiError| optional(error.to_string());
    let bells = blocking::api_get::<Vec<BellSchedule>>(&client, &endpoints::bells(&school))
        .map(|values| {
            values
                .into_iter()
                .next()
                .and_then(|schedule| schedule.days_of_week.into_iter().next())
                .map(|day| day.time_of_bells)
                .unwrap_or_default()
        })
        .map_err(&mut take_error)
        .ok();
    let timetable =
        blocking::api_get::<Vec<Timetable>>(&client, &endpoints::timetable(&school, &class.uuid))
            .map(|values| {
                values
                    .into_iter()
                    .next()
                    .map(|timetable| timetable.days_of_week)
                    .unwrap_or_default()
            })
            .map_err(&mut take_error)
            .ok();
    let teachers = blocking::api_get::<Vec<SubjectWithTeacher>>(
        &client,
        &endpoints::subjects(&school, &profile, &class.uuid),
    )
    .map_err(&mut take_error)
    .ok();
    let titles: HashMap<String, String> = teachers
        .as_ref()
        .map(|values| {
            values
                .iter()
                .map(|subject| (subject.id.clone(), subject.subject_title.clone()))
                .collect()
        })
        .unwrap_or_default();
    let finals = if titles.is_empty() {
        None
    } else {
        blocking::api_get_raw(
            &client,
            &endpoints::final_marks(&school, &class.uuid, &profile),
        )
        .map_err(&mut take_error)
        .ok()
        .and_then(|raw| parse_final_marks(&raw, &titles))
    };

    Ok(Loaded {
        user,
        child_idx,
        school,
        profile,
        name,
        school_name,
        class,
        weeks,
        periods,
        current,
        bells,
        timetable,
        teachers,
        finals,
        partial_error,
    })
}

pub(crate) fn fetch_week(
    client: &reqwest::blocking::Client,
    school: &str,
    class: &str,
    profile: &str,
    week: &str,
) -> Result<Vec<DaySchedule>, String> {
    blocking::api_get(client, &endpoints::lessons(school, class, profile, week))
        .map_err(|error| error.to_string())
}
