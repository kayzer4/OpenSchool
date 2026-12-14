//! Visible-week loading and adjacent-week cache warming.

use super::marks::rebuild_marks;
use super::{accept_week, connected, fetch_week, response_order, select_week, session_unavailable};
use crate::app::data::cache;
use crate::app::data::session;
use crate::app::{AppState, ConnStatus};
use crate::pages::login::auth;
use openschool_api::client::blocking;
use std::sync::atomic::{AtomicU64, Ordering};

static WEEK_REQUEST: AtomicU64 = AtomicU64::new(0);

pub(crate) fn prefetch_week(state: AppState, index: i32) {
    if index < 0 || state.week_cache.with(|cache| cache.contains_key(&index)) {
        return;
    }
    request_week(state, index, false);
}

/// Updates the visible selection immediately and warms adjacent weeks in the
/// background. All response paths share the same request-generation guard.
pub(crate) fn load_week(state: AppState, index: i32) {
    if index < 0 || index as usize >= state.all_weeks.with(|weeks| weeks.len()) {
        return;
    }
    select_week(state, index as usize);
    state.conn_status.set(ConnStatus::Connecting);
    rebuild_marks(state);
    state.lessons.set(
        state
            .week_cache
            .with(|cache| cache.get(&index).cloned().unwrap_or_default()),
    );
    request_week(state, index, true);
    prefetch_week(state, index - 1);
    prefetch_week(state, index + 1);
}

pub(super) fn request_week(state: AppState, index: i32, visible: bool) {
    let Some(week) = state
        .all_weeks
        .with(|weeks| weeks.get(index as usize).cloned())
    else {
        return;
    };
    let Some(token) = auth::get_token() else {
        if visible {
            state.lessons_loading.set(false);
            session_unavailable(state, "http.unauthorized: session expired");
        }
        return;
    };
    let (school, class, profile) = auth::get_stored_ids();
    if school.is_empty() || class.is_empty() || profile.is_empty() {
        if visible {
            state.lessons_loading.set(false);
            session_unavailable(state, "api.config: session context unavailable");
        }
        return;
    }
    let ticket = session::ticket();
    let order = response_order();
    accept_week(&week.uuid, order);
    let request = if visible {
        WEEK_REQUEST.fetch_add(1, Ordering::AcqRel) + 1
    } else {
        WEEK_REQUEST.load(Ordering::Acquire)
    };
    if visible {
        state
            .lessons_loading
            .set(!state.week_cache.with(|cache| cache.contains_key(&index)));
        if !matches!(
            state.conn_status.get(),
            ConnStatus::Error | ConnStatus::Offline
        ) {
            state.conn_status.set(ConnStatus::Connecting);
        }
    }
    let panic_ticket = ticket;
    crate::app::data::worker::spawn_guarded(
        "diary-week-load",
        move || {
            let result = blocking::build_client(&token)
                .map_err(String::from)
                .and_then(|client| fetch_week(&client, &school, &class, &profile, &week.uuid));
            ticket.publish(move |state| {
                let active = visible
                    && WEEK_REQUEST.load(Ordering::Acquire) == request
                    && state.current_week_index.get() == index;
                if !state.all_weeks.with(|weeks| {
                    weeks
                        .get(index as usize)
                        .is_some_and(|current| current.uuid == week.uuid)
                }) {
                    // A full refresh can replace the week list while this
                    // request is in flight. This response is stale, but the
                    // currently visible request still owns its spinner.
                    if active {
                        state.lessons_loading.set(false);
                    }
                    return;
                }
                match result {
                    Ok(days) => {
                        if !accept_week(&week.uuid, order) {
                            if active {
                                state.lessons_loading.set(false);
                            }
                            return;
                        }
                        super::super::grade_checker::observe_week(&week.uuid, &days);
                        state.week_cache.update(|cache| {
                            cache.insert(index, days.clone());
                        });
                        cache::save_json("week_cache", &state.week_cache.get());
                        if state.current_week_index.get() == index {
                            state.lessons.set(days);
                        }
                        rebuild_marks(state);
                        if active {
                            connected(state);
                        }
                    }
                    Err(error) => {
                        if active {
                            state.error_msg.set(error);
                            state.conn_status.set(ConnStatus::Error);
                        }
                    }
                }
                if active {
                    state.lessons_loading.set(false);
                }
            });
        },
        move || {
            panic_ticket.publish(move |state| {
                let active = visible
                    && WEEK_REQUEST.load(Ordering::Acquire) == request
                    && state.current_week_index.get() == index;
                if active {
                    state.lessons_loading.set(false);
                    state.conn_status.set(ConnStatus::Error);
                    state
                        .error_msg
                        .set("api.unexpected: week loader panicked".into());
                }
            });
        },
    );
}
