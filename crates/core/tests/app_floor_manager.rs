//! The Floor Manager (W spec C.2, W note 3, plan W1.15): the CLI choice in the app config, the
//! start in its own start folder with a token of the scope "floor", the resume, and the start
//! command in its `bwrap` view (test R-7, the app part).

mod app_support;

use app_support::{Rig, call_tool_with};
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use tower_core::app::FLOOR_MANAGER_FIRST_MESSAGE;
use tower_core::model::CliKind;
use tower_core::status::Status;

const FM: &str = "floor-manager";

fn last_fm_call(rig: &Rig) -> app_support::Call {
    rig.calls()
        .into_iter()
        .rev()
        .find(|c| c.slug == FM)
        .expect("a start of the Floor Manager")
}

fn texts(args: &[std::ffi::OsString]) -> Vec<String> {
    args.iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

/// The arguments that follow each `flag`.
fn after(args: &[String], flag: &str) -> Vec<String> {
    args.iter()
        .enumerate()
        .filter(|(_, a)| *a == flag)
        .map(|(i, _)| args[i + 1].clone())
        .collect()
}

#[test]
fn the_cli_of_the_floor_manager_is_in_the_app_config_and_a_start_needs_it() {
    let rig = Rig::new();
    rig.create_floor();
    assert_eq!(rig.tower.floor_manager_cli_get(&rig.cwd).unwrap(), None);
    let refused = rig.tower.floor_manager_start(&rig.cwd, 24, 80).unwrap_err();
    assert!(refused.to_string().starts_with("REFUSED:"), "{refused}");

    assert_eq!(
        rig.tower
            .floor_manager_cli_set(&rig.cwd, CliKind::Codex)
            .unwrap(),
        CliKind::Codex
    );
    assert_eq!(
        rig.tower.floor_manager_cli_get(&rig.cwd).unwrap(),
        Some(CliKind::Codex)
    );
    // In the app config, with the floor path as the key. Not in `floor.toml`, which an agent
    // can write.
    let config = fs::read_to_string(rig.config.join("programs.toml")).unwrap();
    assert!(config.contains("[floor_manager_cli]"), "{config}");
    assert!(config.contains(rig.cwd.to_str().unwrap()), "{config}");
    let floor_toml = fs::read_to_string(rig.cwd.join(".swarm/floor.toml")).unwrap();
    assert!(!floor_toml.contains("floor_manager"), "{floor_toml}");

    // Forget the floor: the choice goes too.
    rig.tower.floor_forget(&rig.cwd).unwrap();
    let config = fs::read_to_string(rig.config.join("programs.toml")).unwrap();
    assert!(!config.contains("floor_manager_cli"), "{config}");
}

#[test]
fn the_floor_manager_starts_in_its_folder_with_a_floor_token_and_resumes() {
    let rig = Rig::new();
    rig.create_floor();
    rig.tower
        .floor_manager_cli_set(&rig.cwd, CliKind::Claude)
        .unwrap();
    let view = rig.tower.floor_manager_start(&rig.cwd, 24, 80).unwrap();
    assert_eq!(view.slug, FM);
    rig.wait_first_turn(&view.session_id);

    let call = last_fm_call(&rig);
    let start = rig.tower.floor_manager_folder(&rig.cwd);
    assert!(start.starts_with(&rig.config), "{}", start.display());
    assert_eq!(call.cwd, start);
    let mode = fs::metadata(&start).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
    assert!(start.join("claude").is_dir());
    assert_eq!(
        call.first_message.as_deref(),
        Some(FLOOR_MANAGER_FIRST_MESSAGE)
    );
    let instructions = call.instructions.as_deref().unwrap();
    assert!(
        instructions.starts_with("You are Floor Manager, the Floor Manager on this floor."),
        "{instructions}"
    );
    assert!(instructions.contains("## Your job: the Floor Manager"));
    // No team in its instructions: it is not in the hierarchy.
    assert!(!instructions.contains("## Your place in the team"));

    // The token has the scope "floor": the floor tools work, the tools of an employee do not.
    let token = call.mcp.as_ref().expect("the MCP server").token.clone();
    let url = rig.tower.mcp_url().to_owned();
    let listed = call_tool_with(&url, &token, "employee_list", json!({"project": "main"}));
    assert!(!listed.is_error, "{}", listed.text);
    assert!(listed.text.contains("\"ceo\""), "{}", listed.text);
    for tool in ["task_list", "org_chart", "inbox"] {
        let refused = call_tool_with(&url, &token, tool, json!({}));
        assert!(refused.is_error, "{tool}: {}", refused.text);
    }

    // The floor view has its session, and it is not an employee.
    let floor = rig.tower.floor_open(&rig.cwd).unwrap();
    assert!(floor.sessions.iter().any(|s| s.slug == FM));
    assert!(floor.employees.iter().all(|e| e.slug != FM));
    // An employee start of its slug is refused.
    assert!(rig.tower.session_start(&rig.cwd, FM, None, 24, 80).is_err());

    // Stop, then start again: it resumes its last session.
    rig.stop_and_wait(&view.session_id);
    let floor = rig.tower.floor_open(&rig.cwd).unwrap();
    let stopped = floor.sessions.iter().find(|s| s.slug == FM).unwrap();
    assert!(stopped.can_resume, "{stopped:?}");
    let again = rig.tower.floor_manager_start(&rig.cwd, 24, 80).unwrap();
    assert_ne!(again.session_id, view.session_id);
    let call = last_fm_call(&rig);
    assert!(call.resume.is_some(), "{call:?}");
    assert_eq!(call.first_message, None);
}

/// A `bwrap` in the session PATH that runs the real one of the machine. `None` when the machine
/// has no `/usr/bin/bwrap`.
fn real_bwrap(tools: &Path) -> Option<PathBuf> {
    let real = Path::new("/usr/bin/bwrap");
    if !real.exists() {
        eprintln!("SKIP: no /usr/bin/bwrap on this machine");
        return None;
    }
    let wrapper = tools.join("bwrap");
    fs::write(&wrapper, "#!/bin/sh\nexec /usr/bin/bwrap \"$@\"\n").unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let node = tools.join("node");
    fs::write(&node, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    Some(wrapper)
}

/// R-7 (the app part): with a working `bwrap`, the start command of the Floor Manager is the
/// view: a `tmpfs` over the floor and over the config folder of the app, each then read-only;
/// the only writable bind is the start folder. The CLI (here `fake-cli`) runs in it and its
/// hooks reach the app. With no working `bwrap` (the rig default) it starts with no view.
#[test]
fn r7_the_floor_manager_starts_in_its_bwrap_view() {
    let Some((tools, rig)) = view_rig() else {
        return;
    };
    let wrapper = tools.path().join("bwrap");
    rig.tower
        .floor_manager_cli_set(&rig.cwd, CliKind::Claude)
        .unwrap();
    let view = rig.tower.floor_manager_start(&rig.cwd, 24, 80).unwrap();
    rig.wait_first_turn(&view.session_id);

    let (program, args) = rig.tower.test_floor_manager_spawn().expect("a start");
    assert_eq!(program, wrapper);
    let args = texts(&args);
    let floor = rig.cwd.display().to_string();
    let config = rig.config.display().to_string();
    let start = rig
        .tower
        .floor_manager_folder(&rig.cwd)
        .display()
        .to_string();
    let tmpfs = after(&args, "--tmpfs");
    let remount = after(&args, "--remount-ro");
    for hidden in [&floor, &config] {
        assert!(tmpfs.contains(hidden), "{hidden} in {args:?}");
        assert!(remount.contains(hidden), "{hidden} read-only in {args:?}");
    }
    assert_eq!(after(&args, "--bind"), [start.clone()]);
    assert!(args.contains(&"--ro-bind".to_owned()));
    let cut = args.iter().position(|a| a == "--").unwrap();
    assert_eq!(
        args[cut + 1],
        app_support::bin("fake-cli").display().to_string()
    );
    // The CLI ran in the view: its files are in the start folder, none in the floor.
    assert!(fs::read_dir(&start).unwrap().count() > 1);
}

/// A rig whose sessions find a working `bwrap` (the real one of the machine). `None` (and a
/// SKIP line) when the machine has none that works.
fn view_rig() -> Option<(tempfile::TempDir, Rig)> {
    let tools = tempfile::TempDir::new().unwrap();
    real_bwrap(tools.path())?;
    let rig = Rig::new();
    rig.tower
        .programs_set("node", tools.path().join("node").to_str().unwrap())
        .unwrap();
    rig.create_floor();
    let probe = rig.tower.codex_sandbox_probe().unwrap();
    if probe.state != tower_core::app::SandboxState::Works {
        eprintln!("SKIP: bwrap does not work here: {}", probe.detail);
        return None;
    }
    Some((tools, rig))
}

/// The view lives as long as its session, not as long as the thread that started it. The app
/// starts a session on a pool thread, and an idle pool thread ends after some seconds. With
/// `--die-with-parent`, the end of that thread killed `bwrap` and the CLI: in the real app the
/// Floor Manager stopped 10 s after its start (T-113).
#[test]
fn the_view_lives_after_the_thread_that_started_it_ends() {
    let Some((_tools, rig)) = view_rig() else {
        return;
    };
    rig.tower
        .floor_manager_cli_set(&rig.cwd, CliKind::Claude)
        .unwrap();
    let tower = rig.tower.clone();
    let cwd = rig.cwd.clone();
    // The thread lives a short time after the start, as an idle pool thread does, then ends.
    let view = std::thread::spawn(move || {
        let view = tower.floor_manager_start(&cwd, 24, 80).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        view
    })
    .join()
    .unwrap();
    rig.wait_first_turn(&view.session_id);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let floor = rig.tower.floor_open(&rig.cwd).unwrap();
    let session = floor.sessions.iter().find(|s| s.slug == FM).unwrap();
    assert_ne!(session.status, Status::Stopped, "{session:?}");
}

/// With no working `bwrap` (the rig default), a Codex or OpenCode Floor Manager is refused: it
/// has a shell and could read each file. Claude still starts, with no view: it has no tool.
/// DECISION (Maya for the operator, 2026-12-02).
#[test]
fn with_no_working_bwrap_the_floor_manager_starts_with_no_view() {
    let rig = Rig::new();
    rig.tower
        .programs_set("opencode", app_support::bin("fake-cli").to_str().unwrap())
        .unwrap();
    rig.create_floor();
    for cli in [CliKind::Codex, CliKind::Opencode] {
        rig.tower.floor_manager_cli_set(&rig.cwd, cli).unwrap();
        let error = rig
            .tower
            .floor_manager_start(&rig.cwd, 24, 80)
            .unwrap_err()
            .to_string();
        assert!(error.starts_with("REFUSED:"), "{error}");
        assert!(error.contains("Pick Claude"), "{error}");
        assert!(rig.tower.test_floor_manager_spawn().is_none(), "{cli:?}");
    }
    rig.tower
        .floor_manager_cli_set(&rig.cwd, CliKind::Claude)
        .unwrap();
    let view = rig.tower.floor_manager_start(&rig.cwd, 24, 80).unwrap();
    rig.wait_first_turn(&view.session_id);
    let (program, _) = rig.tower.test_floor_manager_spawn().expect("a start");
    assert_eq!(program, app_support::bin("fake-cli"));
}
