//! The watcher of the user folder (`docs/ipc-mods.md` 9.3; spec 11.7; PROBED, T-7). In M1 it
//! watches `<USER>/layouts/`. M2 adds `themes/` and `user.css`, M3 adds `mods/`.
//!
//! - The crate `notify` (inotify on Linux).
//! - It ignores each event of the kind `Access`: a read makes one, and a reload that reads a
//!   file would loop (T-7, "One important finding").
//! - A trailing debounce for each item (`TowerConfig::user_debounce`, 100 ms): an editor save
//!   (temp file and rename) gives one change.
//! - The items whose debounce ends within `TowerConfig::user_group` (500 ms) of the first one go
//!   into one `mods-changed` event.
//! - One named thread with a `Weak` handle, as `floors_watch.rs`. It ends when the core is
//!   closed or dropped.
//!
//! The item of a layout is its name: `mine.json`, `.mine.json.tmp` and `mine.json.part` are all
//! the item `mine`, so the temp file of a save and its rename count as one item.

use super::TowerCore;
use super::live::locked;
use crate::layouts::ModsChangedItem;
use notify::{EventKind, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::Weak;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

/// The thread checks the core in steps of this size.
const SLICE: Duration = Duration::from_millis(20);

/// The item of a file name of `<USER>/layouts/`, or `None` for a file that is not a layout.
pub(crate) fn layout_item(file: &str) -> Option<String> {
    let file = file.trim_start_matches('.');
    let (name, _) = file.split_once(".json")?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// The debounce and the grouping, with explicit times so that a test can drive it.
#[derive(Debug)]
pub(crate) struct Debouncer {
    window: Duration,
    group: Duration,
    /// Each item that waits, with the time of its last raw event.
    pending: HashMap<String, Instant>,
    /// The items whose debounce ended, in order, and the time when the first one ended.
    ready: Vec<String>,
    first_ready: Option<Instant>,
}

impl Debouncer {
    pub(crate) fn new(window: Duration, group: Duration) -> Debouncer {
        Debouncer {
            window,
            group,
            pending: HashMap::new(),
            ready: Vec::new(),
            first_ready: None,
        }
    }

    /// A raw event for `item` at `now`. It moves the deadline of the item.
    pub(crate) fn push(&mut self, item: String, now: Instant) {
        self.pending.insert(item, now);
    }

    /// The items of one `mods-changed` event, when a group is complete at `now`.
    pub(crate) fn take(&mut self, now: Instant) -> Option<Vec<String>> {
        let mut done: Vec<(String, Instant)> = self
            .pending
            .iter()
            .filter(|(_, last)| now.duration_since(**last) >= self.window)
            .map(|(item, last)| (item.clone(), *last + self.window))
            .collect();
        done.sort_by_key(|(_, at)| *at);
        for (item, at) in done {
            self.pending.remove(&item);
            self.first_ready.get_or_insert(at);
            if !self.ready.contains(&item) {
                self.ready.push(item);
            }
        }
        let first = self.first_ready?;
        if now.duration_since(first) < self.group {
            return None;
        }
        self.first_ready = None;
        Some(std::mem::take(&mut self.ready))
    }
}

/// What the app knows of the files of `<USER>/layouts/`: the fingerprint of each file at the
/// last event, and the changes that a command of the app made (so that the watcher does not send
/// them a second time with `byApp: false`).
#[derive(Debug, Default)]
pub(crate) struct UserState {
    pub(crate) known: HashMap<String, Option<u64>>,
    /// The fingerprint that a command of the app left (`None`: it deleted the file).
    pub(crate) by_app: HashMap<String, Option<u64>>,
}

/// Start the thread on `<USER>/layouts/`. The folder must exist.
pub(super) fn spawn(
    core: Weak<TowerCore>,
    folder: &Path,
    window: Duration,
    group: Duration,
) -> io::Result<thread::JoinHandle<()>> {
    let (sender, receiver) = channel();
    let mut watcher = notify::recommended_watcher(move |event| {
        let _ = sender.send(event);
    })
    .map_err(io::Error::other)?;
    watcher
        .watch(folder, RecursiveMode::NonRecursive)
        .map_err(io::Error::other)?;
    thread::Builder::new()
        .name("app-user-watch".into())
        .spawn(move || {
            // The watcher lives as long as the thread.
            let _watcher = watcher;
            let mut debouncer = Debouncer::new(window, group);
            loop {
                match receiver.recv_timeout(SLICE) {
                    Ok(Ok(event)) => {
                        if !matches!(event.kind, EventKind::Access(_)) {
                            let now = Instant::now();
                            for path in &event.paths {
                                if let Some(item) = path
                                    .file_name()
                                    .and_then(|f| f.to_str())
                                    .and_then(layout_item)
                                {
                                    debouncer.push(item, now);
                                }
                            }
                        }
                    }
                    Ok(Err(_)) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let core = match core.upgrade() {
                    Some(core) if !core.closed.load(Ordering::SeqCst) => core,
                    _ => return,
                };
                if let Some(items) = debouncer.take(Instant::now()) {
                    core.layouts_seen(&items);
                }
            }
        })
}

impl TowerCore {
    /// The watcher saw these layout items change. Send one `mods-changed` event with each real
    /// change, and update the error files.
    pub(crate) fn layouts_seen(&self, items: &[String]) {
        let mut out = Vec::new();
        {
            let mut state = locked(&self.user_state);
            for name in items {
                let now = self.layouts.fingerprint(name);
                if let Some(left) = state.by_app.get(name)
                    && *left == now
                {
                    // The change of a command of the app: it sent its own event.
                    state.by_app.remove(name);
                    state.known.insert(name.clone(), now);
                    continue;
                }
                let before = state.known.get(name).copied().flatten();
                if let Some(item) = self.layout_change(name, before, now) {
                    out.push(item);
                }
                state.known.insert(name.clone(), now);
            }
        }
        self.after_user_change(out);
    }

    /// `user_folder_rescan`: compare the files with the last known state, and send one event
    /// with each difference (`byApp: false`). No event when nothing changed.
    pub fn user_folder_rescan(&self) {
        let mut out = Vec::new();
        {
            let mut state = locked(&self.user_state);
            let now: HashMap<String, Option<u64>> =
                self.layouts.fingerprints().into_iter().collect();
            let mut names: Vec<String> = now.keys().chain(state.known.keys()).cloned().collect();
            names.sort();
            names.dedup();
            for name in names {
                let after = now.get(&name).copied().flatten();
                let before = state.known.get(&name).copied().flatten();
                if before == after {
                    continue;
                }
                if let Some(item) = self.layout_change(&name, before, after) {
                    out.push(item);
                }
                state.by_app.remove(&name);
                state.known.insert(name, after);
            }
        }
        self.after_user_change(out);
    }

    /// The event item for a layout file that changed from `before` to `now` (fingerprints).
    /// `None` when the file was not there before and is not there now.
    fn layout_change(
        &self,
        name: &str,
        before: Option<u64>,
        now: Option<u64>,
    ) -> Option<ModsChangedItem> {
        let change = match (before.is_some(), now.is_some()) {
            (false, false) => return None,
            (false, true) => "added",
            (true, true) => "changed",
            (true, false) => "removed",
        };
        let (valid, error, source_changed) = if now.is_some() {
            let entry = self
                .layouts
                .list()
                .into_iter()
                .find(|e| e.name == name && e.path.is_some());
            match entry {
                Some(entry) => (entry.valid, entry.error, entry.changed.then_some(true)),
                None => (false, Some("the file cannot be read.".to_owned()), None),
            }
        } else {
            (false, None, None)
        };
        Some(ModsChangedItem {
            kind: "layout",
            id: name.to_owned(),
            change,
            by_app: false,
            source_changed,
            valid,
            error,
        })
    }

    fn after_user_change(&self, items: Vec<ModsChangedItem>) {
        if items.is_empty() {
            return;
        }
        if let Err(error) = self.layouts.sync_errors() {
            eprintln!("agent-tower: {error}");
        }
        self.notifier.mods_changed(&items);
    }

    /// A command of the app changed `<USER>/layouts/<name>.json`: remember its fingerprint, so
    /// that the watcher does not report it again.
    pub(crate) fn layout_changed_by_app(&self, name: &str) {
        let now = self.layouts.fingerprint(name);
        let mut state = locked(&self.user_state);
        state.by_app.insert(name.to_owned(), now);
        state.known.insert(name.to_owned(), now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_is_the_name_before_json() {
        assert_eq!(layout_item("mine.json").as_deref(), Some("mine"));
        assert_eq!(layout_item(".mine.json.tmp").as_deref(), Some("mine"));
        assert_eq!(layout_item("mine.json.part").as_deref(), Some("mine"));
        assert_eq!(layout_item("notes.txt"), None);
        assert_eq!(layout_item(".json"), None);
    }

    #[test]
    fn the_debounce_gives_one_item_and_the_group_joins_items() {
        let ms = Duration::from_millis;
        let t0 = Instant::now();
        let mut d = Debouncer::new(ms(100), ms(500));
        for i in 0..5 {
            d.push("a".into(), t0 + ms(i * 10));
        }
        assert_eq!(
            d.take(t0 + ms(120)),
            None,
            "the debounce of a has not ended"
        );
        d.push("b".into(), t0 + ms(300));
        assert_eq!(d.take(t0 + ms(450)), None, "a is ready, the group waits");
        assert_eq!(
            d.take(t0 + ms(640)),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        assert_eq!(d.take(t0 + ms(2000)), None);
        // With no window, each raw event is one item at once.
        let mut zero = Debouncer::new(ms(0), ms(0));
        zero.push("a".into(), t0);
        assert_eq!(zero.take(t0), Some(vec!["a".to_owned()]));
    }
}
