//! The check tasks of the Efficiency Officer (W spec C.5, plan W1.14): test E-1.
//!
//! Each trigger makes one check task for each cause and stall, and at most `daily_limit` in 24
//! hours. Red on a check task at each sweep. The tests call the sweep by hand (the floor watcher
//! is off in the rig) and use short `[efficiency]` values in `floor.toml`.

mod app_support;

use app_support::Rig;
use serde_json::json;
use std::fs;
use std::thread;
use std::time::Duration;
use tower_core::app::EFFICIENCY_OFFICER;
use tower_core::store::{TaskRecord, TaskStatus};

/// Write the table `[efficiency]` of `floor.toml`.
fn set_efficiency(rig: &Rig, table: &str) {
    let path = rig.cwd.join(".swarm/floor.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{text}\n[efficiency]\n{table}\n")).unwrap();
}

/// The check tasks: the tasks that the app made for the Efficiency Officer.
fn checks(rig: &Rig) -> Vec<TaskRecord> {
    rig.tower
        .task_list(&rig.cwd)
        .unwrap()
        .into_iter()
        .filter(|task| task.title.starts_with("Check "))
        .collect()
}

/// A floor with `eng` and `qa` (managers: the ceo) and a live `ceo`, so the floor is active.
fn rig() -> Rig {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("ceo"));
    rig.add_employee("qa", Some("ceo"));
    rig.start("ceo");
    rig.live_idle("ceo");
    rig
}

fn task_for(rig: &Rig, title: &str, slug: &str) -> i64 {
    let task = rig.tower.task_create(&rig.cwd, title, "Do it.").unwrap();
    rig.tower.task_assign(&rig.cwd, task.id, slug).unwrap();
    task.id
}

fn sweeps(rig: &Rig, count: usize) {
    for _ in 0..count {
        rig.tower.efficiency_sweep();
    }
}

/// E-1, the cause `stuck`: one check task for a stalled task, not one at each sweep. A new stall
/// of the same task (after a new event) makes a new one.
#[test]
fn e1_a_stuck_task_gets_one_check_task_and_not_one_at_each_sweep() {
    let rig = rig();
    // 0.0001 hours = 0.36 s. The other triggers are off.
    set_efficiency(
        &rig,
        "stuck_hours = 0.0001\nwaiting_minutes = 0\nrepair_rounds = 0",
    );
    let id = task_for(&rig, "Build the login", "eng");
    // The first sweep starts the floor activity: no stall yet.
    sweeps(&rig, 1);
    assert!(checks(&rig).is_empty());
    thread::sleep(Duration::from_millis(500));
    sweeps(&rig, 5);
    let found = checks(&rig);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].title,
        format!("Check a stuck task: T-{id} Build the login")
    );
    assert_eq!(found[0].assignee.as_deref(), Some(EFFICIENCY_OFFICER));
    assert!(
        found[0].description.contains("ENG"),
        "{}",
        found[0].description
    );

    // A new event, then a new stall: one more check task.
    rig.tower
        .task_update(&rig.cwd, id, TaskStatus::Blocked, Some("waits for a key"))
        .unwrap();
    sweeps(&rig, 3);
    assert_eq!(checks(&rig).len(), 1);
    thread::sleep(Duration::from_millis(500));
    sweeps(&rig, 3);
    assert_eq!(checks(&rig).len(), 2);
}

/// E-1, the daily limit: at most `daily_limit` check tasks in 24 hours for the floor.
#[test]
fn e1_the_daily_limit_holds_the_check_tasks() {
    let rig = rig();
    set_efficiency(
        &rig,
        "stuck_hours = 0.0001\nwaiting_minutes = 0\nrepair_rounds = 0\ndaily_limit = 2",
    );
    for n in 1..=4 {
        task_for(&rig, &format!("Work {n}"), "eng");
    }
    sweeps(&rig, 1);
    thread::sleep(Duration::from_millis(500));
    sweeps(&rig, 4);
    assert_eq!(checks(&rig).len(), 2);
}

/// E-1, the cause `waiting`: a message waits while its target has no session. One check task
/// for the pair.
#[test]
fn e1_a_waiting_message_gets_one_check_task_for_the_pair() {
    let rig = rig();
    // 0.005 minutes = 0.3 s.
    set_efficiency(
        &rig,
        "stuck_hours = 0\nwaiting_minutes = 0.005\nrepair_rounds = 0",
    );
    rig.start("eng");
    rig.live_idle("eng");
    // `eng` may not start `qa`, so the messages wait for a session of `qa`.
    for text in ["first", "second"] {
        let answer = rig.tool("eng", "send", json!({"to": "qa", "text": text}));
        assert!(!answer.is_error, "{}", answer.text);
    }
    sweeps(&rig, 1);
    assert!(checks(&rig).is_empty(), "too early");
    thread::sleep(Duration::from_millis(500));
    sweeps(&rig, 4);
    let found = checks(&rig);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].title, "Check a waiting message: ENG to QA");
    assert!(
        found[0]
            .description
            .starts_with("2 message(s) from ENG to QA wait"),
        "{}",
        found[0].description
    );
    assert!(found[0].description.contains("has no session"));
}

/// E-1, the cause `repair`: a task starts its 3rd repair round (3 send-backs from `review`).
#[test]
fn e1_the_third_repair_round_gets_one_check_task() {
    let rig = rig();
    set_efficiency(&rig, "stuck_hours = 0\nwaiting_minutes = 0");
    let id = task_for(&rig, "Fix the login", "eng");
    let status = |status: TaskStatus| {
        rig.tower
            .task_update(&rig.cwd, id, status, Some("note"))
            .unwrap();
    };
    status(TaskStatus::InProgress);
    for round in 1..=3 {
        status(TaskStatus::Review);
        sweeps(&rig, 2);
        assert!(checks(&rig).is_empty(), "round {round}");
        status(TaskStatus::InProgress);
    }
    sweeps(&rig, 4);
    let found = checks(&rig);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].title,
        format!("Check the repair rounds of T-{id} Fix the login")
    );
}

/// No Efficiency Officer in the team, or a trigger at 0: no check task.
#[test]
fn a_team_with_no_efficiency_officer_or_a_trigger_at_0_gets_no_check_task() {
    let rig = rig();
    set_efficiency(
        &rig,
        "stuck_hours = 0\nwaiting_minutes = 0\nrepair_rounds = 0",
    );
    task_for(&rig, "Work", "eng");
    sweeps(&rig, 1);
    thread::sleep(Duration::from_millis(300));
    sweeps(&rig, 2);
    assert!(checks(&rig).is_empty());

    let rig = rig_with_stuck_and_no_officer();
    assert!(checks(&rig).is_empty());
}

fn rig_with_stuck_and_no_officer() -> Rig {
    let rig = rig();
    rig.tower
        .employee_remove(&rig.cwd, EFFICIENCY_OFFICER)
        .unwrap();
    set_efficiency(&rig, "stuck_hours = 0.0001");
    task_for(&rig, "Work", "eng");
    sweeps(&rig, 1);
    thread::sleep(Duration::from_millis(500));
    sweeps(&rig, 2);
    rig
}
