//! The commands and events of `docs/ipc-m1.md`, called through the real IPC path of Tauri (the
//! mock runtime: argument names, JSON conversion, error texts, events). The sessions are the
//! real `fake-cli`. The channel of `session_attach` is not covered here (it needs a webview).

use agent_tower_lib::{install_tower, register_commands};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::{Duration, Instant};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{Listener, WebviewWindow, WebviewWindowBuilder};
use tower_core::adapter::{CliAdapter, SpawnPlan, StartContext};
use tower_core::app::{Tower, TowerConfig};
use tower_core::env::build_env;
use tower_core::login_env::LoginEnvSource;
use tower_core::model::CliKind;
use tower_core::programs::Resolver;
use tower_core::pty::SpawnSpec;

fn bin(name: &str) -> PathBuf {
    static BUILD: Once = Once::new();
    BUILD.call_once(|| {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let status = Command::new(cargo)
            .args(["build", "--quiet", "-p", "fakecli", "-p", "tower-hook"])
            .current_dir(root)
            .status()
            .expect("run cargo build");
        assert!(status.success(), "cargo build of the test programs failed");
    });
    let exe = std::env::current_exe().expect("test executable path");
    exe.parent()
        .and_then(Path::parent)
        .expect("target folder")
        .join(name)
}

/// The MCP tokens that the app of ONE test gave to its sessions: (slug, token). Each `App` has
/// its own list. A list that all tests share (a `static`) lets a test read the token of a session
/// of another test, which is a token for another Tower.
type Tokens = Arc<Mutex<Vec<(String, String)>>>;

/// Starts `fake-cli` in place of a CLI. The first message is the positional argument. The
/// second field is the token list of the test that owns this adapter.
struct FakeAdapter(CliKind, Tokens);

impl FakeAdapter {
    fn build(&self, ctx: &StartContext, cli_id: &str) -> tower_core::adapter::Result<SpawnPlan> {
        let mut args: Vec<OsString> = vec![
            "--hook".into(),
            ctx.hook_program.clone().into_os_string(),
            "--cli-session-id".into(),
            cli_id.into(),
        ];
        if self.0 == CliKind::Codex {
            args.extend(["--kind".into(), "codex".into()]);
        }
        // An employee with the slug `asker` asks a permission question at its first prompt.
        if ctx.employee.slug == "asker" {
            args.extend(["--script".into(), "perm-dialog".into()]);
        }
        if let Some(message) = &ctx.first_message {
            args.push(message.into());
        }
        if let Some(mcp) = &ctx.mcp {
            self.1
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((ctx.employee.slug.clone(), mcp.token.clone()));
        }
        let extra: Vec<(OsString, OsString)> = vec![
            ("TOWER_SESSION".into(), ctx.app_session_id.clone().into()),
            ("TOWER_SOCKET".into(), ctx.socket.clone().into_os_string()),
        ];
        Ok(SpawnPlan {
            spec: SpawnSpec {
                program: bin("fake-cli"),
                args,
                env: build_env(&ctx.parent_env, &extra, &[])?,
                cwd: ctx.cwd.clone(),
                rows: ctx.rows,
                cols: ctx.cols,
                log: ctx.log.clone(),
            },
            cli_session_id: Some(cli_id.to_owned()),
        })
    }
}

impl CliAdapter for FakeAdapter {
    fn start(&self, ctx: &StartContext) -> tower_core::adapter::Result<SpawnPlan> {
        self.build(ctx, "cli-session-1")
    }

    fn resume(&self, ctx: &StartContext, id: &str) -> tower_core::adapter::Result<SpawnPlan> {
        self.build(ctx, id)
    }
}

struct App {
    webview: WebviewWindow<MockRuntime>,
    events: Arc<Mutex<Vec<(String, Value)>>>,
    dir: tempfile::TempDir,
    cwd: PathBuf,
    mcp_url: String,
    tokens: Tokens,
    _app: tauri::App<MockRuntime>,
}

fn app() -> App {
    app_with(None)
}

/// An app whose Tower checks the floor folders every `watch` (`None`: no watcher).
fn app_with(watch: Option<Duration>) -> App {
    app_full(watch, None)
}

/// `app_with`, and `tools` (a folder with a `node` and a fake `bwrap`) first in the session PATH.
fn app_full(watch: Option<Duration>, tools: Option<&Path>) -> App {
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let cwd = base.join("project");
    std::fs::create_dir(&cwd).unwrap();
    let mut config = TowerConfig::new(base.join("config"));
    config.socket_path = Some(base.join("hook.sock"));
    config.floor_watch = watch;
    config.hook_program = Some(bin("tower-hook"));
    config.resolver = Resolver {
        shell: None,
        known_dirs: vec![],
        shell_timeout: Duration::from_secs(1),
    };
    config.parent_env = [("HOME", "/tmp")]
        .iter()
        .map(|(k, v)| (OsString::from(k), OsString::from(v)))
        .collect();
    // No test runs a real login shell.
    config.login_env = LoginEnvSource::Fixed(None);
    let tokens: Tokens = Arc::default();
    let adapter_tokens = Arc::clone(&tokens);
    config.adapters =
        Arc::new(move |kind| Box::new(FakeAdapter(kind, Arc::clone(&adapter_tokens))));
    // The Codex home is a folder of the test, never the real one.
    config.codex_home = Some(base.join("codex-home"));
    // The user folder of the layouts is a folder of the test, never the real one.
    config.user_dir = Some(base.join("user"));
    // No test reaches the real image API, also not by mistake.
    config.image_api_base = "http://127.0.0.1:1".to_owned();
    let tower = Arc::new(Tower::new(config).unwrap());
    let mcp_url = tower.mcp_url().to_owned();
    for name in ["claude", "codex"] {
        tower
            .programs_set(name, bin("fake-cli").to_str().unwrap())
            .unwrap();
    }
    match tools {
        Some(tools) => tower
            .programs_set("node", tools.join("node").to_str().unwrap())
            .unwrap(),
        None => tower.programs_set("node", "/bin/true").unwrap(),
    };

    let app = register_commands(mock_builder())
        .build(mock_context(noop_assets()))
        .unwrap();
    install_tower(&app, tower);
    let events = Arc::new(Mutex::new(Vec::new()));
    for name in [
        "session-changed",
        "floor-changed",
        "employee-started",
        "tasks-changed",
        "notice",
        "message-delivered",
        "questions-changed",
        "mods-changed",
    ] {
        let events = Arc::clone(&events);
        app.listen(name, move |event| {
            let payload: Value = serde_json::from_str(event.payload()).unwrap();
            events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((name.to_owned(), payload));
        });
    }
    let webview = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    App {
        webview,
        events,
        dir,
        cwd,
        mcp_url,
        tokens,
        _app: app,
    }
}

impl App {
    fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        let response = get_ipc_response(
            &self.webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        );
        match response {
            Ok(body) => Ok(body.deserialize::<Value>().unwrap()),
            Err(error) => Err(error
                .as_str()
                .map_or_else(|| error.to_string(), str::to_owned)),
        }
    }

    fn path(&self) -> String {
        self.cwd.to_str().unwrap().to_owned()
    }

    fn session_events(&self) -> Vec<Value> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(name, _)| name == "session-changed")
            .map(|(_, payload)| payload.clone())
            .collect()
    }

    /// The payloads of the events with this name, oldest first.
    fn events_named(&self, name: &str) -> Vec<Value> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(event, _)| event == name)
            .map(|(_, payload)| payload.clone())
            .collect()
    }

    fn wait_named(&self, name: &str, what: &str, test: impl Fn(&Value) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.events_named(name).iter().any(&test) {
            assert!(
                Instant::now() < deadline,
                "timeout: {what}. Events: {:?}",
                self.events_named(name)
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn wait_event(&self, what: &str, test: impl Fn(&Value) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.session_events().iter().any(&test) {
            assert!(
                Instant::now() < deadline,
                "timeout: {what}. Events: {:?}",
                self.session_events()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn every_command_works_through_the_ipc_with_the_contract_names() {
    let app = app();
    let path = app.path();

    // No floor: the error is a text that starts with NO_FLOOR:.
    let error = app.call("floor_open", json!({ "path": path })).unwrap_err();
    assert!(error.starts_with("NO_FLOOR:"), "{error}");
    assert_eq!(app.call("floor_list", json!({})).unwrap(), json!([]));

    // Create: the two default employees, in the JSON of the contract.
    let floor = app
        .call("floor_create", json!({ "path": path, "name": "Acme" }))
        .unwrap();
    assert_eq!(floor["path"], json!(path));
    assert_eq!(floor["name"], json!("Acme"));
    assert_eq!(floor["employeeErrors"], json!([]));
    assert_eq!(floor["sessions"], json!([]));
    let ceo = &floor["employees"][0];
    assert_eq!(ceo["slug"], "ceo");
    assert_eq!(ceo["role"], "CEO");
    assert_eq!(ceo["cli"], "claude");
    assert_eq!(ceo["policy"], "read_only");
    assert_eq!(ceo["manager"], Value::Null);
    assert!(ceo["roleText"].as_str().unwrap().len() > 10);
    assert_eq!(floor["employees"][1]["manager"], "ceo");
    let list = app.call("floor_list", json!({})).unwrap();
    assert_eq!(
        list,
        json!([{ "path": path, "name": "Acme", "missing": false, "logoVersion": null }])
    );

    // Save an employee as the UI sends it (camelCase).
    let saved = app
        .call(
            "employee_save",
            json!({ "path": path, "employee": {
                "slug": "eng-1", "name": "Eli", "role": "Engineer", "manager": "pm",
                "cli": "codex", "model": null, "effort": "high",
                "policy": "edit_in_worktree", "roleText": "Write code."
            }}),
        )
        .unwrap();
    assert_eq!(saved["employees"].as_array().unwrap().len(), 4);
    assert!(
        app.events
            .lock()
            .unwrap()
            .iter()
            .any(|(name, payload)| name == "floor-changed" && payload == &json!({ "path": path }))
    );
    let removed = app
        .call("employee_remove", json!({ "path": path, "slug": "eng-1" }))
        .unwrap();
    assert_eq!(removed["employees"].as_array().unwrap().len(), 3);

    // The proposals of the Floor Manager (docs/ipc-w1.md section 5). With no proposal, the two
    // commands give the error REFUSED: and the view has an empty list.
    assert_eq!(removed["proposals"], json!([]));
    for command in ["proposal_accept", "proposal_refuse"] {
        let error = app
            .call(command, json!({ "path": path, "slug": "pm" }))
            .unwrap_err();
        assert!(error.starts_with("REFUSED: "), "{command}: {error}");
    }

    // Start (arguments as the UI sends them) and the events.
    let session = app
        .call(
            "session_start",
            json!({ "path": path, "slug": "ceo", "firstMessage": null, "rows": 24, "cols": 80 }),
        )
        .unwrap();
    let id = session["sessionId"].as_str().unwrap().to_owned();
    assert_eq!(session["slug"], "ceo");
    assert_eq!(session["status"], "starting");
    assert_eq!(
        (
            session["draft"].clone(),
            session["messageWaiting"].clone(),
            session["canResume"].clone()
        ),
        (json!(false), json!(false), json!(false))
    );
    app.wait_event("idle after the first turn", |e| {
        e["path"] == json!(path)
            && e["session"]["sessionId"] == json!(id)
            && e["session"]["status"] == "idle"
    });
    // The first turn: starting, idle, working, idle (the last `idle` is after `working`).
    app.wait_event("working", |e| e["session"]["status"] == "working");
    let mut statuses: Vec<String> = app
        .session_events()
        .iter()
        .map(|e| e["session"]["status"].as_str().unwrap().to_owned())
        .collect();
    // W1.5: the model in `SessionStart` changes the view with no change of status, so the same
    // status can come two times in a row.
    statuses.dedup();
    assert_eq!(&statuses[..3], ["starting", "idle", "working"]);
    // W1.5 (W spec C.4): the view has the CLI of the start and the model that fake-cli reported.
    let last = app.session_events().last().unwrap()["session"].clone();
    assert_eq!(last["cli"], "claude");
    assert_eq!(last["reportedModel"], "fake-model");

    // A second start is refused with a text.
    let error = app
        .call(
            "session_start",
            json!({ "path": path, "slug": "ceo", "firstMessage": "x", "rows": 24, "cols": 80 }),
        )
        .unwrap_err();
    assert!(error.contains("already has a live session"), "{error}");

    // The floor view has the session.
    let floor = app.call("floor_open", json!({ "path": path })).unwrap();
    assert_eq!(floor["sessions"][0]["sessionId"], json!(id));

    // Wait for the end of the first turn, then write (base64) and resize.
    app.wait_event("idle again", |e| {
        e["session"]["status"] == "idle"
            && app
                .session_events()
                .iter()
                .any(|w| w["session"]["status"] == "working")
    });
    std::thread::sleep(Duration::from_millis(300));
    app.call(
        "pty_write",
        json!({ "sessionId": id, "data": STANDARD.encode("half") }),
    )
    .unwrap();
    app.wait_event("the draft flag", |e| e["session"]["draft"] == json!(true));
    let error = app
        .call("debug_paste", json!({ "sessionId": id, "text": "hi" }))
        .unwrap_err();
    assert_eq!(error, "REFUSED: draft");
    app.wait_event("message waiting", |e| {
        e["session"]["messageWaiting"] == json!(true)
    });
    app.call("clear_draft", json!({ "sessionId": id })).unwrap();
    app.call("debug_paste", json!({ "sessionId": id, "text": "hi" }))
        .unwrap();
    app.call(
        "pty_resize",
        json!({ "sessionId": id, "rows": 30, "cols": 100 }),
    )
    .unwrap();
    let error = app
        .call("pty_write", json!({ "sessionId": id, "data": "!!!" }))
        .unwrap_err();
    assert!(error.contains("base64"), "{error}");

    // Programs.
    let programs = app.call("programs_get", json!({})).unwrap();
    assert_eq!(programs["claude"], json!(bin("fake-cli").to_str().unwrap()));
    assert_eq!(programs["hook"], json!(bin("tower-hook").to_str().unwrap()));
    // `rtk` is optional: the field is there, and it is a path or null.
    assert!(
        programs["rtk"].is_null() || programs["rtk"].is_string(),
        "{programs}"
    );
    let error = app
        .call(
            "programs_set",
            json!({ "name": "codex", "path": "/no/such" }),
        )
        .unwrap_err();
    assert!(error.contains("not an executable file"), "{error}");
    let set = app
        .call(
            "programs_set",
            json!({ "name": "node", "path": "/bin/true" }),
        )
        .unwrap();
    assert_eq!(set["node"], "/bin/true");

    // Stop, then the floor shows a stopped session that can resume.
    app.call("session_stop", json!({ "sessionId": id }))
        .unwrap();
    app.wait_event("stopped", |e| {
        e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "stopped"
    });
    let floor = app.call("floor_open", json!({ "path": path })).unwrap();
    assert_eq!(floor["sessions"][0]["status"], "stopped");
    assert_eq!(floor["sessions"][0]["canResume"], json!(true));
    let resumed = app
        .call(
            "session_resume",
            json!({ "path": path, "slug": "ceo", "message": null, "rows": 24, "cols": 80 }),
        )
        .unwrap();
    assert_ne!(resumed["sessionId"], json!(id));
    app.call("session_stop", json!({ "sessionId": resumed["sessionId"] }))
        .unwrap();

    // Forget removes the floor from the list and keeps the files.
    app.wait_event("the resumed session stopped", |e| {
        e["session"]["sessionId"] == resumed["sessionId"] && e["session"]["status"] == "stopped"
    });
    app.call("floor_forget", json!({ "path": path })).unwrap();
    assert_eq!(app.call("floor_list", json!({})).unwrap(), json!([]));
    assert!(app.cwd.join(".swarm/floor.toml").exists());
    let _ = &app.dir;
}

#[test]
fn an_unknown_session_gives_a_text_error() {
    let app = app();
    let error = app
        .call("session_stop", json!({ "sessionId": "nope" }))
        .unwrap_err();
    assert!(error.contains("no session"), "{error}");
}

#[test]
fn the_logo_settings_and_setup_commands_work_through_the_ipc_with_the_contract_shapes() {
    // A `bwrap` that fails first in the PATH: the default state "Automatic" gives `off` here, on
    // each machine (the real `/usr/bin/bwrap` of the machine must not change the answer).
    let failing = fake_tools("echo 'bwrap: no sandbox in this test' >&2; exit 1");
    let app = app_full(None, Some(failing.path()));
    let path = app.path();
    let floor = app
        .call("floor_create", json!({ "path": path, "name": "Acme" }))
        .unwrap();
    // The new fields of `FloorView` and `FloorEntry`.
    for (field, value) in [
        ("description", Value::Null),
        ("logoPrompt", Value::Null),
        ("logoVersion", Value::Null),
        ("logoBusy", json!(false)),
        ("logoError", Value::Null),
        ("setupSessionId", Value::Null),
    ] {
        assert_eq!(floor[field], value, "{field}");
    }
    let list = app.call("floor_list", json!({})).unwrap();
    assert_eq!(list[0]["logoVersion"], Value::Null);
    assert_eq!(
        app.call("floor_logo", json!({ "path": path })).unwrap(),
        Value::Null
    );

    // Settings. The arguments are camelCase, and a null is "no change".
    assert_eq!(
        app.call("settings_get", json!({})).unwrap(),
        json!({ "openaiKeySet": false, "openaiKeySource": null, "imageModel": "gpt-image-2.6-sunburst", "notifyOnQuestion": true, "claudeAutoMode": true, "codexSandboxMode": "auto", "codexSandboxEffective": "off", "codexSandbox": false, "homeDir": "/tmp" })
    );
    let set = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": "model-y" }),
        )
        .unwrap();
    assert_eq!(set["imageModel"], "model-y");
    assert_eq!(set["openaiKeySet"], json!(false));
    let set = app
        .call(
            "settings_set",
            json!({ "openaiKey": "sk-test-1", "imageModel": null }),
        )
        .unwrap();
    assert_eq!(
        set,
        json!({ "openaiKeySet": true, "openaiKeySource": "config", "imageModel": "model-y", "notifyOnQuestion": true, "claudeAutoMode": true, "codexSandboxMode": "auto", "codexSandboxEffective": "off", "codexSandbox": false, "homeDir": "/tmp" })
    );
    assert!(!set.to_string().contains("sk-test-1"));
    let set = app
        .call(
            "settings_set",
            json!({ "openaiKey": "", "imageModel": null }),
        )
        .unwrap();
    assert_eq!(set["openaiKeySet"], json!(false));

    // No key: the error starts with NO_KEY:, and the prompt is saved.
    let error = app
        .call("logo_generate", json!({ "path": path, "prompt": "A bee." }))
        .unwrap_err();
    assert!(error.starts_with("NO_KEY:"), "{error}");
    let floor = app.call("floor_open", json!({ "path": path })).unwrap();
    assert_eq!(floor["logoPrompt"], "A bee.");

    // The slug `setup` is reserved.
    let error = app
        .call(
            "employee_save",
            json!({ "path": path, "employee": {
                "slug": "setup", "name": "S", "role": "R", "manager": null,
                "cli": "claude", "model": null, "effort": null,
                "policy": "read_only", "roleText": ""
            }}),
        )
        .unwrap_err();
    assert!(error.contains("reserved"), "{error}");

    // The setup session: slug `setup`, one at a time, and the live ID in the floor view.
    let session = app
        .call(
            "setup_start",
            json!({ "path": path, "cli": "claude", "rows": 24, "cols": 80 }),
        )
        .unwrap();
    let id = session["sessionId"].as_str().unwrap().to_owned();
    assert_eq!(session["slug"], "setup");
    assert_eq!(session["status"], "starting");
    let floor = app.call("floor_open", json!({ "path": path })).unwrap();
    assert_eq!(floor["setupSessionId"], json!(id));
    assert!(
        floor["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["slug"] == "setup" && s["sessionId"] == json!(id))
    );
    let error = app
        .call(
            "setup_start",
            json!({ "path": path, "cli": "codex", "rows": 24, "cols": 80 }),
        )
        .unwrap_err();
    assert!(error.contains("already has a live session"), "{error}");
    app.wait_event("idle after the first turn", |e| {
        e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "idle"
    });
    app.call("session_stop", json!({ "sessionId": id }))
        .unwrap();
    app.wait_event("stopped", |e| {
        e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "stopped"
    });
    let _ = &app.dir;
}

#[test]
fn the_floor_manager_commands_work_through_the_ipc_with_the_contract_names() {
    let app = app();
    let path = app.path();
    app.call("floor_create", json!({ "path": path, "name": "Acme" }))
        .unwrap();
    assert_eq!(
        app.call("floor_manager_cli_get", json!({ "path": path }))
            .unwrap(),
        Value::Null
    );
    let refused = app
        .call(
            "floor_manager_start",
            json!({ "path": path, "rows": 24, "cols": 80 }),
        )
        .unwrap_err();
    assert!(refused.starts_with("REFUSED:"), "{refused}");
    let bad = app
        .call(
            "floor_manager_cli_set",
            json!({ "path": path, "cli": "gemini" }),
        )
        .unwrap_err();
    assert!(bad.starts_with("BAD_ARGS:"), "{bad}");
    assert_eq!(
        app.call(
            "floor_manager_cli_set",
            json!({ "path": path, "cli": "claude" })
        )
        .unwrap(),
        json!("claude")
    );
    assert_eq!(
        app.call("floor_manager_cli_get", json!({ "path": path }))
            .unwrap(),
        json!("claude")
    );
    let session = app
        .call(
            "floor_manager_start",
            json!({ "path": path, "rows": 24, "cols": 80 }),
        )
        .unwrap();
    let id = session["sessionId"].as_str().unwrap().to_owned();
    assert_eq!(session["slug"], "floor-manager");
    app.wait_event("idle after the first turn", |e| {
        e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "idle"
    });
    let floor = app.call("floor_open", json!({ "path": path })).unwrap();
    assert!(
        floor["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["slug"] == "floor-manager" && s["sessionId"] == json!(id))
    );
    app.call("session_stop", json!({ "sessionId": id }))
        .unwrap();
    app.wait_event("stopped", |e| {
        e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "stopped"
    });
    let _ = &app.dir;
}

#[test]
fn the_model_and_defaults_commands_work_through_the_ipc_with_the_contract_shapes() {
    let app = app();
    let path = app.path();
    let floor = app
        .call("floor_create", json!({ "path": path, "name": "Acme" }))
        .unwrap();
    // `FloorView.defaults` is there, with four null fields.
    assert_eq!(
        floor["defaults"],
        json!({ "cli": null, "model": null, "effort": null, "policy": null })
    );

    // `models_get`: the camelCase fields. The Codex home is a folder of the test (no file).
    let catalog = app.call("models_get", json!({})).unwrap();
    assert_eq!(catalog["codexSource"], "builtin");
    assert_eq!(
        catalog["claude"][3],
        json!({
            "id": "haiku", "label": "Haiku", "custom": false, "defaultEffort": null,
            "efforts": ["low", "medium", "high", "xhigh", "max"]
        })
    );
    assert_eq!(catalog["image"][0]["id"], "gpt-image-2.6-sunburst");
    assert_eq!(catalog["image"][0]["efforts"], json!([]));

    // The Codex file of the test Codex home is used, and read again on each call.
    let home = app.dir.path().join("codex-home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("models_cache.json"),
        r#"{"models": [{"slug": "gpt-t", "display_name": "GPT T", "visibility": "list",
            "default_reasoning_level": "high", "supported_reasoning_levels": [{"effort": "high"}]}]}"#,
    )
    .unwrap();
    let catalog = app.call("models_get", json!({})).unwrap();
    assert_eq!(catalog["codexSource"], "cache");
    assert_eq!(
        catalog["codex"],
        json!([{ "id": "gpt-t", "label": "GPT T", "efforts": ["high"],
            "defaultEffort": "high", "custom": false }])
    );

    // `models_set_custom`: the argument names are `kind` and `models`.
    let catalog = app
        .call(
            "models_set_custom",
            json!({ "kind": "codex", "models": ["my-model", "gpt-t"] }),
        )
        .unwrap();
    assert_eq!(catalog["codex"][1]["id"], "my-model");
    assert_eq!(catalog["codex"][1]["custom"], json!(true));
    assert_eq!(catalog["codex"].as_array().unwrap().len(), 2);
    let error = app
        .call(
            "models_set_custom",
            json!({ "kind": "claude", "models": ["--foo"] }),
        )
        .unwrap_err();
    assert!(error.contains("not a valid model name"), "{error}");
    let error = app
        .call("models_set_custom", json!({ "kind": "bad", "models": [] }))
        .unwrap_err();
    assert!(error.contains("unknown model list"), "{error}");

    // `floor_defaults_set`: the JSON of the contract, the policy in snake_case, and an event.
    let before = app.events.lock().unwrap().len();
    let view = app
        .call(
            "floor_defaults_set",
            json!({ "path": path, "defaults": {
                "cli": "codex", "model": "gpt-t", "effort": "high", "policy": "ask_always"
            }}),
        )
        .unwrap();
    assert_eq!(
        view["defaults"],
        json!({ "cli": "codex", "model": "gpt-t", "effort": "high", "policy": "ask_always" })
    );
    assert!(app.events.lock().unwrap().len() > before);
    assert!(
        app.events
            .lock()
            .unwrap()
            .iter()
            .any(|(name, payload)| name == "floor-changed" && payload == &json!({ "path": path }))
    );
    let floor = app.call("floor_open", json!({ "path": path })).unwrap();
    assert_eq!(floor["defaults"]["model"], "gpt-t");
    // A null field goes out of the file.
    let view = app
        .call(
            "floor_defaults_set",
            json!({ "path": path, "defaults": {
                "cli": null, "model": null, "effort": null, "policy": null
            }}),
        )
        .unwrap();
    assert_eq!(view["defaults"]["cli"], Value::Null);
    let text = std::fs::read_to_string(app.cwd.join(".swarm/floor.toml")).unwrap();
    assert!(!text.contains("defaults"), "{text}");

    // The model name check at the other doors, through the IPC.
    let error = app
        .call(
            "floor_defaults_set",
            json!({ "path": path, "defaults": {
                "cli": null, "model": "--foo", "effort": null, "policy": null
            }}),
        )
        .unwrap_err();
    assert!(error.contains("not a valid model name"), "{error}");
    let error = app
        .call(
            "employee_save",
            json!({ "path": path, "employee": {
                "slug": "bad", "name": "B", "role": "R", "manager": null,
                "cli": "claude", "model": "--foo", "effort": null,
                "policy": "read_only", "roleText": ""
            }}),
        )
        .unwrap_err();
    assert!(error.contains("not a valid model name"), "{error}");
    let error = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": "--foo" }),
        )
        .unwrap_err();
    assert!(error.contains("not a valid model name"), "{error}");
    let _ = &app.dir;
}

/// One `tools/call` over HTTP, as a CLI would send it.
fn mcp_call(url: &str, token: &str, tool: &str, args: Value) -> Value {
    use std::io::{Read, Write};
    let host = url.trim_start_matches("http://").split('/').next().unwrap();
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string();
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    stream
        .write_all(
            format!(
                "POST /mcp HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
        .unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    serde_json::from_str(raw.split_once("\r\n\r\n").unwrap().1).unwrap()
}

#[test]
fn an_exchange_that_the_app_stops_comes_as_one_notice_with_the_slug_of_the_refused_employee() {
    let app = app();
    let path = app.path();
    app.call("floor_create", json!({ "path": path, "name": "Tower" }))
        .unwrap();
    app.call(
        "session_start",
        json!({ "path": path, "slug": "ceo", "firstMessage": null, "rows": 24, "cols": 80 }),
    )
    .unwrap();
    let token = app
        .tokens
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .rev()
        .find(|(slug, _)| slug == "ceo")
        .map(|(_, token)| token.clone())
        .expect("the session has a token");
    let first = mcp_call(
        &app.mcp_url,
        &token,
        "employee_start",
        json!({"employee": "pm", "message": "m1"}),
    );
    assert_eq!(first["result"]["isError"], false, "{first}");
    for n in 2..=8 {
        let answer = mcp_call(
            &app.mcp_url,
            &token,
            "send",
            json!({"to": "pm", "text": format!("m{n}")}),
        );
        assert_eq!(answer["result"]["isError"], false, "message {n}: {answer}");
    }
    // The 9th and the 10th go out: no limit refuses a message (T-28). The UI gets ONE notice.
    for _ in 0..2 {
        let over = mcp_call(
            &app.mcp_url,
            &token,
            "send",
            json!({"to": "pm", "text": "more"}),
        );
        assert_eq!(over["result"]["isError"], false, "{over}");
    }
    app.wait_named("notice", "the notice loop_suspected", |n| {
        n["kind"] == "loop_suspected"
    });
    let notices: Vec<Value> = app
        .events_named("notice")
        .into_iter()
        .filter(|n| n["kind"] == "loop_suspected")
        .collect();
    assert_eq!(
        notices,
        [json!({
            "path": path,
            "kind": "loop_suspected",
            "text": "Ada and Maya exchanged 9 messages in 5 minutes. The Efficiency Officer checks it.",
            "slug": "ceo",
        })]
    );
}

#[test]
fn an_employee_start_comes_as_a_session_changed_and_an_employee_started_event() {
    let app = app();
    let path = app.path();
    app.call("floor_create", json!({ "path": path, "name": "Tower" }))
        .unwrap();
    let ceo = app
        .call(
            "session_start",
            json!({ "path": path, "slug": "ceo", "firstMessage": null, "rows": 24, "cols": 80 }),
        )
        .unwrap();
    let token = app
        .tokens
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .rev()
        .find(|(slug, _)| slug == "ceo")
        .map(|(_, token)| token.clone())
        .expect("the session has a token");
    assert_ne!(ceo["sessionId"], Value::Null);

    let answer = mcp_call(
        &app.mcp_url,
        &token,
        "employee_start",
        json!({"employee": "pm", "message": "Plan it."}),
    );
    assert_eq!(answer["result"]["isError"], false, "{answer}");

    // The UI hears about the new session as for any session, and about who started it.
    app.wait_event("the session of the pm shows", |e| {
        e["session"]["slug"] == "pm"
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    let started = loop {
        let found = app
            .events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(name, _)| name == "employee-started")
            .map(|(_, payload)| payload.clone());
        if let Some(found) = found {
            break found;
        }
        assert!(Instant::now() < deadline, "no employee-started event");
        std::thread::sleep(Duration::from_millis(10));
    };
    let pm_session = app
        .session_events()
        .into_iter()
        .find(|e| e["session"]["slug"] == "pm")
        .unwrap();
    assert_eq!(
        started,
        json!({
            "path": path,
            "sessionId": pm_session["session"]["sessionId"],
            "slug": "pm",
            "name": "Maya",
            "bySlug": "ceo",
            "byName": "Ada",
            "resumed": false,
        })
    );

    // The message went out as the first message of the session of the pm. The UI hears about the delivery
    // (`docs/ipc-final.md`): the contract fields, the names, the kind and a short preview.
    let deadline = Instant::now() + Duration::from_secs(20);
    let delivered = loop {
        let found = app
            .events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(name, _)| name == "message-delivered")
            .map(|(_, payload)| payload.clone());
        if let Some(found) = found {
            break found;
        }
        assert!(Instant::now() < deadline, "no message-delivered event");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(
        delivered,
        json!({
            "path": path,
            "fromSlug": "ceo",
            "fromName": "Ada",
            "toSlug": "pm",
            "toName": "Maya",
            "kind": "message",
            "taskId": null,
            "taskStatus": null,
            "preview": "Plan it.",
        })
    );
}

/// `docs/ipc-m2.md`: the task commands through the IPC, with the argument names and the JSON
/// shapes of the contract. Each change sends `tasks-changed`. A task of an employee (an MCP tool)
/// sends it too.
#[test]
fn the_task_commands_work_through_the_ipc_and_each_change_sends_tasks_changed() {
    let app = app();
    let path = app.path();
    app.call("floor_create", json!({ "path": path, "name": "Tower" }))
        .unwrap();
    let count = |app: &App| {
        app.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(name, payload)| name == "tasks-changed" && payload == &json!({"path": path}))
            .count()
    };
    assert_eq!(
        app.call("task_list", json!({ "path": path })).unwrap(),
        json!([])
    );
    let created = app
        .call(
            "task_create",
            json!({ "path": path, "title": "Add hello", "description": "Write hello.txt" }),
        )
        .unwrap();
    assert_eq!(created["id"], 1);
    assert_eq!(created["status"], "todo");
    assert_eq!(created["creator"], "operator");
    assert_eq!(created["assignee"], Value::Null);
    assert!(created["createdAt"].as_i64().unwrap() > 0);
    assert_eq!(count(&app), 1);

    // An assignment starts the session of the assignee (the message is its first message).
    let assigned = app
        .call(
            "task_assign",
            json!({ "path": path, "id": 1, "slug": "pm" }),
        )
        .unwrap();
    assert_eq!(assigned["assignee"], "pm");
    assert_eq!(assigned["assigner"], "operator");
    assert_eq!(count(&app), 2);
    app.wait_event("the session of the pm shows", |e| {
        e["session"]["slug"] == "pm"
    });

    let updated = app
        .call(
            "task_update",
            json!({ "path": path, "id": 1, "status": "blocked", "note": "waiting" }),
        )
        .unwrap();
    assert_eq!(updated["status"], "blocked");
    assert_eq!(count(&app), 3);
    // A null note is allowed.
    app.call(
        "task_update",
        json!({ "path": path, "id": 1, "status": "in_progress", "note": null }),
    )
    .unwrap();
    let detail = app
        .call("task_get", json!({ "path": path, "id": 1 }))
        .unwrap();
    assert_eq!(detail["task"]["status"], "in_progress");
    let kinds: Vec<&str> = detail["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["created", "assigned", "status", "status"]);
    assert_eq!(detail["events"][2]["author"], "operator");
    assert_eq!(detail["events"][2]["text"], "waiting");
    assert_eq!(detail["events"][2]["value"], "blocked");

    // The report: null with no path, and the text with a file.
    assert_eq!(
        app.call("task_report", json!({ "path": path, "id": 1 }))
            .unwrap(),
        Value::Null
    );
    let reports = app.cwd.join(".swarm/reports");
    std::fs::write(reports.join("T-1.md"), "# Report\nOK\n").unwrap();
    let token = app
        .tokens
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .rev()
        .find(|(slug, _)| slug == "pm")
        .map(|(_, token)| token.clone())
        .expect("the pm has a token");
    let before = count(&app);
    let answer = mcp_call(
        &app.mcp_url,
        &token,
        "task_update",
        json!({"task": "T-1", "status": "review", "report": ".swarm/reports/T-1.md"}),
    );
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    assert_eq!(
        count(&app),
        before + 1,
        "a tool of an employee sends the event too"
    );
    assert_eq!(
        app.call("task_report", json!({ "path": path, "id": 1 }))
            .unwrap(),
        json!("# Report\nOK\n")
    );
    let list = app.call("task_list", json!({ "path": path })).unwrap();
    assert_eq!(list[0]["status"], "review");
    assert_eq!(list[0]["report"], ".swarm/reports/T-1.md");

    // Errors are texts.
    let error = app
        .call("task_get", json!({ "path": path, "id": 9 }))
        .unwrap_err();
    assert!(error.contains("T-9"), "{error}");
    let error = app
        .call(
            "task_assign",
            json!({ "path": path, "id": 1, "slug": "nobody" }),
        )
        .unwrap_err();
    assert!(error.contains("nobody"), "{error}");
    let error = app
        .call(
            "task_create",
            json!({ "path": path, "title": " ", "description": "" }),
        )
        .unwrap_err();
    assert!(error.contains("empty"), "{error}");
    app.call(
        "task_update",
        json!({ "path": path, "id": 1, "status": "bad", "note": null }),
    )
    .unwrap_err();
    let _ = &app.dir;
}

#[test]
fn a_path_that_cannot_be_a_floor_gives_a_plain_error_text_with_a_stable_prefix() {
    let app = app();
    let open = |path: &str| app.call("floor_open", json!({ "path": path })).unwrap_err();
    assert_eq!(
        open("relative/folder"),
        "NOT_ABSOLUTE: Type the full path of the folder, for example /home/you/project."
    );
    let missing = app.cwd.join("missing");
    assert_eq!(
        open(missing.to_str().unwrap()),
        format!(
            "NOT_FOUND: The folder {} does not exist.",
            missing.display()
        )
    );
    let file = app.cwd.join("a-file");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(
        open(file.to_str().unwrap()),
        format!("NOT_A_FOLDER: {} is a file, not a folder.", file.display())
    );
    let error = app
        .call(
            "floor_create",
            json!({ "path": "relative/folder", "name": "X" }),
        )
        .unwrap_err();
    assert!(error.starts_with("NOT_ABSOLUTE:"), "{error}");
    // `~` is the home folder of the environment of the Tower (`/tmp` in this test).
    assert_eq!(
        open("~/agent-tower-no-such-folder"),
        "NOT_FOUND: The folder /tmp/agent-tower-no-such-folder does not exist."
    );
    // A good folder with no `.swarm/` keeps the old signal.
    let error = open(app.cwd.to_str().unwrap());
    assert!(error.starts_with("NO_FLOOR:"), "{error}");
}

#[test]
fn a_floor_whose_folder_is_gone_has_the_flag_the_events_and_the_error_text() {
    let app = app_with(Some(Duration::from_millis(25)));
    let path = app.path();
    let floor = app
        .call("floor_create", json!({ "path": path, "name": "Acme" }))
        .unwrap();
    assert_eq!(floor["gone"], json!(false));
    assert_eq!(
        app.call("floor_open", json!({ "path": path })).unwrap()["gone"],
        json!(false)
    );

    let moved = app.dir.path().join("moved");
    std::fs::rename(&app.cwd, &moved).unwrap();
    app.wait_named("notice", "the notice floor_gone", |n| {
        n["kind"] == "floor_gone"
    });
    let notice = app.events_named("notice").remove(0);
    assert_eq!(notice["path"], json!(path));
    assert_eq!(
        notice["text"],
        json!(format!("The folder of the floor Acme is gone: {path}."))
    );
    assert!(
        app.events_named("floor-changed")
            .contains(&json!({ "path": path }))
    );

    // The view of the gone floor is the last one, with `gone: true`.
    let view = app.call("floor_open", json!({ "path": path })).unwrap();
    assert_eq!(view["gone"], json!(true));
    assert_eq!(view["name"], json!("Acme"));
    assert_eq!(view["employees"].as_array().unwrap().len(), 3);
    let list = app.call("floor_list", json!({})).unwrap();
    assert_eq!(list[0]["missing"], json!(true));
    let error = app
        .call(
            "task_create",
            json!({ "path": path, "title": "t", "description": "d" }),
        )
        .unwrap_err();
    assert_eq!(
        error,
        format!("FLOOR_GONE: The folder of this floor is gone: {path}.")
    );

    // The folder comes back.
    std::fs::rename(&moved, &app.cwd).unwrap();
    app.wait_named("notice", "the notice floor_back", |n| {
        n["kind"] == "floor_back"
    });
    let back: Vec<Value> = app
        .events_named("notice")
        .into_iter()
        .filter(|n| n["kind"] == "floor_back")
        .collect();
    assert_eq!(back.len(), 1);
    assert_eq!(
        back[0]["text"],
        json!(format!("The folder of the floor Acme is back: {path}."))
    );
    assert_eq!(
        app.call("floor_open", json!({ "path": path })).unwrap()["gone"],
        json!(false)
    );
    app.call(
        "task_create",
        json!({ "path": path, "title": "t", "description": "d" }),
    )
    .unwrap();
}

// ---------------------------------------------------------------------------------------------
// Interface features of 2026-11-21: the notification switch, program_test and the reset, and
// the desktop notification for a question
// ---------------------------------------------------------------------------------------------

/// `settings_set` has the new optional argument `notifyOnQuestion`. An old call with no such
/// argument still works, and the other fields do not change.
#[test]
fn the_notification_switch_is_in_settings_get_and_settings_set() {
    let app = app();
    assert_eq!(
        app.call("settings_get", json!({})).unwrap()["notifyOnQuestion"],
        json!(true)
    );
    let off = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "notifyOnQuestion": false }),
        )
        .unwrap();
    assert_eq!(off["notifyOnQuestion"], json!(false));
    assert_eq!(
        app.call("settings_get", json!({})).unwrap()["notifyOnQuestion"],
        json!(false)
    );
    // A call with no `notifyOnQuestion` (the old UI), and one with null: no change.
    let same = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": "m-1" }),
        )
        .unwrap();
    assert_eq!(same["notifyOnQuestion"], json!(false));
    assert_eq!(same["imageModel"], json!("m-1"));
    let same = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "notifyOnQuestion": null }),
        )
        .unwrap();
    assert_eq!(same["notifyOnQuestion"], json!(false));
    let on = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "notifyOnQuestion": true }),
        )
        .unwrap();
    assert_eq!(on["notifyOnQuestion"], json!(true));

    // The switch "Claude auto mode" goes through the same command, and the other settings stay.
    let off = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "notifyOnQuestion": null, "claudeAutoMode": false }),
        )
        .unwrap();
    assert_eq!(off["claudeAutoMode"], json!(false));
    assert_eq!(off["notifyOnQuestion"], json!(true));
    let on = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "claudeAutoMode": true }),
        )
        .unwrap();
    assert_eq!(on["claudeAutoMode"], json!(true));
    assert_eq!(on["imageModel"], json!("m-1"));
}

/// A folder with a `node` and a fake `bwrap` that runs `body`.
fn fake_tools(body: &str) -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;
    let tools = tempfile::tempdir().unwrap();
    for (name, text) in [("node", "exit 0"), ("bwrap", body)] {
        let path = tools.path().join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    tools
}

/// The command `codex_sandbox_probe` and the arguments `codexSandbox` (old, boolean) and
/// `codexSandboxMode` (new, three states) of `settings_set`. The default is "auto". A failing
/// probe refuses "on" with the error text, a working probe accepts it, and an old call with no
/// sandbox argument changes nothing. `codexSandbox` in the answer is the EFFECTIVE state.
#[test]
fn the_codex_sandbox_probe_and_switch_work_through_the_ipc() {
    let failing = fake_tools("echo 'bwrap: setting up uid map: Permission denied' >&2; exit 1");
    let app = app_full(None, Some(failing.path()));
    let first = app.call("settings_get", json!({})).unwrap();
    assert_eq!(first["codexSandbox"], json!(false));
    assert_eq!(first["codexSandboxMode"], json!("auto"));
    assert_eq!(first["codexSandboxEffective"], json!("off"));
    assert_eq!(
        app.call("codex_sandbox_probe", json!({})).unwrap(),
        json!({ "state": "fails", "detail": "bwrap: setting up uid map: Permission denied" })
    );
    // The old boolean and the new word both refuse "on" while the probe fails.
    for args in [
        json!({ "openaiKey": null, "imageModel": "m-2", "codexSandbox": true }),
        json!({ "openaiKey": null, "imageModel": "m-2", "codexSandboxMode": "on" }),
    ] {
        let error = app.call("settings_set", args).unwrap_err();
        assert!(
            error.contains("does not work on this machine")
                && error.contains("setting up uid map: Permission denied"),
            "{error}"
        );
    }
    // A refusal changes nothing else: the image model of the same call is not stored.
    let now = app.call("settings_get", json!({})).unwrap();
    assert_eq!(now["codexSandbox"], json!(false));
    assert_eq!(now["codexSandboxMode"], json!("auto"));
    assert_ne!(now["imageModel"], json!("m-2"));
    // A word that is not one of the three is an error, and nothing changes.
    let error = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": "m-2", "codexSandboxMode": "maybe" }),
        )
        .unwrap_err();
    assert!(error.contains("codexSandboxMode must be"), "{error}");
    assert_ne!(
        app.call("settings_get", json!({})).unwrap()["imageModel"],
        json!("m-2")
    );
    // "never" and "auto" are always allowed. "never" stores `false`, so the mode is "off".
    let never = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "codexSandboxMode": "off" }),
        )
        .unwrap();
    assert_eq!(never["codexSandboxMode"], json!("off"));
    assert_eq!(never["codexSandboxEffective"], json!("off"));
    assert_eq!(never["codexSandbox"], json!(false));

    let working = fake_tools("exit 0");
    let app = app_full(None, Some(working.path()));
    // Automatic with a sandbox that works: effective on, and the old field says so.
    let auto = app.call("settings_get", json!({})).unwrap();
    assert_eq!(auto["codexSandboxMode"], json!("auto"));
    assert_eq!(auto["codexSandboxEffective"], json!("on"));
    assert_eq!(auto["codexSandbox"], json!(true));
    let probe = app.call("codex_sandbox_probe", json!({})).unwrap();
    assert_eq!(probe["state"], json!("works"));
    // The old boolean `true` is "on". The answer has the three-state value and the effective state.
    let on = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "codexSandbox": true }),
        )
        .unwrap();
    assert_eq!(on["codexSandbox"], json!(true));
    assert_eq!(on["codexSandboxMode"], json!("on"));
    assert_eq!(on["codexSandboxEffective"], json!("on"));
    // An old call (no sandbox argument) and a null: no change.
    for args in [
        json!({ "openaiKey": null, "imageModel": "m-3" }),
        json!({ "openaiKey": null, "imageModel": null, "codexSandbox": null }),
        json!({ "openaiKey": null, "imageModel": null, "codexSandboxMode": null }),
    ] {
        let same = app.call("settings_set", args).unwrap();
        assert_eq!(same["codexSandbox"], json!(true));
        assert_eq!(same["codexSandboxMode"], json!("on"));
    }
    // The old boolean `false` is "off" (the stored `false`, not the default).
    let off = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "codexSandbox": false }),
        )
        .unwrap();
    assert_eq!(off["codexSandbox"], json!(false));
    assert_eq!(off["codexSandboxMode"], json!("off"));
    assert_eq!(off["imageModel"], json!("m-3"));
    // The new word "auto" goes back to the default, and the new word wins over the old boolean.
    let auto = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "codexSandboxMode": "auto" }),
        )
        .unwrap();
    assert_eq!(auto["codexSandboxMode"], json!("auto"));
    assert_eq!(auto["codexSandbox"], json!(true));
    let both = app
        .call(
            "settings_set",
            json!({ "openaiKey": null, "imageModel": null, "codexSandbox": false, "codexSandboxMode": "on" }),
        )
        .unwrap();
    assert_eq!(both["codexSandboxMode"], json!("on"));
    // The file keeps the stored forms: `true`, `false`, and no key.
    let file = app.dir.path().join("config/programs.toml");
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("sandbox = true")
    );
    app.call(
        "settings_set",
        json!({ "openaiKey": null, "imageModel": null, "codexSandboxMode": "off" }),
    )
    .unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("sandbox = false")
    );
    app.call(
        "settings_set",
        json!({ "openaiKey": null, "imageModel": null, "codexSandboxMode": "auto" }),
    )
    .unwrap();
    assert!(!std::fs::read_to_string(&file).unwrap().contains("sandbox"));
}

#[test]
fn program_test_and_the_reset_work_through_the_ipc() {
    let app = app();
    // The overrides show in programs_get. The harness sets three. It does not set `opencode`.
    let programs = app.call("programs_get", json!({})).unwrap();
    assert_eq!(
        programs["overrides"],
        json!({ "claude": bin("fake-cli").to_str().unwrap(),
                "codex": bin("fake-cli").to_str().unwrap(), "node": "/bin/true",
                "opencode": null })
    );

    // A good program: a script that prints a version.
    let script = app.dir.path().join("claude-good");
    std::fs::write(&script, "#!/bin/sh\necho \"claude $1 ok\"\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    app.call(
        "programs_set",
        json!({ "name": "claude", "path": script.to_str().unwrap() }),
    )
    .unwrap();
    let good = app
        .call("program_test", json!({ "name": "claude" }))
        .unwrap();
    assert_eq!(
        good,
        json!({ "ok": true, "path": script.to_str().unwrap(), "output": "claude --version ok" })
    );
    // A bad program: `fake-cli` refuses `--version`.
    let bad = app
        .call("program_test", json!({ "name": "codex" }))
        .unwrap();
    assert_eq!(bad["ok"], json!(false));
    assert_eq!(bad["path"], json!(bin("fake-cli").to_str().unwrap()));
    assert!(
        bad["output"].as_str().unwrap().starts_with("exit code 2:"),
        "{bad}"
    );
    assert!(bad["output"].as_str().unwrap().chars().count() <= 200);

    // The reset: an empty path removes the override. The harness has no search folder, so the
    // app finds nothing, and the test says so, with no path.
    let reset = app
        .call("programs_set", json!({ "name": "codex", "path": "" }))
        .unwrap();
    assert_eq!(reset["overrides"]["codex"], Value::Null);
    assert_eq!(reset["codex"], Value::Null);
    assert_eq!(
        reset["overrides"]["claude"],
        json!(script.to_str().unwrap())
    );
    let missing = app
        .call("program_test", json!({ "name": "codex" }))
        .unwrap();
    assert_eq!(missing["ok"], json!(false));
    assert_eq!(missing["path"], Value::Null);
    assert!(
        missing["output"].as_str().unwrap().contains("codex"),
        "{missing}"
    );
    // Spaces around the path count as empty (the command trims).
    let reset = app
        .call("programs_set", json!({ "name": "node", "path": "   " }))
        .unwrap();
    assert_eq!(reset["overrides"]["node"], Value::Null);

    let error = app
        .call("program_test", json!({ "name": "tower-hook" }))
        .unwrap_err();
    assert!(error.contains("unknown program"), "{error}");
}

/// A change to `question` makes one notification with the title and the body of the contract.
/// The test window of the mock runtime has no focus. The notification plugin is not loaded in
/// the mock runtime, so the call that the app makes is read from `notifications::recent`.
#[test]
fn a_question_makes_one_notification_and_the_switch_stops_it() {
    use agent_tower_lib::notifications::recent;
    let app = app();
    let path = app.path();
    app.call("floor_create", json!({ "path": path, "name": "Fin Check" }))
        .unwrap();
    app.call(
        "employee_save",
        json!({ "path": path, "employee": {
            "slug": "asker", "name": "Eli", "role": "Engineer", "manager": null,
            "cli": "claude", "model": null, "effort": null,
            "policy": "read_only", "roleText": "Ask." }}),
    )
    .unwrap();
    let body = "Eli (Engineer) asks a question in Fin Check";
    let count = || {
        recent()
            .iter()
            .filter(|(title, text)| title == "Agent Tower" && text == body)
            .count()
    };
    assert_eq!(count(), 0);

    let started = app
        .call(
            "session_start",
            json!({ "path": path, "slug": "asker", "firstMessage": null, "rows": 24, "cols": 80 }),
        )
        .unwrap();
    let id = started["sessionId"].as_str().unwrap().to_owned();
    app.wait_event("question", |e| {
        e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "question"
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    while count() == 0 {
        assert!(Instant::now() < deadline, "no notification: {:?}", recent());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(count(), 1, "one for each question");

    // The operator answers, the turn ends. Then the switch goes off and a second question
    // makes no notification.
    app.call(
        "pty_write",
        json!({ "sessionId": id, "data": STANDARD.encode(b"1") }),
    )
    .unwrap();
    app.wait_event("idle again", |e| {
        e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "idle"
    });
    app.call(
        "settings_set",
        json!({ "openaiKey": null, "imageModel": null, "notifyOnQuestion": false }),
    )
    .unwrap();
    app.call(
        "pty_write",
        json!({ "sessionId": id, "data": STANDARD.encode(b"\x1b[200~again\x1b[201~\r") }),
    )
    .unwrap();
    let questions = || {
        app.session_events()
            .iter()
            .filter(|e| {
                e["session"]["sessionId"] == json!(id) && e["session"]["status"] == "question"
            })
            .count()
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while questions() < 2 {
        assert!(Instant::now() < deadline, "no second question");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(count(), 1, "the switch is off: no second notification");
}

/// `docs/ipc-w1.md` section 2 (W1.6): an agent asks with `ask_operator`, and the operator reads,
/// answers and closes the question through the IPC, with the names and the shapes of the
/// contract. Each change sends `questions-changed`. The request list of today shows the question.
#[test]
fn the_question_commands_work_through_the_ipc_with_the_contract_shapes() {
    let app = app();
    let path = app.path();
    app.call("floor_create", json!({ "path": path, "name": "Tower" }))
        .unwrap();
    app.call(
        "session_start",
        json!({ "path": path, "slug": "ceo", "firstMessage": null, "rows": 24, "cols": 80 }),
    )
    .unwrap();
    let token = app
        .tokens
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .rev()
        .find(|(slug, _)| slug == "ceo")
        .map(|(_, token)| token.clone())
        .expect("the session has a token");
    let asked = mcp_call(
        &app.mcp_url,
        &token,
        "ask_operator",
        json!({"subject": "Which colour?", "context": "For the logo.", "choices": ["Teal", "Orange"]}),
    );
    assert_eq!(asked["result"]["isError"], false, "{asked}");
    app.wait_named("questions-changed", "the question", |e| {
        e == &json!({"path": path})
    });

    let list = app.call("questions_list", json!({ "path": path })).unwrap();
    let question = &list[0];
    let id = question["id"].as_i64().unwrap();
    let mut keys: Vec<&str> = question
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "allowText",
            "answer",
            "answeredAt",
            "askedAt",
            "choices",
            "context",
            "id",
            "name",
            "path",
            "role",
            "slug",
            "state",
            "subject",
            "taskId"
        ]
    );
    assert_eq!(question["path"], json!(path));
    assert_eq!(question["slug"], "ceo");
    assert_eq!(question["subject"], "Which colour?");
    assert_eq!(question["choices"], json!(["Teal", "Orange"]));
    assert_eq!(question["allowText"], false);
    assert_eq!(question["state"], "open");
    // The request list of today shows it.
    let floor = app.call("floor_open", json!({ "path": path })).unwrap();
    assert_eq!(floor["requests"][0]["id"], json!(id));

    // The errors are texts with the prefixes of the contract.
    let bad = app
        .call(
            "question_answer",
            json!({ "path": path, "id": id, "choice": "Pink", "text": null }),
        )
        .unwrap_err();
    assert!(bad.starts_with("BAD_ARGS:"), "{bad}");
    let missing = app
        .call("question_close", json!({ "path": path, "id": 999 }))
        .unwrap_err();
    assert!(missing.starts_with("NOT_FOUND:"), "{missing}");

    let answered = app
        .call(
            "question_answer",
            json!({ "path": path, "id": id, "choice": "Teal", "text": null }),
        )
        .unwrap();
    assert_eq!(answered["state"], "answered");
    assert_eq!(
        answered["answer"],
        "Answer to your question \"Which colour?\": Teal."
    );
    let again = app
        .call("question_close", json!({ "path": path, "id": id }))
        .unwrap_err();
    assert!(again.starts_with("NOT_OPEN:"), "{again}");
    assert_eq!(
        app.call("questions_list", json!({ "path": path })).unwrap(),
        json!([])
    );

    // `operator_request_clear` of today ends a question too.
    let second = mcp_call(
        &app.mcp_url,
        &token,
        "ask_operator",
        json!({"text": "Run sudo x"}),
    );
    assert_eq!(second["result"]["isError"], false, "{second}");
    let id = app.call("questions_list", json!({ "path": path })).unwrap()[0]["id"].clone();
    app.call("operator_request_clear", json!({ "path": path, "id": id }))
        .unwrap();
    assert_eq!(
        app.call("questions_list", json!({ "path": path })).unwrap(),
        json!([])
    );
    let count = app.events_named("questions-changed").len();
    assert!(count >= 3, "each change sends the event: {count}");
}

/// The M1 commands of `docs/ipc-mods.md` 9.2 and the event `mods-changed` (kind `layout`),
/// through the real IPC path: the argument names (`newName`, `source`), the camelCase fields,
/// the error codes, and the files in the user folder and the app config folder.
#[test]
fn the_layout_commands_work_through_the_ipc_with_the_contract_names() {
    let app = app();
    let base = std::fs::canonicalize(app.dir.path()).unwrap();
    let user = base.join("user");
    let config = base.join("config");

    // ui_state_get: the defaults of M1.
    let state = app.call("ui_state_get", json!({})).unwrap();
    assert_eq!(
        state,
        json!({"layout": "default", "theme": "night", "safe": false, "modNetwork": "open"})
    );

    // layouts_list: the built-in layouts first, with each field of LayoutEntry.
    let list = app.call("layouts_list", json!({})).unwrap();
    assert_eq!(
        list[0],
        json!({"name": "default", "title": "Default", "origin": "builtin", "changed": false,
            "sourceChanged": false, "theme": "night", "requires": [], "valid": true,
            "error": null, "warnings": [], "path": null, "errorFile": null})
    );
    assert_eq!(list[1]["name"], "focus");
    assert_eq!(list.as_array().unwrap().len(), 2);

    // layout_get, then layout_save of a changed tree: the copy wins, `source: true` does not.
    let source = app.call("layout_get", json!({"name": "default"})).unwrap();
    assert_eq!(source["layout"], 1);
    assert_eq!(source["root"]["type"], "row");
    let mut changed = source.clone();
    changed["root"]["children"][2]["size"] = json!({"px": 300});
    let entry = app
        .call("layout_save", json!({"name": "default", "layout": changed}))
        .unwrap();
    assert_eq!(entry["changed"], true);
    assert!(config.join("layouts/default.json").is_file());
    assert_eq!(
        app.call("layout_get", json!({"name": "default"})).unwrap(),
        changed
    );
    assert_eq!(
        app.call("layout_get", json!({"name": "default", "source": true}))
            .unwrap(),
        source
    );

    // Errors with their codes, and nothing is stored.
    let mut two = changed.clone();
    two["root"]["children"][2]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!({"core": "terminal"}));
    let error = app
        .call("layout_save", json!({"name": "default", "layout": two}))
        .unwrap_err();
    assert!(
        error.starts_with("NOT_VALID: ") && error.contains("2 terminal leaves"),
        "{error}"
    );
    let error = app.call("layout_get", json!({"name": "nope"})).unwrap_err();
    assert!(error.starts_with("NOT_FOUND: "), "{error}");
    let error = app
        .call("ui_state_set", json!({"layout": "nope"}))
        .unwrap_err();
    assert!(error.starts_with("NOT_FOUND: "), "{error}");

    // layout_save_as: a new source in <USER>/layouts/, the copy of the active layout is gone,
    // the new layout is active, and one mods-changed item with byApp: true.
    let mut mine = changed.clone();
    mine["title"] = json!("Mine");
    let state = app
        .call("layout_save_as", json!({"newName": "mine", "layout": mine}))
        .unwrap();
    assert_eq!(state["layout"], "mine");
    assert!(user.join("layouts/mine.json").is_file());
    assert!(!config.join("layouts/default.json").exists());
    let saved = app.call("layout_get", json!({"name": "mine"})).unwrap();
    assert_eq!(
        (saved["name"].as_str(), saved["title"].as_str()),
        (Some("mine"), Some("Mine"))
    );
    app.wait_named("mods-changed", "the added layout", |payload| {
        payload
            == &json!({"items": [{"kind": "layout", "id": "mine", "change": "added",
                "byApp": true, "valid": true}]})
    });
    let list = app.call("layouts_list", json!({})).unwrap();
    let row = &list[2];
    assert_eq!(
        (row["name"].as_str(), row["origin"].as_str()),
        (Some("mine"), Some("user"))
    );
    assert_eq!(row["title"], "Mine");
    assert_eq!(
        row["path"].as_str(),
        Some(user.join("layouts/mine.json").to_str().unwrap())
    );
    for (args, code) in [
        (json!({"newName": "mine", "layout": mine}), "EXISTS: "),
        (json!({"newName": "focus", "layout": mine}), "BAD_NAME: "),
        (json!({"newName": "Mine 2", "layout": mine}), "BAD_NAME: "),
    ] {
        let error = app.call("layout_save_as", args).unwrap_err();
        assert!(error.starts_with(code), "{code}: {error}");
    }

    // layout_reset: a copy of "mine", then reset.
    app.call("layout_save", json!({"name": "mine", "layout": saved}))
        .unwrap();
    let entry = app.call("layout_reset", json!({"name": "mine"})).unwrap();
    assert_eq!(entry["changed"], false);
    let entry = app.call("layout_reset", json!({"name": "mine"})).unwrap();
    assert_eq!(
        entry["changed"], false,
        "a reset with no copy is not an error"
    );

    // ui_state_set: the theme and the layout are stored in the app config.
    let state = app
        .call("ui_state_set", json!({"layout": "focus", "theme": "pixel"}))
        .unwrap();
    assert_eq!(
        (state["layout"].as_str(), state["theme"].as_str()),
        (Some("focus"), Some("pixel"))
    );
    assert_eq!(app.call("ui_state_get", json!({})).unwrap(), state);
    app.call("ui_state_set", json!({"layout": "mine"})).unwrap();

    // layout_delete: the active layout becomes "default", one removed item.
    let state = app.call("layout_delete", json!({"name": "mine"})).unwrap();
    assert_eq!(state["layout"], "default");
    assert!(!user.join("layouts/mine.json").exists());
    app.wait_named("mods-changed", "the removed layout", |payload| {
        payload
            == &json!({"items": [{"kind": "layout", "id": "mine", "change": "removed",
                "byApp": true, "valid": false}]})
    });
    for (name, code) in [
        ("default", "BUILTIN: "),
        ("mine", "NOT_FOUND: "),
        ("../x", "BAD_NAME: "),
    ] {
        let error = app
            .call("layout_delete", json!({"name": name}))
            .unwrap_err();
        assert!(error.starts_with(code), "{name}: {error}");
    }
}

/// `item_open` and `user_folder_rescan` (`docs/ipc-mods.md` 9.2) through the real IPC path. Only
/// refusals: a call that succeeds would start the file manager of the system.
#[test]
fn item_open_and_user_folder_rescan_work_through_the_ipc() {
    let app = app();
    for (args, code) in [
        (json!({"kind": "layout", "id": "../x"}), "BAD_NAME: "),
        (json!({"kind": "mod", "id": "a/b"}), "BAD_NAME: "),
        (json!({"kind": "layout", "id": "missing"}), "NOT_FOUND: "),
        (json!({"kind": "file", "id": "x"}), "BAD_ARGS: "),
    ] {
        let error = app.call("item_open", args.clone()).unwrap_err();
        assert!(error.starts_with(code), "{args}: {error}");
    }
    let base = std::fs::canonicalize(app.dir.path()).unwrap();
    std::fs::create_dir_all(base.join("user/layouts")).unwrap();
    std::fs::write(
        base.join("user/layouts/mine.json"),
        json!({"layout": 1, "name": "mine", "root": {"core": "terminal"}}).to_string(),
    )
    .unwrap();
    assert_eq!(
        app.call("user_folder_rescan", json!({})).unwrap(),
        Value::Null
    );
    app.wait_named("mods-changed", "the rescan", |payload| {
        payload
            == &json!({"items": [{"kind": "layout", "id": "mine", "change": "added",
                "byApp": false, "valid": true}]})
    });
}
