use crate::app::data::cache;
use openschool_api::entities::DaySchedule;
use std::collections::HashMap;

type Snapshot = HashMap<String, String>;
type History = HashMap<String, Snapshot>;
const HISTORY_KEY: &str = "grade_check.last_marks";

fn snapshot(days: &[DaySchedule]) -> Snapshot {
    days.iter()
        .flat_map(|d| {
            d.slots.iter().filter_map(move |slot| {
                let mark = slot.lesson_mark.as_ref()?.mark.as_ref()?;
                if crate::app::format::parse_marks(mark).is_empty() {
                    return None;
                }
                let id = if slot.lesson_uuid.is_empty() {
                    format!(
                        "{}:{}:{}:{}",
                        d.date, slot.number, slot.subject_id, slot.subject_title
                    )
                } else {
                    slot.lesson_uuid.clone()
                };
                Some((id, mark.clone()))
            })
        })
        .collect()
}

fn changed_count(previous: Option<&Snapshot>, current: &Snapshot) -> usize {
    previous
        .map(|old| {
            let changed_or_added = current
                .iter()
                .filter(|(id, mark)| old.get(*id) != Some(*mark))
                .count();
            let removed = old.keys().filter(|id| !current.contains_key(*id)).count();
            changed_or_added + removed
        })
        .unwrap_or(0)
}

pub fn observe_week(uuid: &str, days: &[DaySchedule]) {
    let mut history: History = cache::load_json(HISTORY_KEY).unwrap_or_default();
    let current = snapshot(days);
    let count = changed_count(history.get(uuid), &current);
    if count > 0
        && day_part_local_notify::is_supported()
        && let Err(error) = day_part_local_notify::Notification::new("OpenSchool")
            .body(format!(
                "{}: {count}",
                crate::res::str::diary_grade_notification().format()
            ))
            .channel("grades")
            .post()
    {
        crate::ios::nslog::nslog(&format!("[GradeCheck] Notification failed: {error}"));
    }
    history.insert(uuid.to_string(), current);
    cache::save_json(HISTORY_KEY, &history);
}

fn prepare_notifications() {
    use std::sync::atomic::Ordering;
    static REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if REQUESTED.swap(true, Ordering::AcqRel) || !day_part_local_notify::is_supported() {
        return;
    }
    day_part_local_notify::Channel::new("grades", day_part_local_notify::Importance::Default)
        .name(crate::res::str::diary_grade_channel().format())
        .register();
}

pub fn request_notification_access(on_complete: impl FnOnce(bool) + Send + 'static) {
    if !day_part_local_notify::is_supported() {
        on_complete(false);
        return;
    }
    prepare_notifications();
    use day_part_permissions::{Permission, Status};
    match day_part_permissions::status(Permission::Notifications) {
        Status::Granted => on_complete(true),
        Status::Prompt | Status::Unknown
            if day_part_permissions::can_prompt(Permission::Notifications) =>
        {
            day_part_permissions::request(Permission::Notifications, move |status| {
                on_complete(status == Status::Granted);
            });
        }
        _ => on_complete(false),
    }
}

static CHECKER_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CHECKER_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn start_grade_checker() {
    use std::sync::atomic::Ordering;
    CHECKER_ENABLED.store(true, Ordering::Release);
    if CHECKER_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    prepare_notifications();
    crate::app::data::worker::spawn_guarded(
        "grade-checker",
        || {
            let mut last_check = std::time::Instant::now();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                if !CHECKER_ENABLED.load(std::sync::atomic::Ordering::Acquire)
                    || last_check.elapsed().as_secs() < 15 * 60
                {
                    continue;
                }
                last_check = std::time::Instant::now();
                day::reactive::on_main(|| {
                    if let Some(state) = crate::app::AppState::get_main()
                        && state.is_authenticated.get()
                        && !state.loading.get()
                    {
                        crate::pages::diary::data::load_all(state);
                    }
                });
            }
        },
        || {
            CHECKER_STARTED.store(false, std::sync::atomic::Ordering::Release);
            day::reactive::on_main_delayed(60_000, || {
                if CHECKER_ENABLED.load(std::sync::atomic::Ordering::Acquire) {
                    start_grade_checker();
                }
            });
        },
    );
}

pub fn stop_grade_checker() {
    CHECKER_ENABLED.store(false, std::sync::atomic::Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn baseline_navigation_and_repeated_refresh_do_not_notify() {
        let old = Snapshot::from([("lesson".into(), "8".into())]);
        assert_eq!(changed_count(None, &old), 0);
        assert_eq!(changed_count(Some(&old), &old), 0);
        let mut current = old.clone();
        current.insert("second".into(), "10".into());
        assert_eq!(changed_count(Some(&old), &current), 1);
        current.insert("lesson".into(), "9".into());
        assert_eq!(changed_count(Some(&old), &current), 2);
        assert_eq!(changed_count(Some(&current), &Snapshot::new()), 2);
    }
}
