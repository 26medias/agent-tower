//! T-34: an employee with open work (a waiting message, or a task in `todo` or `in_progress`) and
//! no live session gets a start by the app, at the app start and during the run. An employee
//! whose session the operator stopped by hand does not.
//!
//! The tests turn the floor watcher on (it runs `start_open_work`), so they use only the API that
//! main has: on main nothing starts, and each test fails.

mod app_support;

use app_support::{Rig, Shared, lock, wait_for};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tower_core::app::Tower;

/// The pause of the floor watcher in these tests.
const WATCH: Duration = Duration::from_millis(100);

fn ok(result: &app_support::ToolResult) -> &str {
    assert!(!result.is_error, "{result:?}");
    &result.text
}

/// A second `Tower` on the same config and floor (a new run of the app), with the watcher on.
fn restart(rig: &Rig, shared: &Arc<Shared>) -> Tower {
    let socket = rig
        .root
        .path()
        .join(format!("restart-{:?}.sock", Instant::now()));
    Rig::make_tower(&rig.config, &socket, shared, |cfg| {
        cfg.floor_watch = Some(WATCH);
    })
}

fn wait_delivered(rig: &Rig, to: &str) {
    wait_for("the messages are delivered", || {
        rig.db().count_pending_messages(to).unwrap() == 0
    });
}

#[test]
fn after_a_restart_each_employee_with_open_work_gets_a_session_but_not_one_that_the_operator_stopped()
 {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    rig.add_employee("qa", Some("pm"));
    rig.add_employee("doc", Some("pm"));
    for slug in ["ceo", "pm", "eng", "doc"] {
        rig.start(slug);
        rig.live_idle(slug);
    }
    // `eng` has an open task.
    ok(&rig.tool(
        "pm",
        "task_create",
        json!({"title": "Work", "description": "Do it"}),
    ));
    ok(&rig.tool(
        "pm",
        "task_assign",
        json!({"task": "T-1", "employee": "eng"}),
    ));
    wait_delivered(&rig, "eng");
    // `qa` has a waiting message that no sender may start (`eng` is not its manager).
    ok(&rig.tool(
        "eng",
        "send",
        json!({"to": "qa", "text": "Please check the build."}),
    ));
    // `doc` has an open task too, but the operator stops its session by hand.
    ok(&rig.tool(
        "pm",
        "task_create",
        json!({"title": "Docs", "description": "Write them"}),
    ));
    ok(&rig.tool(
        "pm",
        "task_assign",
        json!({"task": "T-2", "employee": "doc"}),
    ));
    wait_delivered(&rig, "doc");
    let doc = rig.live_idle("doc");
    rig.stop_and_wait(&doc);
    // All sessions stop: the app closes.
    rig.tower.shutdown();

    // The app starts again. Nobody clicks anything.
    let shared = Arc::new(Shared::default());
    let second = restart(&rig, &shared);
    second.floor_open(&rig.cwd).unwrap();
    let started = |slug: &str| lock(&shared.calls).iter().find(|c| c.slug == slug).cloned();
    wait_for("eng and qa get a session", || {
        started("eng").is_some() && started("qa").is_some()
    });
    // `eng` reads its open task in its first message.
    let eng = started("eng").unwrap();
    let first = eng.first_message.expect("a first message");
    // The sender is the person who gave the task (`pm`), not the operator.
    assert!(
        first.contains("[task T-1 from Maya (Project Manager)]"),
        "{first}"
    );
    assert!(first.contains("> Title: Work"), "{first}");
    assert!(
        first.contains("The app started your session again, because task T-1 is open"),
        "{first}"
    );
    // `qa` gets the waiting message.
    let qa = started("qa").unwrap();
    assert!(
        qa.first_message
            .as_deref()
            .is_some_and(|text| text.contains("Please check the build.")),
        "{:?}",
        qa.first_message
    );
    // Some passes later: `doc` (stopped by hand) and the employees with no open work have no
    // session.
    std::thread::sleep(WATCH * 10);
    for slug in ["doc", "ceo", "pm"] {
        assert!(started(slug).is_none(), "{slug} was started");
    }
    // Each employee is started one time only.
    assert_eq!(
        lock(&shared.calls)
            .iter()
            .filter(|c| c.slug == "eng")
            .count(),
        1
    );
    second.shutdown();
}

#[test]
fn during_the_run_a_waiting_message_starts_its_receiver_and_a_stop_by_hand_is_kept() {
    let rig = Rig::with(|cfg| cfg.floor_watch = Some(WATCH));
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    rig.add_employee("qa", Some("pm"));
    rig.start("eng");
    rig.live_idle("eng");
    // `eng` may not start `qa`: the message waits, and then the app starts `qa`.
    let result = rig.tool("eng", "send", json!({"to": "qa", "text": "Hello qa."}));
    assert!(ok(&result).contains("you may not start it"), "{result:?}");
    wait_for("the app starts qa", || {
        rig.calls().iter().any(|c| c.slug == "qa")
    });
    rig.live_idle("qa");
    wait_delivered(&rig, "qa");
    // The UI is told as for each start: "The app started QA".
    rig.events.wait("the start event", |e| {
        e.started
            .lock()
            .unwrap()
            .iter()
            .any(|(_, s)| s.slug == "qa" && s.by_name == "The app")
    });

    // `doc`: the operator starts it and then stops it by hand (no start by the app before, so
    // the wait of `AUTO_START_RETRY` does not hide anything). A message for it waits, and the
    // app does not start it.
    rig.add_employee("doc", Some("pm"));
    rig.start("doc");
    let doc = rig.live_idle("doc");
    rig.stop_and_wait(&doc);
    // The status thread writes the mark just after the `stopped` view.
    wait_for("the stop mark", || rig.db().has_stop_mark("doc").unwrap());
    ok(&rig.tool("eng", "send", json!({"to": "doc", "text": "For doc."})));
    std::thread::sleep(WATCH * 10);
    assert_eq!(
        rig.calls().iter().filter(|c| c.slug == "doc").count(),
        1,
        "the app did not start doc again"
    );
    // The operator starts `doc`: the stop is over, and the message goes out.
    rig.start("doc");
    assert!(!rig.db().has_stop_mark("doc").unwrap());
    wait_delivered(&rig, "doc");
}

/// A rig with the watcher on, and a short retry wait of `start_open_work`.
fn rig_with_retry(retry: Duration) -> Rig {
    let hooks = Arc::new(tower_core::app::TestHooks::default());
    *hooks.auto_start_retry.lock().unwrap() = Some(retry);
    Rig::with(move |cfg| {
        cfg.floor_watch = Some(WATCH);
        cfg.test_hooks = hooks;
    })
}

fn starts_of(rig: &Rig, slug: &str) -> usize {
    rig.calls().iter().filter(|c| c.slug == slug).count()
}

fn notices_with(rig: &Rig, part: &str) -> usize {
    rig.events
        .notices
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, kind, text)| kind == "resume_failed" && text.contains(part))
        .count()
}

/// T-64 findings 2 and 3: a CLI that ends at once (a login that expired, a plan at its limit) is
/// started one time, then one time more after the retry wait, and then no more until new work
/// comes. Without the retry wait (mutation M3) it starts at each pass of the watcher.
#[test]
fn a_cli_that_ends_at_once_is_started_once_then_once_more_after_the_wait_then_not_until_new_work() {
    // The check is on the time between the two starts, not on a count in a sleep, so a slow
    // machine cannot make it pass without the wait: without it the second start comes as soon as
    // the first CLI ended (some 100 ms).
    const RETRY: Duration = Duration::from_secs(4);
    let rig = rig_with_retry(RETRY);
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    rig.add_employee("qa", Some("pm"));
    rig.set_script("qa", "exit-at-once");
    rig.start("eng");
    rig.live_idle("eng");
    ok(&rig.tool("eng", "send", json!({"to": "qa", "text": "One."})));
    wait_for("the first start of qa", || starts_of(&rig, "qa") >= 1);
    let first = Instant::now();
    wait_for("the second start of qa", || starts_of(&rig, "qa") >= 2);
    let gap = first.elapsed();
    assert!(
        gap >= RETRY - Duration::from_millis(500),
        "the second start came {gap:?} after the first, before the retry wait of {RETRY:?}"
    );
    assert_eq!(starts_of(&rig, "qa"), 2);
    // Two starts in a row ended before a turn: the app stops, with one notice.
    wait_for("the notice that the app stops", || {
        notices_with(&rig, "The app stopped the automatic starts of QA") == 1
    });
    std::thread::sleep(RETRY + WATCH * 5);
    assert_eq!(
        starts_of(&rig, "qa"),
        2,
        "no start after the second failure"
    );
    assert_eq!(
        notices_with(&rig, "The app stopped the automatic starts of QA"),
        1
    );
    // New work comes: the app tries again.
    ok(&rig.tool("eng", "send", json!({"to": "qa", "text": "Two."})));
    wait_for("a start for the new work", || starts_of(&rig, "qa") == 3);
}

/// T-64 finding 3: `/exit` that the operator types in the terminal is a stop by hand.
#[test]
fn an_exit_that_the_operator_types_is_a_stop_by_hand() {
    let rig = rig_with_retry(Duration::from_millis(100));
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    rig.add_employee("doc", Some("pm"));
    rig.start("eng");
    rig.live_idle("eng");
    rig.start("doc");
    let doc = rig.live_idle("doc");
    rig.tower.pty_write(&doc, b"/exit").unwrap();
    rig.tower.pty_write(&doc, b"\r").unwrap();
    rig.events
        .wait_status(&doc, tower_core::status::Status::Stopped);
    wait_for("the stop mark", || rig.db().has_stop_mark("doc").unwrap());
    ok(&rig.tool("eng", "send", json!({"to": "doc", "text": "For doc."})));
    std::thread::sleep(WATCH * 10);
    assert_eq!(starts_of(&rig, "doc"), 1, "the app did not start doc again");
}

/// Open tasks `(id, parent, assignee, status)`, written in the store as the board would have
/// them (no start, no message), in ONE transaction: a pass of the watcher sees all or none.
fn put_tasks(rig: &Rig, tasks: &[(i64, Option<i64>, &str, &str)]) {
    let mut conn = rusqlite::Connection::open(rig.cwd.join(".swarm/state/floor.db")).unwrap();
    conn.busy_timeout(Duration::from_secs(10)).unwrap();
    let tx = conn.transaction().unwrap();
    for (id, parent, assignee, status) in tasks {
        tx.execute(
            "INSERT INTO tasks (id, title, description, parent_id, creator, assignee, assigner, status, created_at, updated_at)
             VALUES (?1, ?2, '', ?3, 'ceo', ?4, 'ceo', ?5, 1, 1)",
            rusqlite::params![id, format!("Task {id}"), parent, assignee, status],
        )
        .unwrap();
    }
    tx.commit().unwrap();
}

/// T-64 finding 5: a task with an open sub-task is not open work for its assignee.
#[test]
fn a_parent_task_with_an_open_sub_task_does_not_start_its_assignee() {
    let rig = rig_with_retry(Duration::from_millis(100));
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    put_tasks(
        &rig,
        &[(1, None, "pm", "in_progress"), (2, Some(1), "eng", "todo")],
    );
    wait_for("eng starts for its sub-task", || {
        starts_of(&rig, "eng") == 1
    });
    std::thread::sleep(WATCH * 10);
    assert_eq!(starts_of(&rig, "pm"), 0, "the parent task is not open work");
    // The sub-task is done: the parent task is open work again.
    let conn = rusqlite::Connection::open(rig.cwd.join(".swarm/state/floor.db")).unwrap();
    conn.busy_timeout(Duration::from_secs(10)).unwrap();
    conn.execute("UPDATE tasks SET status = 'done' WHERE id = 2", [])
        .unwrap();
    wait_for("pm starts for its task", || starts_of(&rig, "pm") == 1);
}

/// The operator turns the starts for open work off in `floor.toml`, and on again.
#[test]
fn auto_start_false_in_floor_toml_turns_the_starts_off() {
    let rig = rig_with_retry(Duration::from_millis(100));
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    rig.add_employee("qa", Some("pm"));
    let file = rig.cwd.join(".swarm/floor.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    // A key at the top of the file (a TOML key after a table would be in the table).
    std::fs::write(&file, format!("auto_start = false\n{text}")).unwrap();
    rig.start("eng");
    rig.live_idle("eng");
    ok(&rig.tool("eng", "send", json!({"to": "qa", "text": "Waits."})));
    std::thread::sleep(WATCH * 10);
    assert_eq!(
        starts_of(&rig, "qa"),
        0,
        "no start while auto_start is false"
    );
    // On again (no restart of the app): the start comes.
    std::fs::write(&file, &text).unwrap();
    wait_for("qa starts", || starts_of(&rig, "qa") == 1);
}
