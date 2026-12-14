//! Panic-safe background execution.
//!
//! A panic inside `std::thread::spawn` only kills the worker thread: the caller
//! never hears about it and any UI state it was supposed to settle (for example
//! `state.loading`) stays stuck forever. Every background job in the app starts
//! through this module so a panic is logged and reported instead of swallowed.

/// Runs `job` on a named worker thread and logs a panic.
pub fn spawn<F>(name: &str, job: F)
where
    F: FnOnce() + Send + 'static,
{
    spawn_guarded(name, job, || {});
}

/// Runs `job` on a named worker thread; `on_panic` runs if it unwinds.
///
/// `on_panic` is the caller's chance to settle UI state (stop a spinner, show a
/// message) that the panicking job never got to settle by itself.
pub fn spawn_guarded<F, G>(name: &str, job: F, on_panic: G)
where
    F: FnOnce() + Send + 'static,
    G: FnOnce() + Send + 'static,
{
    use std::sync::{Arc, Mutex};

    let label = name.to_string();
    let panic_label = name.to_string();
    // `Builder::spawn` consumes its closure even when the OS refuses to create
    // the thread. Keep the recovery callback in shared storage so both failure
    // paths can settle the caller's UI exactly once.
    let recovery = Arc::new(Mutex::new(Some(on_panic)));
    let thread_recovery = Arc::clone(&recovery);
    let spawned = std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            if result.is_err() {
                log::error!("[Worker] {panic_label} panicked");
                crate::ios::nslog::nslog(&format!("[Worker] {panic_label} panicked"));
                if let Some(recover) = thread_recovery
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .take()
                {
                    recover();
                }
            }
        });
    if let Err(error) = spawned {
        log::error!("[Worker] could not spawn {label}: {error}");
        crate::ios::nslog::nslog(&format!("[Worker] could not spawn {label}: {error}"));
        if let Some(recover) = recovery
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        {
            recover();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn panic_runs_the_recovery_hook() {
        let (tx, rx) = mpsc::channel();
        spawn_guarded(
            "test-worker-panic",
            || panic!("boom"),
            move || {
                let _ = tx.send("recovered");
            },
        );
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).ok(),
            Some("recovered"),
            "the panic hook never ran, UI state would stay stuck"
        );
    }

    #[test]
    fn normal_completion_does_not_run_the_recovery_hook() {
        let (tx, rx) = mpsc::channel::<&'static str>();
        let (done_tx, done_rx) = mpsc::channel();
        spawn_guarded(
            "test-worker-ok",
            move || {
                let _ = done_tx.send("done");
            },
            move || {
                let _ = tx.send("recovered");
            },
        );
        assert_eq!(
            done_rx.recv_timeout(Duration::from_secs(5)).ok(),
            Some("done")
        );
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    }
}
