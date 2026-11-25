//! The restore of the last team (milestone M3): the list that `shutdown` stores before it kills
//! the sessions, the list that a manual stop clears, the list that survives a restart of the
//! `Tower`, and the background resume with a pause and with a failure of one start.

mod app_support;

use app_support::{Rig, Shared, wait_for};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tower_core::app::Tower;
use tower_core::model::{CliKind, Employee};

/// Close the first `Tower` of the rig with `ceo`, `pm` and `eng` live, and open a second one on the
/// same config and the same floor, with the pause of the resume set to `pause`. The second `Tower`
/// writes its calls to `shared`.
fn restart(rig: &Rig, pause: Duration, shared: &Arc<Shared>) -> Tower {
    let socket = rig
        .root
        .path()
        .join(format!("restart-{:?}.sock", Instant::now()));
    Rig::make_tower(&rig.config, &socket, shared, move |cfg| {
        cfg.resume_pause = pause;
    })
}

/// A rig whose team (`ceo`, `pm`, `eng`) was live when the app closed.
fn closed_rig() -> Rig {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    for slug in ["ceo", "pm", "eng"] {
        rig.start(slug);
        rig.live_idle(slug);
    }
    rig.tower.shutdown();
    rig
}

#[test]
fn shutdown_stores_the_live_employees_before_it_kills_them_and_the_list_survives_a_restart() {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    rig.add_employee("qa", Some("pm"));
    // `qa` has no session. `eng` has one that the operator stopped before the close.
    for slug in ["ceo", "pm", "eng"] {
        rig.start(slug);
        rig.live_idle(slug);
    }
    // A session puts its mark when it starts, so the list is there before the close.
    let mut before = rig.db().resume_marks().unwrap();
    before.sort();
    assert_eq!(before, ["ceo", "eng", "pm"]);
    let eng = rig.live_idle("eng");
    rig.stop_and_wait(&eng);
    // The manual stop takes `eng` out of the list.
    let mut after_stop = rig.db().resume_marks().unwrap();
    after_stop.sort();
    assert_eq!(after_stop, ["ceo", "pm"]);

    rig.tower.shutdown();
    // The marks are the sessions that were live when the app closed.
    let mut marks = rig.db().resume_marks().unwrap();
    marks.sort();
    assert_eq!(marks, ["ceo", "pm"]);

    // A new Tower (a new run of the app) shows the list, managers first. It resumes nothing.
    let shared = Arc::new(Shared::default());
    let second = restart(&rig, Duration::from_millis(1), &shared);
    let view = second.floor_open(&rig.cwd).unwrap();
    assert_eq!(view.resumable, ["ceo", "pm"]);
    assert_eq!(view.resume_progress, None);
    assert!(
        shared.calls.lock().unwrap().is_empty(),
        "no start at the app start"
    );
    // A manual stop is not part of the team: `eng` is not in the list.
    assert!(!view.resumable.contains(&"eng".to_owned()));
}

#[test]
fn a_floor_with_no_live_session_at_the_close_keeps_its_old_list() {
    let rig = closed_rig();
    let first = rig.db().resume_marks().unwrap().len();
    assert_eq!(first, 3);
    // A second run that starts nothing and closes: the list stays.
    let shared = Arc::new(Shared::default());
    let second = restart(&rig, Duration::from_millis(1), &shared);
    second.floor_open(&rig.cwd).unwrap();
    second.shutdown();
    assert_eq!(rig.db().resume_marks().unwrap().len(), 3);
}

#[test]
fn a_manual_stop_takes_the_employee_out_of_the_list() {
    let rig = closed_rig();
    let shared = Arc::new(Shared::default());
    let second = restart(&rig, Duration::from_millis(1), &shared);
    let view = second.floor_open(&rig.cwd).unwrap();
    assert_eq!(view.resumable, ["ceo", "pm", "eng"]);
    let started = second.session_resume(&rig.cwd, "pm", None, 24, 80).unwrap();
    // `pm` is live now, so it leaves the visible list. It is still stored.
    assert_eq!(
        second.floor_open(&rig.cwd).unwrap().resumable,
        ["ceo", "eng"]
    );
    assert_eq!(rig.db().resume_marks().unwrap().len(), 3);
    second.session_stop(&started.session_id).unwrap();
    wait_for("the stop", || {
        rig.db().resume_marks().unwrap() == ["ceo".to_owned(), "eng".to_owned()]
    });
    assert_eq!(rig.db().resume_marks().unwrap(), ["ceo", "eng"]);
    // A third run sees the list without `pm`.
    second.shutdown();
    let third = restart(&rig, Duration::from_millis(1), &Arc::new(Shared::default()));
    assert_eq!(
        third.floor_open(&rig.cwd).unwrap().resumable,
        ["ceo", "eng"]
    );
}

#[test]
fn the_team_resumes_in_order_with_a_pause_and_a_failed_start_does_not_stop_the_others() {
    let rig = closed_rig();
    let shared = Arc::new(Shared::default());
    let second = restart(&rig, Duration::from_millis(300), &shared);
    let events = Arc::new(app_support::Events::default());
    second.set_observer(events.clone());
    // `pm` cannot start (the adapter refuses). `ceo` and `eng` must still resume.
    shared.fail_slugs.lock().unwrap().insert("pm".to_owned());
    assert_eq!(
        second.floor_open(&rig.cwd).unwrap().resumable,
        ["ceo", "pm", "eng"]
    );

    let started_at = Instant::now();
    let progress = second.team_resume(&rig.cwd).unwrap();
    assert_eq!((progress.done, progress.total), (0, 3));
    // The call returned at once, and the progress shows in the floor view.
    assert!(started_at.elapsed() < Duration::from_millis(250));
    let shown = second.floor_open(&rig.cwd).unwrap();
    assert_eq!(shown.resume_progress.as_ref().map(|p| p.total), Some(3));
    assert!(
        shown.resumable.is_empty(),
        "the button shows the progress, not a list"
    );
    // A second call while it runs is refused.
    let again = second.team_resume(&rig.cwd).unwrap_err().to_string();
    assert!(again.contains("resuming now"), "{again}");

    wait_for("the resume ends", || {
        second
            .floor_open(&rig.cwd)
            .unwrap()
            .resume_progress
            .is_none()
    });
    // Two pauses of 300 ms lie between three starts.
    assert!(
        started_at.elapsed() >= Duration::from_millis(600),
        "{:?}",
        started_at.elapsed()
    );
    // The order is the order of the list. `pm` failed, the others live, with a resume of the
    // last CLI session (the plan has the old CLI session ID).
    let calls = shared.calls.lock().unwrap().clone();
    let slugs: Vec<&str> = calls.iter().map(|c| c.slug.as_str()).collect();
    assert_eq!(slugs, ["ceo", "eng"]);
    assert!(calls.iter().all(|c| c.resume.is_some()), "{calls:?}");
    // The failure came as a notice with the name of the employee and the error.
    let notices = events.notices.lock().unwrap().clone();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].1, "resume_failed");
    assert!(notices[0].2.contains("Could not resume pm"), "{notices:?}");
    assert!(notices[0].2.contains("forced test failure"), "{notices:?}");
    // The list is empty for the live ones; `pm` stays in the list for a new try.
    let view = second.floor_open(&rig.cwd).unwrap();
    assert_eq!(view.resumable, ["pm"]);
    // With nothing to resume the call is an error.
    shared.fail_slugs.lock().unwrap().clear();
    second.team_resume(&rig.cwd).unwrap();
    wait_for("the second resume ends", || {
        second
            .floor_open(&rig.cwd)
            .unwrap()
            .resume_progress
            .is_none()
    });
    let error = second.team_resume(&rig.cwd).unwrap_err().to_string();
    assert!(error.contains("no session of the last team"), "{error}");
}

#[test]
fn an_employee_that_never_had_a_turn_or_is_gone_is_not_in_the_list() {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("pm"));
    rig.start("ceo");
    rig.live_idle("ceo");
    // `pm` starts but never gets a turn (a script that does nothing is not needed: the session is
    // stopped at once, before its first turn).
    let pm = rig.start("pm");
    rig.tower.shutdown();
    let marks = rig.db().resume_marks().unwrap();
    assert!(marks.contains(&"ceo".to_owned()));
    let _ = pm;
    // `eng` is removed from the team after the close.
    rig.db()
        .replace_resume_marks(&["ceo".to_owned(), "eng".to_owned(), "ghost".to_owned()], 1)
        .unwrap();
    let second = restart(&rig, Duration::from_millis(1), &Arc::new(Shared::default()));
    second.employee_remove(&rig.cwd, "eng").unwrap();
    let view = second.floor_open(&rig.cwd).unwrap();
    // `ghost` was never an employee. `eng` is removed. `eng` never started: it has no session.
    assert_eq!(view.resumable, ["ceo"]);
}

/// Finding M7: the list was written only at `shutdown`, so a crash lost it. Now a session puts its
/// mark when it starts. Two sessions start, the first Tower is NOT closed (a crash: the
/// `Drop` that calls `shutdown` does not run, the first Tower stays alive here), and a new Tower
/// on the same floor shows both.
#[test]
fn a_crash_of_the_app_keeps_the_sessions_that_were_live() {
    let rig = Rig::new();
    rig.create_floor();
    for slug in ["ceo", "pm"] {
        rig.start(slug);
        rig.live_idle(slug);
    }
    // No `shutdown`. The marks are in the database already.
    let mut marks = rig.db().resume_marks().unwrap();
    marks.sort();
    assert_eq!(marks, ["ceo", "pm"]);
    let shared = Arc::new(Shared::default());
    let second = restart(&rig, Duration::from_millis(1), &shared);
    let view = second.floor_open(&rig.cwd).unwrap();
    assert_eq!(view.resumable, ["ceo", "pm"]);
}

/// A session that ends by itself (the CLI exits) leaves the list. The setup session never enters.
#[test]
fn a_session_that_ends_by_itself_leaves_the_list_and_the_setup_session_never_enters() {
    let rig = Rig::new();
    rig.create_floor();
    for slug in ["ceo", "pm"] {
        rig.start(slug);
        rig.live_idle(slug);
    }
    let mut marks = rig.db().resume_marks().unwrap();
    marks.sort();
    assert_eq!(marks, ["ceo", "pm"]);
    // The CLI of `pm` ends: the fake CLI exits when it reads `/exit`.
    let pm = rig.live_idle("pm");
    rig.tower.pty_write(&pm, b"/exit 3\r").unwrap();
    wait_for("the end of the session of pm", || {
        rig.db().resume_marks().unwrap() == ["ceo"]
    });
    // The setup session has no mark, at the start and at the end.
    let setup = rig
        .tower
        .setup_start(&rig.cwd, tower_core::model::CliKind::Claude, 24, 80)
        .unwrap()
        .session_id;
    assert_eq!(rig.db().resume_marks().unwrap(), ["ceo"]);
    rig.stop_and_wait(&setup);
    assert_eq!(rig.db().resume_marks().unwrap(), ["ceo"]);
}

// ---- T-29: a change of CLI, and a fresh start on purpose --------------------------------------

/// The last call of the adapter for `slug`.
fn last_call(calls: &[app_support::Call], slug: &str) -> app_support::Call {
    calls
        .iter()
        .rev()
        .find(|c| c.slug == slug)
        .cloned()
        .unwrap_or_else(|| panic!("no call for {slug}"))
}

/// Give `slug` the CLI `cli` through `tower`.
fn set_cli(tower: &Tower, rig: &Rig, slug: &str, cli: CliKind) {
    let mut employee: Employee = tower
        .floor_open(&rig.cwd)
        .unwrap()
        .employees
        .into_iter()
        .find(|e| e.slug == slug)
        .expect("employee");
    employee.cli = cli;
    tower.employee_save(&rig.cwd, employee).unwrap();
}

/// The words of the operator: a change of CLI, then a new run of the app. The team resume, and a
/// start by another agent, must start the employee fresh with the new CLI. Before T-29 they gave
/// the CLI session ID of the old CLI to the new CLI (`resume: Some(..)`), and the new CLI failed.
#[test]
fn after_a_change_of_cli_the_team_resume_starts_a_new_session_of_the_new_cli() {
    let rig = closed_rig();
    let shared = Arc::new(Shared::default());
    let second = restart(&rig, Duration::from_millis(1), &shared);
    set_cli(&second, &rig, "eng", CliKind::Codex);

    let view = second.floor_open(&rig.cwd).unwrap();
    // `eng` is still in the list: the resume starts it fresh.
    assert_eq!(view.resumable, ["ceo", "pm", "eng"]);
    let eng = view.sessions.iter().find(|s| s.slug == "eng").unwrap();
    assert!(!eng.can_resume, "a session of the old CLI cannot resume");
    let pm = view.sessions.iter().find(|s| s.slug == "pm").unwrap();
    assert!(pm.can_resume, "no change of CLI for pm");

    second.team_resume(&rig.cwd).unwrap();
    wait_for("the resume ends", || {
        second
            .floor_open(&rig.cwd)
            .unwrap()
            .resume_progress
            .is_none()
    });
    let calls = shared.calls.lock().unwrap().clone();
    let slugs: Vec<&str> = calls.iter().map(|c| c.slug.as_str()).collect();
    assert_eq!(slugs, ["ceo", "pm", "eng"]);
    let eng_call = last_call(&calls, "eng");
    assert_eq!(eng_call.resume, None, "a new session, not a resume");
    assert!(
        eng_call.args.windows(2).any(|w| w == ["--kind", "codex"]),
        "the new CLI: {:?}",
        eng_call.args
    );
    assert!(
        eng_call.first_message.is_some(),
        "a new session gets the first message"
    );
    // The two others resume as before.
    assert!(last_call(&calls, "ceo").resume.is_some());
    assert!(last_call(&calls, "pm").resume.is_some());
    // The new session stores its CLI: the next resume of `eng` is a resume of the Codex session.
    let last = rig.db().last_session("eng").unwrap().unwrap();
    assert_eq!(last.cli, Some(CliKind::Codex));
}

/// A change of CLI, then a resume by the operator (`session_resume`) or a start by another agent
/// (`employee_start`): a new session of the new CLI, and no error.
#[test]
fn after_a_change_of_cli_a_resume_or_a_start_by_an_agent_is_a_new_session() {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("ceo"));
    rig.start("ceo");
    rig.live_idle("ceo");
    rig.start("eng");
    let eng = rig.live_idle("eng");
    rig.stop_and_wait(&eng);
    rig.make_codex("eng");

    // The operator presses "resume" (an old view) or the team resume: a fresh Codex session.
    let view = rig
        .tower
        .session_resume(&rig.cwd, "eng", None, 24, 80)
        .expect("a fresh start, not an error");
    let call = last_call(&rig.calls(), "eng");
    assert_eq!(call.resume, None);
    rig.wait_first_turn(&view.session_id);
    rig.stop_and_wait(&view.session_id);

    // Back to Claude: the last session is of Codex now, so `employee_start` starts fresh too.
    set_cli(&rig.tower, &rig, "eng", CliKind::Claude);
    let result = rig.tool(
        "ceo",
        "employee_start",
        json!({"employee": "eng", "message": "work"}),
    );
    assert!(!result.is_error, "{result:?}");
    assert!(
        result.text.contains("started a new session"),
        "{}",
        result.text
    );
    assert_eq!(last_call(&rig.calls(), "eng").resume, None);
}

/// `employee_start` with `fresh: true` starts a new session where the default resumes.
#[test]
fn employee_start_with_fresh_starts_a_new_session_and_the_default_still_resumes() {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("ceo"));
    rig.start("ceo");
    rig.live_idle("ceo");
    rig.start("eng");
    let first = rig.live_idle("eng");
    let first_cli_id = last_call(&rig.calls(), "eng").plan_cli_session_id;
    rig.stop_and_wait(&first);

    let result = rig.tool(
        "ceo",
        "employee_start",
        json!({"employee": "eng", "message": "new work", "fresh": true}),
    );
    assert!(!result.is_error, "{result:?}");
    assert!(
        result.text.contains("started a new session"),
        "{}",
        result.text
    );
    let call = last_call(&rig.calls(), "eng");
    assert_eq!(call.resume, None);
    assert_ne!(call.plan_cli_session_id, first_cli_id, "a new CLI session");
    let second = rig.live_idle("eng");
    rig.stop_and_wait(&second);

    // With no `fresh`, the default is a resume of the last session.
    let result = rig.tool(
        "ceo",
        "employee_start",
        json!({"employee": "eng", "message": "more work"}),
    );
    assert!(!result.is_error, "{result:?}");
    assert!(result.text.contains("resumed"), "{}", result.text);
    assert_eq!(
        last_call(&rig.calls(), "eng").resume,
        call.plan_cli_session_id
    );

    // A `fresh` that is not true or false is refused, and nothing is stored.
    let pending = rig.db().count_pending_messages("eng").unwrap();
    let result = rig.tool(
        "ceo",
        "employee_start",
        json!({"employee": "eng", "message": "x", "fresh": "yes"}),
    );
    assert!(result.is_error);
    assert!(result.text.contains("\"fresh\""), "{}", result.text);
    assert_eq!(rig.db().count_pending_messages("eng").unwrap(), pending);
}
