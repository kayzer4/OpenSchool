//! Asynchronous loading of marks for a quarter or the complete school year.

use super::marks::{quarter_week_indices, rebuild_marks};
use super::{accept_week, connected, fetch_week, response_order, session_unavailable};
use crate::app::data::cache;
use crate::app::data::session;
use crate::app::{AppState, ConnStatus};
use crate::pages::login::auth;
use openschool_api::client::blocking;
use std::sync::atomic::{AtomicU64, Ordering};

static MARKS_REQUEST: AtomicU64 = AtomicU64::new(0);

pub(crate) fn load_quarter(state: AppState, quarter: usize) {
    if quarter > 3 {
        return;
    }
    state.current_quarter.set(quarter);
    let indices = quarter_week_indices(state, quarter);
    if indices.is_empty() {
        state.quarter_marks.set(Default::default());
        MARKS_REQUEST.fetch_add(1, Ordering::AcqRel);
        state.marks_loading.set(false);
        state
            .error_msg
            .set("api.unexpected: school quarter calendar is incomplete".into());
        state.conn_status.set(ConnStatus::Error);
        return;
    }
    load_mark_weeks(state, indices);
}

/// Requests weeks serially to keep API pressure predictable and cancellation
/// via `MARKS_REQUEST` deterministic.
pub(crate) fn load_year(state: AppState) {
    state.current_quarter.set(4);
    load_mark_weeks(
        state,
        (0..state.all_weeks.with(|weeks| weeks.len())).collect(),
    );
}

fn load_mark_weeks(state: AppState, indices: Vec<usize>) {
    let Some(token) = auth::get_token() else {
        state.marks_loading.set(false);
        session_unavailable(state, "http.unauthorized: session expired");
        return;
    };
    let (school, class, profile) = auth::get_stored_ids();
    if school.is_empty() || class.is_empty() || profile.is_empty() {
        state.marks_loading.set(false);
        session_unavailable(state, "api.config: session context unavailable");
        return;
    }
    let ticket = session::ticket();
    let request = MARKS_REQUEST.fetch_add(1, Ordering::AcqRel) + 1;
    let weeks = state.all_weeks.get();
    let info: Vec<_> = indices
        .into_iter()
        .filter_map(|index| {
            weeks.get(index).map(|week| {
                let order = response_order();
                accept_week(&week.uuid, order);
                (index, week.uuid.clone(), order)
            })
        })
        .collect();
    rebuild_marks(state);
    state.marks_loading.set(true);
    state.conn_status.set(ConnStatus::Connecting);
    let panic_ticket = ticket;
    crate::app::data::worker::spawn_guarded(
        "diary-marks-load",
        move || {
            let client = match blocking::build_client(&token) {
                Ok(client) => client,
                Err(error) => {
                    ticket.publish(move |state| {
                        if MARKS_REQUEST.load(Ordering::Acquire) != request {
                            return;
                        }
                        state.marks_loading.set(false);
                        state.conn_status.set(ConnStatus::Error);
                        state.error_msg.set(error.to_string());
                    });
                    return;
                }
            };
            let mut last_error = None;
            for (index, uuid, order) in info {
                if !ticket.is_current() || MARKS_REQUEST.load(Ordering::Acquire) != request {
                    return;
                }
                match fetch_week(&client, &school, &class, &profile, &uuid) {
                    Ok(days) => ticket.publish(move |state| {
                        if !state
                            .all_weeks
                            .with(|weeks| weeks.get(index).is_some_and(|week| week.uuid == uuid))
                        {
                            return;
                        }
                        if !accept_week(&uuid, order) {
                            return;
                        }
                        super::super::grade_checker::observe_week(&uuid, &days);
                        state.week_cache.update(|cache| {
                            cache.insert(index as i32, days);
                        });
                        cache::save_json("week_cache", &state.week_cache.get());
                        rebuild_marks(state);
                    }),
                    Err(error) => last_error = Some(error),
                }
            }
            ticket.publish(move |state| {
                if MARKS_REQUEST.load(Ordering::Acquire) != request {
                    return;
                }
                rebuild_marks(state);
                state.marks_loading.set(false);
                if let Some(error) = last_error {
                    state.error_msg.set(error);
                    state.conn_status.set(ConnStatus::Error);
                } else {
                    connected(state);
                }
            });
        },
        move || {
            panic_ticket.publish(move |state| {
                if MARKS_REQUEST.load(Ordering::Acquire) == request {
                    state.marks_loading.set(false);
                    state.conn_status.set(ConnStatus::Error);
                    state
                        .error_msg
                        .set("api.unexpected: marks loader panicked".into());
                }
            });
        },
    );
}

pub(super) fn reset(state: AppState) {
    state.all_marks.set(Vec::new());
    state.loaded_mark_weeks.set(Default::default());
    state.quarter_marks.set(Default::default());
    state.quarter_all_marks.set(Vec::new());
}
