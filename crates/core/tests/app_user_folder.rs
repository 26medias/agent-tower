//! The user folder of V1-M1 (`docs/ipc-mods.md` sections 1, 7 and 9; spec 11.7): the files that
//! the app writes at the start, `item_open` (test S-18, the `item_open` part), the delete of a
//! layout (test S-13, the layout part) and the watcher of `<USER>/layouts/` (test T-6).

mod app_support;

use app_support::{Rig, lock, wait_for};
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tower_core::app::{Observer, SessionView, TowerConfig};
use tower_core::layouts::ModsChangedItem;

/// Keeps each `mods-changed` event (the items of each one).
#[derive(Default)]
struct Changes(Mutex<Vec<Vec<ModsChangedItem>>>);

impl Observer for Changes {
    fn session_changed(&self, _path: &Path, _session: &SessionView) {}
    fn floor_changed(&self, _path: &Path) {}
    fn mods_changed(&self, items: &[ModsChangedItem]) {
        lock(&self.0).push(items.to_vec());
    }
}

impl Changes {
    fn all(&self) -> Vec<Vec<ModsChangedItem>> {
        lock(&self.0).clone()
    }
}

struct Setup {
    rig: Rig,
    user: PathBuf,
    changes: Arc<Changes>,
    opened: Arc<Mutex<Vec<PathBuf>>>,
}

fn setup(tweak: impl FnOnce(&mut TowerConfig)) -> Setup {
    let opened: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let record = Arc::clone(&opened);
    let mut user = PathBuf::new();
    let rig = Rig::with(|config| {
        user = config.config_dir.parent().unwrap().join("user");
        config.user_dir = Some(user.clone());
        // No test starts a real file manager.
        config.opener = Some(Arc::new(move |path: &Path| {
            lock(&record).push(path.to_path_buf());
            Ok(())
        }));
        tweak(config);
    });
    let changes = Arc::new(Changes::default());
    rig.tower.set_observer(changes.clone());
    Setup {
        rig,
        user,
        changes,
        opened,
    }
}

fn layout(name: &str) -> String {
    json!({"layout": 1, "name": name, "root": {"type": "row", "children": [
        {"type": "panel", "panel": "builtin/agents"}, {"core": "terminal"}]}})
    .to_string()
}

#[test]
fn the_start_writes_builtin_and_errors_and_keeps_them_in_step() {
    let s = setup(|_| {});
    let layouts = s.user.join("layouts");
    fs::create_dir_all(&layouts).unwrap();
    fs::write(layouts.join("broken.json"), "{").unwrap();
    fs::write(layouts.join("good.json"), layout("good")).unwrap();
    // An error file of a layout that is gone, from an older run.
    fs::create_dir_all(s.user.join("errors")).unwrap();
    fs::write(s.user.join("errors/layout-old.error"), "old\n").unwrap();
    s.rig.tower.user_folder_start().unwrap();

    let default = s.user.join("builtin/layouts/default.json");
    let text = fs::read_to_string(&default).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["name"],
        "default"
    );
    assert_eq!(
        fs::metadata(&default).unwrap().permissions().mode() & 0o777,
        0o444
    );
    assert!(s.user.join("builtin/layouts/focus.json").is_file());
    let panels: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(s.user.join("builtin/panels.json")).unwrap())
            .unwrap();
    assert_eq!(panels.as_array().unwrap().len(), 8);
    assert_eq!(
        panels[0],
        json!({"id": "builtin/office-header", "single": true, "min": {"w": 200, "h": 72}})
    );

    let error = fs::read_to_string(s.user.join("errors/layout-broken.error")).unwrap();
    assert!(error.starts_with("the file is not valid JSON"), "{error}");
    assert!(!s.user.join("errors/layout-good.error").exists());
    assert!(!s.user.join("errors/layout-old.error").exists());
    let rows = s.rig.tower.layouts_list();
    let broken = rows.iter().find(|r| r.name == "broken").unwrap();
    assert_eq!(
        broken.error_file.as_deref(),
        Some(s.user.join("errors/layout-broken.error").as_path())
    );

    // A second start writes the read-only copies again with no error; a repaired file loses its
    // error file at the next sync (here: the rescan).
    s.rig.tower.user_folder_start().unwrap();
    fs::write(layouts.join("broken.json"), layout("broken")).unwrap();
    s.rig.tower.user_folder_rescan();
    assert!(!s.user.join("errors/layout-broken.error").exists());
}

#[test]
fn s18_item_open_builds_the_path_from_kind_and_id_only() {
    let s = setup(|_| {});
    s.rig.tower.user_folder_start().unwrap();
    let t = &s.rig.tower;
    fs::create_dir_all(s.user.join("mods/team-pulse")).unwrap();
    fs::write(s.user.join("mods/team-pulse/index.html"), "<p>").unwrap();
    fs::write(s.user.join("layouts/mine.json"), layout("mine")).unwrap();

    t.item_open("mod", "team-pulse").unwrap();
    t.item_open("layout", "mine").unwrap();
    t.item_open("layout", "default").unwrap();
    t.item_open("user_folder", "ignored").unwrap();
    assert_eq!(
        *lock(&s.opened),
        [
            s.user.join("mods/team-pulse"),
            s.user.join("layouts/mine.json"),
            s.user.join("builtin/layouts/default.json"),
            s.user.clone(),
        ]
    );
    // A mod gives its folder, never a file in it; `..` and `/` are refused before any path.
    for (kind, id, code) in [
        ("mod", "team-pulse/index.html", "BAD_NAME: "),
        ("mod", "../team-pulse", "BAD_NAME: "),
        ("layout", "../layouts/mine", "BAD_NAME: "),
        ("layout", "a/b", "BAD_NAME: "),
        ("theme", "..", "BAD_NAME: "),
        ("mod", "missing", "NOT_FOUND: "),
        ("layout", "missing", "NOT_FOUND: "),
        ("file", "x", "BAD_ARGS: "),
    ] {
        let error = t.item_open(kind, id).unwrap_err().to_string();
        assert!(error.starts_with(code), "{kind} {id}: {error}");
    }
    assert_eq!(lock(&s.opened).len(), 4, "a refused call opens nothing");
}

#[test]
fn s13_layout_delete_refuses_a_built_in_name_and_a_path_and_deletes_only_in_the_user_folder() {
    let s = setup(|_| {});
    s.rig.tower.user_folder_start().unwrap();
    // A file next to the user folder, that `../x` would reach.
    let outside = s.user.parent().unwrap().join("x.json");
    fs::write(&outside, layout("x")).unwrap();
    fs::write(s.user.join("x.json"), layout("x")).unwrap();
    for (name, code) in [
        ("default", "BUILTIN: "),
        ("focus", "BUILTIN: "),
        ("../x", "BAD_NAME: "),
        ("a/b", "BAD_NAME: "),
        ("..", "BAD_NAME: "),
    ] {
        let error = s.rig.tower.layout_delete(name).unwrap_err().to_string();
        assert!(error.starts_with(code), "{name}: {error}");
    }
    assert!(outside.is_file() && s.user.join("x.json").is_file());
    assert!(s.user.join("builtin/layouts/default.json").is_file());
}

/// Save a file as an editor does: a temp file, then a rename over the file.
fn editor_save(folder: &Path, name: &str, text: &str) {
    let temp = folder.join(format!(".{name}.json.tmp"));
    fs::write(&temp, text).unwrap();
    fs::rename(&temp, folder.join(format!("{name}.json"))).unwrap();
}

fn settle() {
    // The debounce (100 ms) and the group (0 ms in these tests), with room for a slow machine.
    thread::sleep(Duration::from_millis(600));
}

#[test]
fn t6_a_read_gives_no_event() {
    let s = setup(|c| c.user_group = Duration::ZERO);
    let folder = s.user.join("layouts");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("mine.json"), layout("mine")).unwrap();
    s.rig.tower.user_folder_start().unwrap();
    for _ in 0..5 {
        fs::read_to_string(folder.join("mine.json")).unwrap();
        let _ = fs::read_dir(&folder).unwrap().count();
    }
    // The commands of the app read the files too.
    let _ = s.rig.tower.layouts_list();
    let _ = s.rig.tower.layout_get("mine", false).unwrap();
    settle();
    assert_eq!(s.changes.all(), Vec::<Vec<ModsChangedItem>>::new());
}

#[test]
fn t6_an_editor_save_gives_one_event_and_a_new_file_and_a_delete_give_theirs() {
    let s = setup(|c| c.user_group = Duration::ZERO);
    let folder = s.user.join("layouts");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("mine.json"), layout("mine")).unwrap();
    s.rig.tower.user_folder_start().unwrap();
    editor_save(&folder, "mine", &layout("mine").replace("agents", "floors"));
    settle();
    let all = s.changes.all();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(
        all[0],
        [ModsChangedItem {
            kind: "layout",
            id: "mine".into(),
            change: "changed",
            by_app: false,
            source_changed: None,
            valid: true,
            error: None,
        }]
    );
    editor_save(&folder, "bad", "{");
    wait_for("the new file", || s.changes.all().len() == 2);
    let added = &s.changes.all()[1][0];
    assert_eq!(
        (added.id.as_str(), added.change, added.valid),
        ("bad", "added", false)
    );
    assert!(added.error.as_deref().unwrap().contains("not valid JSON"));
    assert!(s.user.join("errors/layout-bad.error").is_file());
    fs::remove_file(folder.join("bad.json")).unwrap();
    wait_for("the removed file", || s.changes.all().len() == 3);
    let removed = &s.changes.all()[2][0];
    assert_eq!(
        (removed.id.as_str(), removed.change, removed.valid),
        ("bad", "removed", false)
    );
    assert!(!s.user.join("errors/layout-bad.error").exists());
}

#[test]
fn t6_with_no_debounce_the_same_save_gives_more_events() {
    let s = setup(|c| {
        c.user_debounce = Duration::ZERO;
        c.user_group = Duration::ZERO;
    });
    let folder = s.user.join("layouts");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("mine.json"), layout("mine")).unwrap();
    s.rig.tower.user_folder_start().unwrap();
    editor_save(&folder, "mine", &layout("mine").replace("agents", "floors"));
    settle();
    assert!(s.changes.all().len() > 1, "{:?}", s.changes.all());
}

#[test]
fn the_items_of_one_group_come_as_one_event() {
    let s = setup(|c| c.user_group = Duration::from_millis(300));
    let folder = s.user.join("layouts");
    s.rig.tower.user_folder_start().unwrap();
    editor_save(&folder, "one", &layout("one"));
    thread::sleep(Duration::from_millis(150));
    editor_save(&folder, "two", &layout("two"));
    settle();
    let all = s.changes.all();
    assert_eq!(all.len(), 1, "{all:?}");
    let ids: Vec<&str> = all[0].iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["one", "two"]);
}

#[test]
fn a_change_of_the_app_comes_one_time_with_by_app() {
    let s = setup(|c| c.user_group = Duration::ZERO);
    s.rig.tower.user_folder_start().unwrap();
    let tree: serde_json::Value = serde_json::from_str(&layout("x")).unwrap();
    s.rig.tower.layout_save_as("mine", &tree).unwrap();
    s.rig.tower.layout_delete("mine").unwrap();
    settle();
    let all = s.changes.all();
    let seen: Vec<(String, &str, bool)> = all
        .iter()
        .flatten()
        .map(|i| (i.id.clone(), i.change, i.by_app))
        .collect();
    assert_eq!(
        seen,
        [
            ("mine".into(), "added", true),
            ("mine".into(), "removed", true)
        ]
    );
    // The rescan finds nothing new.
    s.rig.tower.user_folder_rescan();
    assert_eq!(s.changes.all().len(), 2);
}

#[test]
fn the_rescan_sends_each_difference_that_the_watcher_did_not_see() {
    // No watcher in this test: the rescan alone.
    let s = setup(|_| {});
    let folder = s.user.join("layouts");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.json"), layout("a")).unwrap();
    {
        let tower = &s.rig.tower;
        tower.user_folder_rescan();
    }
    let all = s.changes.all();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0][0].id.as_str(), all[0][0].change), ("a", "added"));
    s.rig.tower.user_folder_rescan();
    assert_eq!(s.changes.all().len(), 1, "no event when nothing changed");
}
