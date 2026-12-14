//! Diary data coordinator.
//!
//! This module owns request tickets, cache hydration, week navigation and
//! loading-state transitions. Mark aggregation lives in [`marks`], calendar
//! calculations in [`calendar`], and note persistence in [`notes`]. Keeping
//! those concerns separate makes asynchronous state changes easier to audit.

use crate::app::data::cache;
use crate::app::data::session;
use crate::app::{AppState, ConnStatus, FinalMarks};
use crate::ios::nslog;
use crate::pages::login::auth;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

mod calendar;
mod loader;
mod marks;
mod marks_loader;
mod notes;
mod types;
mod week_loader;
use calendar::{find_current_week, now_ms, week_quarters};
use loader::{Loaded, fetch_all, fetch_week};
use marks::rebuild_marks;
pub(crate) use marks::{extract_marks_dated, extract_marks_for_quarter, quarter_week_indices};
pub(crate) use marks_loader::{load_quarter, load_year};
pub(crate) use notes::{delete_note, get_note, load_notes_map, save_note};
use types::{Marks, WeekCache};
pub(crate) use week_loader::{load_week, prefetch_week};

static LOAD_REQUEST: AtomicU64 = AtomicU64::new(0);
static RESPONSE_ORDER: AtomicU64 = AtomicU64::new(0);
static LATEST_WEEK: LazyLock<Mutex<HashMap<String, u64>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn response_order() -> u64 {
    RESPONSE_ORDER.fetch_add(1, Ordering::AcqRel) + 1
}

fn accept_week(uuid: &str, order: u64) -> bool {
    // A panic in an earlier worker must not leave all later diary responses
    // permanently rejected because the ordering mutex is poisoned.
    let mut latest = LATEST_WEEK.lock().unwrap_or_else(|poisoned| {
        nslog::nslog("[Diary] recovered poisoned response-order mutex");
        poisoned.into_inner()
    });
    let current = latest.entry(uuid.to_string()).or_default();
    if order < *current {
        return false;
    }
    *current = order;
    true
}

fn restore_cache(state: AppState) {
    if let Some(weeks) = cache::load_json("all_weeks") {
        state.all_weeks.set(weeks);
    }
    if let Some(periods) = cache::load_json("time_activities") {
        state.time_activities.set(periods);
    }
    state.week_quarters.set(week_quarters(
        &state.all_weeks.get(),
        &state.time_activities.get(),
    ));
    if let Some(wc) = cache::load_json("week_cache") {
        state.week_cache.set(wc);
    }
    if let Some(idx) = find_current_week(&state.all_weeks.get(), now_ms()) {
        select_week(state, idx);
        state.lessons.set(
            state
                .week_cache
                .with(|c| c.get(&(idx as i32)).cloned().unwrap_or_default()),
        );
    }
    if let Some(v) = cache::load_json("bell_times") {
        state.bell_times.set(v);
    }
    if let Some(v) = cache::load_json("timetable_days") {
        state.timetable_days.set(v);
    }
    if let Some(v) = cache::load_json("subjects_teachers") {
        state.subjects_teachers.set(v);
    }
    if let Some(v) = cache::load_json("final_marks") {
        state.final_marks.set(v);
    }
    if let Some(v) = cache::load("user_full_name") {
        state.full_name.set(v);
    }
    if let Some(v) = cache::load("user_school_name") {
        state.school_name.set(v);
    }
    state.lesson_notes.set(notes::load_notes_map());
    rebuild_marks(state);
}

fn select_week(state: AppState, idx: usize) {
    state.current_week_index.set(idx as i32);
    if let Some(w) = state.all_weeks.with(|w| w.get(idx).cloned()) {
        state.current_week.set(w.summary);
    }
    if let Some(q) = state.week_quarters.with(|q| q.get(idx).copied().flatten()) {
        state.current_quarter.set(q);
    }
}

pub fn clear_data(state: AppState) {
    state.full_name.set(String::new());
    state.school_name.set(String::new());
    state.class_label.set(String::new());
    state.is_graduating.set(false);
    state.lessons.set(Vec::new());
    state.all_weeks.set(Vec::new());
    state.time_activities.set(Vec::new());
    state.week_quarters.set(Vec::new());
    state.current_week.set(String::new());
    state.current_week_index.set(0);
    state.current_quarter.set(0);
    state.week_cache.set(HashMap::new());
    marks_loader::reset(state);
    state.year_quarter_data.set(Vec::new());
    state.final_marks.set(FinalMarks::new());
    state.bell_times.set(Vec::new());
    state.timetable_days.set(Vec::new());
    state.subjects_teachers.set(Vec::new());
    state.lesson_notes.set(HashMap::new());
    state.lesson_attachments.set(HashMap::new());
    state.attachments_loading.set(Default::default());
    state.downloading_files.set(Default::default());
    state.active_lesson_peek.set(None);
    crate::pages::diary::grade_peek::close();
    state.show_network_modal.set(None);
    state.loading.set(false);
    state.lessons_loading.set(false);
    state.marks_loading.set(false);
    state.schedule_loading.set(false);
    state.teachers_loading.set(false);
    state.error_msg.set(String::new());
    state.conn_status.set(ConnStatus::Idle);
}

fn finish_load_flags(state: AppState) {
    state.loading.set(false);
    state.lessons_loading.set(false);
    state.schedule_loading.set(false);
    state.teachers_loading.set(false);
}

fn apply_load_failure(state: AppState, error: String) {
    nslog::nslog(&format!("[Diary] {error}"));
    state.error_msg.set(error);
    state
        .conn_status
        .set(if state.week_cache.with(|cache| !cache.is_empty()) {
            ConnStatus::Offline
        } else {
            ConnStatus::Error
        });
}

fn apply_load_panic(state: AppState) {
    nslog::nslog("[Diary] loader panicked");
    finish_load_flags(state);
    state.conn_status.set(ConnStatus::Error);
    state
        .error_msg
        .set("api.unexpected: diary loader panicked".into());
}

/// A visible diary action must always settle when credentials disappear or the
/// profile context is incomplete. Otherwise a pull-to-refresh or week switch
/// can remain in the connecting state forever after secure storage is cleared.
pub(super) fn session_unavailable(state: AppState, message: &'static str) {
    state.conn_status.set(ConnStatus::Error);
    state.error_msg.set(message.into());
}

pub(crate) fn load_all(state: AppState) {
    let Some(token) = auth::get_token() else {
        finish_load_flags(state);
        session_unavailable(state, "http.unauthorized: session expired");
        return;
    };
    let ticket = session::ticket();
    let request = LOAD_REQUEST.fetch_add(1, Ordering::AcqRel) + 1;
    let order = response_order();
    let old_profile = auth::get_stored_ids().2;
    let selected = state.active_child_index.get();
    if state.all_weeks.with(|weeks| weeks.is_empty()) {
        restore_cache(state);
    }
    state.loading.set(true);
    state.lessons_loading.set(true);
    state.schedule_loading.set(true);
    state.teachers_loading.set(true);
    state.error_msg.set(String::new());
    state.conn_status.set(ConnStatus::Connecting);
    let panic_ticket = ticket;
    crate::app::data::worker::spawn_guarded(
        "diary-load",
        move || {
            let result = fetch_all(&token, selected, &old_profile);
            ticket.publish(move |state| {
                if LOAD_REQUEST.load(Ordering::Acquire) != request {
                    return;
                }
                finish_load_flags(state);
                match result {
                    Ok(data) => apply_loaded_data(state, data, order),
                    Err(error) => apply_load_failure(state, error),
                }
            });
        },
        move || {
            panic_ticket.publish(apply_load_panic);
        },
    );
}

/// Publishes one complete diary response after its request generation has been
/// accepted. Keeping publication together prevents a later edit from updating
/// the profile, cache and visible week in different response paths.
fn apply_loaded_data(state: AppState, data: Loaded, order: u64) {
    let selected_uuid = state.all_weeks.with(|weeks| {
        weeks
            .get(state.current_week_index.get() as usize)
            .map(|week| week.uuid.clone())
    });
    let selected_quarter = state.current_quarter.get();
    let had_selection = selected_uuid.is_some();
    let profile_changed = auth::get_stored_ids().2 != data.profile;
    if profile_changed {
        session::invalidate();
        clear_data(state);
    }
    if let Err(error) = auth::store_ids(
        &data.school,
        &data.class.uuid,
        &data.profile,
        &data.name,
        &data.school_name,
    ) {
        nslog::nslog(&format!("[Diary] Could not persist profile: {error}"));
        state.conn_status.set(ConnStatus::Error);
        state
            .error_msg
            .set("api.config: secure storage unavailable".into());
        return;
    }
    if profile_changed {
        restore_cache(state);
    }
    state.is_parent.set(data.user.is_parent());
    state.parent_children.set(data.user.children().to_vec());
    state.active_child_index.set(data.child_idx);
    state.full_name.set(data.name.clone());
    state.school_name.set(data.school_name.clone());
    state
        .class_label
        .set(format!("{}{}", data.class.level, data.class.label));
    state
        .is_graduating
        .set(data.class.graduating.unwrap_or(false));
    cache::save("user_full_name", &data.name);
    cache::save("user_school_name", &data.school_name);

    let old_weeks = state.all_weeks.get();
    let remapped: WeekCache = state.week_cache.with(|cache| {
        data.weeks
            .iter()
            .enumerate()
            .filter_map(|(index, week)| {
                let old = old_weeks.iter().position(|value| value.uuid == week.uuid)?;
                Some((index as i32, cache.get(&(old as i32))?.clone()))
            })
            .collect()
    });
    state.week_cache.set(remapped);
    state.all_weeks.set(data.weeks.clone());
    if !data.periods.is_empty() {
        state.time_activities.set(data.periods.clone());
    }
    state
        .week_quarters
        .set(week_quarters(&data.weeks, &state.time_activities.get()));
    cache::save_json("all_weeks", &data.weeks);
    cache::save_json("time_activities", &state.time_activities.get());

    let fetched_idx = data.current.as_ref().map(|(index, _)| *index);
    if let Some((index, days)) = data.current
        && accept_week(&data.weeks[index].uuid, order)
    {
        state.week_cache.update(|cache| {
            cache.insert(index as i32, days.clone());
        });
        super::grade_checker::observe_week(&data.weeks[index].uuid, &days);
    }
    cache::save_json("week_cache", &state.week_cache.get());

    let index = selected_uuid
        .filter(|_| !profile_changed)
        .and_then(|uuid| data.weeks.iter().position(|week| week.uuid == uuid))
        .or_else(|| find_current_week(&data.weeks, now_ms()));
    if let Some(index) = index {
        select_week(state, index);
        if had_selection && !profile_changed {
            state.current_quarter.set(selected_quarter);
        }
        state.lessons.set(
            state
                .week_cache
                .with(|cache| cache.get(&(index as i32)).cloned().unwrap_or_default()),
        );
    }
    if let Some(value) = data.bells {
        cache::save_json("bell_times", &value);
        state.bell_times.set(value);
    }
    if let Some(value) = data.timetable {
        cache::save_json("timetable_days", &value);
        state.timetable_days.set(value);
    }
    if let Some(value) = data.teachers {
        cache::save_json("subjects_teachers", &value);
        state.subjects_teachers.set(value);
    }
    if let Some(value) = data.finals {
        cache::save_json("final_marks", &value);
        state.final_marks.set(value);
    }
    rebuild_marks(state);
    if let Some(error) = data.partial_error {
        state.error_msg.set(error);
        state.conn_status.set(ConnStatus::Error);
    } else {
        connected(state);
    }
    if let Some(index) = index {
        if fetched_idx != Some(index) {
            week_loader::request_week(state, index as i32, true);
        }
        prefetch_week(state, index as i32 - 1);
        prefetch_week(state, index as i32 + 1);
    }
}

fn connected(state: AppState) {
    if matches!(
        state.conn_status.get(),
        ConnStatus::Error | ConnStatus::Offline
    ) {
        return;
    }
    state.conn_status.set(ConnStatus::Connected);
    let ticket = session::ticket();
    day::reactive::on_main_delayed(2000, move || {
        if ticket.is_current()
            && let Some(state) = AppState::get_main()
            && state.conn_status.get() == ConnStatus::Connected
        {
            state.conn_status.set(ConnStatus::Idle);
        }
    });
}

pub(crate) fn switch_child(state: AppState, child_idx: usize) {
    let Some(child) = state.parent_children.with(|c| c.get(child_idx).cloned()) else {
        return;
    };
    if child_idx == state.active_child_index.get() {
        return;
    }
    if let Err(error) = auth::store_ids(
        &child.school_id,
        "",
        &child.profile_id,
        &child.full_name,
        "",
    ) {
        nslog::nslog(&format!("[Diary] Could not switch profile: {error}"));
        state
            .error_msg
            .set("api.config: secure storage unavailable".into());
        return;
    }
    session::invalidate();
    clear_data(state);
    state.active_child_index.set(child_idx);
    load_all(state);
}

#[cfg(test)]
mod tests {
    use super::calendar::academic_year;
    use super::*;
    use openschool_api::entities::{DaySchedule, WeekActivity};

    fn week(start_ts: u64, end_ts: u64) -> WeekActivity {
        WeekActivity {
            uuid: String::new(),
            summary: String::new(),
            time_activity_id: String::new(),
            start_ts,
            end_ts,
        }
    }

    #[test]
    fn seconds_and_milliseconds_both_match() {
        let now = 1_790_000_000_000u64;
        let in_secs = vec![week((now - 1_000) / 1_000, (now + 1_000) / 1_000)];
        assert_eq!(find_current_week(&in_secs, now), Some(0));
        let in_millis = vec![week(now - 1_000_000, now + 1_000_000)];
        assert_eq!(find_current_week(&in_millis, now), Some(0));
    }

    #[test]
    fn falls_back_to_latest_started_week_in_a_gap() {
        let now = 1_790_000_000_000u64;
        let day = 86_400_000u64;
        let weeks = vec![
            week(now - 20 * day, now - 14 * day),
            week(now - 13 * day, now - 7 * day),
            week(now + day, now + 2 * day),
        ];
        assert_eq!(find_current_week(&weeks, now), Some(1));
    }

    #[test]
    fn latest_started_week_does_not_depend_on_api_order() {
        let now = 1_790_000_000_000u64;
        let day = 86_400_000u64;
        let weeks = vec![
            week(now - 13 * day, now - 7 * day),
            week(now + day, now + 2 * day),
            week(now - 20 * day, now - 14 * day),
        ];
        assert_eq!(find_current_week(&weeks, now), Some(0));
    }

    #[test]
    fn future_only_list_and_empty_list() {
        let now = 1_790_000_000_000u64;
        let day = 86_400_000u64;
        let future = vec![week(now + day, now + 2 * day)];
        assert_eq!(find_current_week(&future, now), None);
        assert_eq!(find_current_week(&[], now), None);
    }
    fn marked_days(raw: &str) -> Vec<DaySchedule> {
        serde_json::from_value(serde_json::json!([{
            "day_of_week": 1, "date": 1794171600000_u64,
            "slots": [{"lesson_uuid":"lesson", "subject_title":"Математика", "lesson_mark":{"mark":raw}}]
        }])).unwrap()
    }

    #[test]
    fn refreshing_a_week_replaces_marks_instead_of_accumulating() {
        let mut cache = WeekCache::from([(0, marked_days("8"))]);
        assert_eq!(
            extract_marks_for_quarter(&cache, &[Some(0)], 0)["Математика"],
            vec![8.0]
        );
        cache.insert(0, marked_days("8/10"));
        assert_eq!(
            extract_marks_for_quarter(&cache, &[Some(0)], 0)["Математика"],
            vec![8.0, 10.0]
        );
        cache.insert(0, marked_days("8/10"));
        assert_eq!(
            extract_marks_for_quarter(&cache, &[Some(0)], 0)["Математика"],
            vec![8.0, 10.0]
        );
        cache.insert(0, marked_days("9"));
        assert_eq!(
            extract_marks_for_quarter(&cache, &[Some(0)], 0)["Математика"],
            vec![9.0]
        );
        assert!(extract_marks_for_quarter(&cache, &[Some(1)], 0).is_empty());
    }

    #[test]
    fn academic_year_spans_calendar_year_boundary() {
        assert_eq!(academic_year(2027, 2), (2026, 2027));
        assert_eq!(academic_year(2027, 8), (2026, 2027));
        assert_eq!(academic_year(2027, 9), (2027, 2028));
    }

    #[test]
    fn unequal_quarters_follow_period_ids_and_year_includes_late_weeks() {
        let mut weeks = Vec::new();
        for (q, count) in [8, 7, 11, 12].into_iter().enumerate() {
            for _ in 0..count {
                let mut w = week(1_790_000_000 + weeks.len() as u64 * 604800, 1_900_000_000);
                w.time_activity_id = format!("q{q}");
                weeks.push(w);
            }
        }
        let quarters = week_quarters(&weeks, &[]);
        assert_eq!(quarters[7], Some(0));
        assert_eq!(quarters[8], Some(1));
        assert_eq!(quarters[15], Some(2));
        assert_eq!(quarters[37], Some(3));
        let cache = WeekCache::from([(37, marked_days("10"))]);
        assert_eq!(
            extract_marks_for_quarter(&cache, &quarters, 3)["Математика"],
            vec![10.0]
        );
        assert_eq!(
            extract_marks_for_quarter(&cache, &quarters, 4)["Математика"],
            vec![10.0]
        );
        assert!(extract_marks_for_quarter(&cache, &quarters, 0).is_empty());
        assert_eq!(week_quarters(&[week(1, 2)], &[]), vec![None]);
    }

    #[test]
    fn older_week_response_cannot_overwrite_a_newer_one() {
        assert!(accept_week("test-response-order", 100));
        assert!(accept_week("test-response-order", 102));
        assert!(!accept_week("test-response-order", 101));
    }
}
