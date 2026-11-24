//! Recovery of a web view that does not answer.
//!
//! The window is drawn by a separate process of the web view. That process can hang (for
//! example in the graphics driver) or crash, and then the window is frozen or empty while the
//! sessions continue in this process. The sessions do not need the web view, so the repair is
//! to end the web process and to load the page again: the page attaches to the sessions.
//!
//! The page calls `ui_heartbeat` each 2 seconds. A thread reads the time of the last call. If
//! no call comes for `LIMIT_MS`, the thread ends the web process. The signal
//! `web-process-terminated` then loads the page again. The same signal loads the page again
//! after a crash of the web process.
//!
//! `AGENT_TOWER_NO_WATCHDOG=1` turns the thread off. The reload after a crash stays on.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};

/// The variable that turns the watch thread off.
pub const OFF: &str = "AGENT_TOWER_NO_WATCHDOG";
/// The page is frozen when it sent no heartbeat for this time.
pub const LIMIT_MS: u64 = 30_000;
/// The time between two checks.
const CHECK_MS: u64 = 5_000;

/// The time of the last heartbeat, in milliseconds after the start. 0 = no heartbeat yet.
pub struct Beat {
    start: Instant,
    last: AtomicU64,
}

impl Default for Beat {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            last: AtomicU64::new(0),
        }
    }
}

impl Beat {
    fn now(&self) -> u64 {
        // 1 at the least: 0 means "no heartbeat yet".
        (self.start.elapsed().as_millis() as u64).max(1)
    }

    pub fn touch(&self) {
        self.last.store(self.now(), Ordering::Relaxed);
    }

    fn last(&self) -> Option<u64> {
        match self.last.load(Ordering::Relaxed) {
            0 => None,
            at => Some(at),
        }
    }
}

/// True when the web process must be ended now. Before the first heartbeat the answer is
/// always false: the page is not loaded yet, or it is a page with no heartbeat. After a
/// recovery, the time counts from the recovery, so a page that does not come back gets
/// another recovery each `LIMIT_MS`, not each check.
pub fn frozen(last_beat: Option<u64>, last_recovery: Option<u64>, now: u64) -> bool {
    let Some(beat) = last_beat else {
        return false;
    };
    let from = beat.max(last_recovery.unwrap_or(0));
    now.saturating_sub(from) > LIMIT_MS
}

/// The page is alive. See `docs/ipc-m3.md`.
#[tauri::command]
pub fn ui_heartbeat(beat: tauri::State<'_, Arc<Beat>>) {
    beat.touch();
}

/// The version of this build for a person: "0.1.51 (4debe1a)". See `build.rs`.
#[tauri::command]
pub fn app_version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match env!("AGENT_TOWER_COMMIT") {
        "" => version.to_owned(),
        commit => format!("{version} ({commit})"),
    }
}

/// Connect the reload after the end of a web process, and start the watch thread.
pub fn install<R: Runtime>(app: &AppHandle<R>) {
    let beat = Arc::new(Beat::default());
    app.manage(beat.clone());
    reload_when_terminated(app);
    if std::env::var(OFF).is_ok_and(|v| !v.is_empty() && v != "0") {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("webview-watchdog".into())
        .spawn(move || {
            let mut last_recovery = None;
            loop {
                std::thread::sleep(Duration::from_millis(CHECK_MS));
                let now = beat.now();
                if frozen(beat.last(), last_recovery, now) {
                    eprintln!(
                        "agent-tower: the window did not answer for {} s. The app starts its web view again; the sessions continue.",
                        LIMIT_MS / 1000
                    );
                    last_recovery = Some(now);
                    terminate_web_process(&app);
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("agent-tower: cannot start the web view watchdog: {error}");
    }
}

#[cfg(target_os = "linux")]
fn reload_when_terminated<R: Runtime>(app: &AppHandle<R>) {
    use webkit2gtk::WebViewExt;
    for window in app.webview_windows().into_values() {
        let result = window.with_webview(|webview| {
            webview
                .inner()
                .connect_web_process_terminated(|view, reason| {
                    eprintln!(
                        "agent-tower: the web process ended ({reason:?}). The page loads again."
                    );
                    view.reload();
                });
        });
        if let Err(error) = result {
            eprintln!("agent-tower: cannot watch the web process: {error}");
        }
    }
}

#[cfg(target_os = "linux")]
fn terminate_web_process<R: Runtime>(app: &AppHandle<R>) {
    use webkit2gtk::WebViewExt;
    for window in app.webview_windows().into_values() {
        // `with_webview` runs the closure on the main thread.
        let _ = window.with_webview(|webview| webview.inner().terminate_web_process());
    }
}

#[cfg(not(target_os = "linux"))]
fn reload_when_terminated<R: Runtime>(_app: &AppHandle<R>) {}

#[cfg(not(target_os = "linux"))]
fn terminate_web_process<R: Runtime>(_app: &AppHandle<R>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_heartbeat_yet_is_not_frozen() {
        assert!(!frozen(None, None, 10 * LIMIT_MS));
    }

    #[test]
    fn a_recent_heartbeat_is_not_frozen() {
        assert!(!frozen(Some(1_000), None, 1_000 + LIMIT_MS));
    }

    #[test]
    fn an_old_heartbeat_is_frozen() {
        assert!(frozen(Some(1_000), None, 1_001 + LIMIT_MS));
    }

    #[test]
    fn after_a_recovery_the_time_counts_from_the_recovery() {
        let recovery = 1_001 + LIMIT_MS;
        assert!(!frozen(Some(1_000), Some(recovery), recovery + LIMIT_MS));
        assert!(frozen(Some(1_000), Some(recovery), recovery + LIMIT_MS + 1));
    }

    #[test]
    fn a_heartbeat_after_a_recovery_counts() {
        assert!(!frozen(Some(90_000), Some(40_000), 90_000 + LIMIT_MS));
    }

    #[test]
    fn touch_records_a_time() {
        let beat = Beat::default();
        assert_eq!(beat.last(), None);
        beat.touch();
        assert!(beat.last().is_some());
    }
}
