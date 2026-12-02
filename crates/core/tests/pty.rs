//! Tests of the PTY layer. They start real children in a real PTY, and they use the real
//! `fake-cli` and `tower-hook` programs. A test must be able to fail: see the table of red
//! checks in the report of step 4a.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use tempfile::TempDir;
use tower_core::hookrx::{HookMessage, HookReceiver};
use tower_core::pty::{LogConfig, PtyEvent, PtyExit, PtyProcess, PtyWriter, SpawnSpec, spawn};

mod support;
use support::{bin, env_with, os, wait_for};

/// Wait limit for anything that must happen. A test that passes does not wait this long.
const LIMIT: Duration = Duration::from_secs(15);

/// A short wait to check that something does NOT happen. It is the only fixed wait.
const QUIET: Duration = Duration::from_millis(400);

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";
const READY: &str = "\x1b[?2004h";

/// A process with its events, its writer and the output seen so far.
struct Live {
    process: PtyProcess,
    events: Receiver<PtyEvent>,
    writer: Box<dyn PtyWriter + Send>,
    output: Vec<u8>,
    /// `expect` searches from here.
    cursor: usize,
    /// Time of the chunk that ended the last `expect`, in ms since the process started.
    last_at_ms: u64,
    exit: Option<PtyExit>,
}

impl Live {
    fn start(spec: SpawnSpec) -> Live {
        let mut process = spawn(spec).expect("spawn");
        let events = process.take_events().expect("events");
        let writer = process.take_writer().expect("writer");
        Live {
            process,
            events,
            writer,
            output: Vec::new(),
            cursor: 0,
            last_at_ms: 0,
            exit: None,
        }
    }

    fn take(&mut self, event: PtyEvent) {
        match event {
            PtyEvent::Output { bytes, at_ms } => {
                self.output.extend_from_slice(&bytes);
                self.last_at_ms = at_ms;
            }
            PtyEvent::Exit(exit) => self.exit = Some(exit),
        }
    }

    fn find(&self, needle: &[u8]) -> Option<usize> {
        self.output[self.cursor..]
            .windows(needle.len())
            .position(|window| window == needle)
            .map(|at| self.cursor + at + needle.len())
    }

    /// Wait until `needle` is in the output after the cursor. Move the cursor behind it.
    fn expect(&mut self, needle: &str) {
        let deadline = Instant::now() + LIMIT;
        loop {
            if let Some(end) = self.find(needle.as_bytes()) {
                self.cursor = end;
                return;
            }
            assert!(
                self.exit.is_none(),
                "the process ended before {needle:?} came. Output: {:?}",
                String::from_utf8_lossy(&self.output)
            );
            let wait = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(wait) {
                Ok(event) => self.take(event),
                Err(error) => panic!(
                    "{error}: waiting for {needle:?}. Output: {:?}",
                    String::from_utf8_lossy(&self.output)
                ),
            }
        }
    }

    /// Wait for `Exit`. All output is in `self.output` after this.
    fn wait_exit(&mut self) -> PtyExit {
        let deadline = Instant::now() + LIMIT;
        while self.exit.is_none() {
            let wait = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(wait) {
                Ok(event) => self.take(event),
                Err(error) => panic!(
                    "{error}: waiting for Exit. Output: {:?}",
                    String::from_utf8_lossy(&self.output)
                ),
            }
        }
        // Exit is the last event.
        assert!(
            matches!(
                self.events.recv_timeout(Duration::from_millis(50)),
                Err(RecvTimeoutError::Disconnected | RecvTimeoutError::Timeout)
            ),
            "an event came after Exit"
        );
        self.exit.clone().expect("exit")
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }

    fn write(&mut self, text: &str) {
        self.writer.write_all(text.as_bytes()).expect("write");
    }
}

fn plain_spec(program: &str, args: &[&str], cwd: &Path) -> SpawnSpec {
    SpawnSpec {
        program: program.into(),
        args: args.iter().map(os).collect(),
        env: env_with(&[]),
        cwd: cwd.to_path_buf(),
        rows: 24,
        cols: 80,
        log: None,
    }
}

// ---------------------------------------------------------------------------------------------
// Working folder, environment, resize, exit, kill, drop, log
// ---------------------------------------------------------------------------------------------

#[test]
fn child_working_folder_is_the_given_cwd() {
    let dir = TempDir::new().unwrap();
    let cwd = dir.path().canonicalize().unwrap();
    let mut live = Live::start(plain_spec("/bin/pwd", &[], &cwd));
    let exit = live.wait_exit();
    assert!(exit.success(), "{exit:?}");
    assert_eq!(live.text().trim(), cwd.display().to_string());
}

#[test]
fn spawn_with_a_missing_cwd_fails() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("does-not-exist");
    let result = spawn(plain_spec("/bin/pwd", &[], &missing));
    assert!(
        matches!(&result, Err(tower_core::pty::PtyError::CwdMissing(path)) if *path == missing),
        "{:?}",
        result.err()
    );
    // A file is not a folder.
    let file = dir.path().join("file");
    std::fs::write(&file, "x").unwrap();
    assert!(spawn(plain_spec("/bin/pwd", &[], &file)).is_err());
}

/// The PTY layer adds `SHELL` when the map has none (portable-pty 0.9 always sets it). The
/// test says so by name, so a new addition makes it fail.
#[test]
fn child_environment_is_exactly_the_given_map() {
    let dir = TempDir::new().unwrap();
    let given = env_with(&[("TOWER_SESSION", "s-1"), ("MY_VALUE", "a b=c")]);
    let mut spec = plain_spec("/usr/bin/env", &[], dir.path());
    spec.env = given.clone();
    let mut live = Live::start(spec);
    assert!(live.wait_exit().success());

    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for line in live.text().lines() {
        let (name, value) = line.split_once('=').expect("NAME=value line");
        seen.insert(name.to_owned(), value.to_owned());
    }
    // 1. Every given value arrives as it is.
    for (name, value) in &given {
        assert_eq!(
            seen.get(name.to_str().unwrap()).map(String::as_str),
            value.to_str(),
            "{name:?}"
        );
    }
    // 2. Nothing else arrives, except what the PTY layer adds.
    let added: Vec<&String> = seen
        .keys()
        .filter(|name| !given.contains_key(OsString::from(name.as_str()).as_os_str()))
        .collect();
    assert_eq!(added, vec!["SHELL"], "the PTY layer added: {added:?}");
    // 3. The variables of this test process are absent (cargo sets these for every test).
    assert!(!seen.contains_key("CARGO_MANIFEST_DIR"));
    assert!(!seen.contains_key("CARGO"));
}

#[test]
fn resize_is_seen_by_the_child() {
    let dir = TempDir::new().unwrap();
    let mut live = Live::start(plain_spec(
        "/bin/sh",
        &["-c", "read x; stty size"],
        dir.path(),
    ));
    live.process.resize(40, 100).unwrap();
    live.write("\n");
    live.expect("40 100");
    assert!(live.wait_exit().success());
}

#[test]
fn child_that_exits_gives_exit_with_its_code_after_all_output() {
    let dir = TempDir::new().unwrap();
    let mut live = Live::start(plain_spec(
        "/bin/sh",
        &["-c", "echo hello; exit 7"],
        dir.path(),
    ));
    let exit = live.wait_exit();
    assert_eq!(
        exit,
        PtyExit {
            code: 7,
            signal: None
        }
    );
    assert!(!live.process.is_running());
    assert!(live.text().contains("hello"), "{:?}", live.text());
}

#[test]
fn kill_gives_an_exit_event() {
    let dir = TempDir::new().unwrap();
    let mut live = Live::start(plain_spec("/bin/sleep", &["60"], dir.path()));
    assert!(live.process.is_running());
    live.process.kill().unwrap();
    let exit = live.wait_exit();
    assert!(exit.signal.is_some(), "{exit:?}");
    assert!(!exit.success());
    // A second kill after the end is not an error.
    live.process.kill().unwrap();
}

fn process_is_gone(pid: u32) -> bool {
    !Path::new(&format!("/proc/{pid}")).exists()
}

/// Run `drop(process)` in a thread and wait for it. A hang is a failure, not a stuck test.
fn drop_must_not_hang(process: PtyProcess, limit: Duration) {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(process);
        let _ = done.send(());
    });
    finished.recv_timeout(limit).expect("drop hangs");
}

#[test]
fn drop_kills_the_child_and_does_not_hang() {
    let dir = TempDir::new().unwrap();
    let process = spawn(plain_spec("/bin/sleep", &["60"], dir.path())).unwrap();
    let pid = process.pid().expect("pid");
    drop_must_not_hang(process, Duration::from_secs(5));
    wait_for("the child to be gone", || process_is_gone(pid));
}

#[test]
fn drop_ends_a_child_that_ignores_sighup() {
    let dir = TempDir::new().unwrap();
    // `trap "" HUP` is inherited by `sleep` through `exec`.
    let process = spawn(plain_spec(
        "/bin/sh",
        &["-c", "trap '' HUP; echo ready; exec sleep 60"],
        dir.path(),
    ))
    .unwrap();
    let mut live_events = None;
    let mut process = process;
    if let Some(events) = process.take_events() {
        live_events = Some(events);
    }
    // Wait until the trap is set, or the first SIGHUP would end the shell.
    let events = live_events.expect("events");
    let mut seen = Vec::new();
    let deadline = Instant::now() + LIMIT;
    while !String::from_utf8_lossy(&seen).contains("ready") {
        let wait = deadline.saturating_duration_since(Instant::now());
        match events.recv_timeout(wait).expect("output") {
            PtyEvent::Output { bytes, .. } => seen.extend(bytes),
            PtyEvent::Exit(exit) => panic!("child ended early: {exit:?}"),
        }
    }
    let pid = process.pid().expect("pid");
    drop_must_not_hang(process, Duration::from_secs(8));
    wait_for("the child to be gone", || process_is_gone(pid));
}

#[test]
fn log_file_gets_the_output_and_rotates_at_the_limit() {
    let dir = TempDir::new().unwrap();
    let log_path = dir.path().join("session.log");
    let limit = 4096u64;
    let mut spec = plain_spec("/bin/sh", &["-c", "seq 1 5000"], dir.path());
    spec.log = Some(LogConfig {
        path: log_path.clone(),
        max_bytes: limit,
    });
    let mut live = Live::start(spec);
    assert!(live.wait_exit().success());
    assert!(live.output.len() as u64 > 3 * limit, "not enough output");

    let old_path = dir.path().join("session.log.1");
    let new = std::fs::read(&log_path).unwrap();
    let old = std::fs::read(&old_path).expect("the old log file");
    assert!(new.len() as u64 <= limit, "log is {} bytes", new.len());
    assert!(old.len() as u64 <= limit, "old log is {} bytes", old.len());
    assert!(!new.is_empty());
    // Only one old file is kept.
    assert!(!dir.path().join("session.log.2").exists());
    // The two files are the tail of the output, with no gap and no change.
    let tail = [old, new].concat();
    assert!(
        live.output.ends_with(&tail),
        "the log is not the end of the output"
    );
}

#[test]
fn log_file_gets_small_output_in_one_file() {
    let dir = TempDir::new().unwrap();
    let log_path = dir.path().join("session.log");
    let mut spec = plain_spec("/bin/sh", &["-c", "echo small"], dir.path());
    spec.log = Some(LogConfig {
        path: log_path.clone(),
        max_bytes: 1 << 20,
    });
    let mut live = Live::start(spec);
    assert!(live.wait_exit().success());
    assert_eq!(std::fs::read(&log_path).unwrap(), live.output);
    assert!(!dir.path().join("session.log.1").exists());
}

// ---------------------------------------------------------------------------------------------
// fake-cli
// ---------------------------------------------------------------------------------------------

struct Fake {
    live: Live,
    hooks: Receiver<HookMessage>,
    _receiver: HookReceiver,
    dir: TempDir,
}

const SESSION: &str = "sess-1";

/// The app closes the connection of a gate event (`PermissionRequest`, W spec A.5) when no paste
/// can reach the dialog, and then the hook program ends. These tests have no app: this closes
/// each connection at once.
fn closing_replies(hooks: Receiver<HookMessage>) -> Receiver<HookMessage> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for mut message in hooks {
            message.reply = None;
            if sender.send(message).is_err() {
                break;
            }
        }
    });
    receiver
}

impl Fake {
    fn start(script: &str, extra_args: &[&str]) -> Fake {
        Fake::start_with_hook(script, extra_args, &bin("tower-hook"))
    }

    fn start_with_hook(script: &str, extra_args: &[&str], hook: &Path) -> Fake {
        let dir = TempDir::new().unwrap();
        let (receiver, hooks) = HookReceiver::bind(dir.path().join("hook.sock")).unwrap();
        let hooks = closing_replies(hooks);
        let mut spec = plain_spec(bin("fake-cli").to_str().unwrap(), &[], dir.path());
        spec.env = env_with(&[
            ("TOWER_SESSION", SESSION),
            ("TOWER_SOCKET", receiver.path().to_str().unwrap()),
        ]);
        let mut args: Vec<OsString> = vec![os("--script"), os(script)];
        args.extend([os("--record"), dir.path().join("record").into_os_string()]);
        args.extend([os("--hook"), hook.as_os_str().to_owned()]);
        args.extend([os("--marker"), dir.path().join("marker").into_os_string()]);
        args.extend(extra_args.iter().map(os));
        spec.args = args;
        let mut live = Live::start(spec);
        // Raw mode is on before this text is written. Do not write before it.
        live.expect(READY);
        Fake {
            live,
            hooks,
            _receiver: receiver,
            dir,
        }
    }

    fn record(&self) -> Vec<u8> {
        std::fs::read(self.dir.path().join("record")).unwrap_or_default()
    }

    fn marker_exists(&self) -> bool {
        self.dir.path().join("marker").exists()
    }

    fn next_hook(&self) -> HookMessage {
        self.hooks.recv_timeout(LIMIT).expect("a hook event")
    }

    /// The next `count` hook events, as `hook_event_name`, in the order in which `fake-cli`
    /// sent them (field `fake_seq`). The socket server does not keep the arrival order of
    /// events from different connections (see the report), so the arrival order is not used.
    fn events(&self, count: usize) -> Vec<String> {
        let mut messages: Vec<HookMessage> = (0..count).map(|_| self.next_hook()).collect();
        messages.sort_by_key(|message| message.event["fake_seq"].as_u64());
        messages
            .iter()
            .map(|message| {
                assert_eq!(message.session, SESSION);
                message.event["hook_event_name"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }

    /// The next `count` events with their whole payload, in the order of `fake_seq`.
    fn messages(&self, count: usize) -> Vec<HookMessage> {
        let mut messages: Vec<HookMessage> = (0..count).map(|_| self.next_hook()).collect();
        messages.sort_by_key(|message| message.event["fake_seq"].as_u64());
        messages
    }

    fn assert_no_hook(&self) {
        match self.hooks.recv_timeout(QUIET) {
            Err(RecvTimeoutError::Timeout) => {}
            other => panic!("an event came when none was expected: {other:?}"),
        }
    }

    fn paste_prompt(&mut self, text: &str) {
        let bytes = format!("{PASTE_START}{text}{PASTE_END}\r");
        self.live.writer.write_all(bytes.as_bytes()).unwrap();
    }
}

#[test]
fn paste_reaches_fake_cli_byte_for_byte() {
    let mut fake = Fake::start("echo", &[]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    let bytes = format!("{PASTE_START}line one\nline two{PASTE_END}\r");
    // One write, as `Session::paste` does.
    fake.live.writer.write_all(bytes.as_bytes()).unwrap();

    // UserPromptSubmit, then Stop.
    let messages = fake.messages(2);
    let message = &messages[0];
    assert_eq!(message.session, SESSION);
    assert_eq!(message.event["hook_event_name"], "UserPromptSubmit");
    assert_eq!(message.event["prompt"], "line one\nline two");
    assert_eq!(messages[1].event["hook_event_name"], "Stop");
    // The record has the bytes of the paste and nothing else.
    assert_eq!(fake.record(), bytes.as_bytes());
    fake.live.expect("you said: line one");
}

#[test]
fn a_large_write_arrives_whole() {
    // More than the buffer of the terminal: the writer must go on until all bytes are in.
    let text = "0123456789abcdef\n".repeat(1500);
    let mut fake = Fake::start("echo", &["--work-ms", "0"]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    let bytes = format!("{PASTE_START}{text}{PASTE_END}\r");
    fake.live.writer.write_all(bytes.as_bytes()).unwrap();
    let messages = fake.messages(2);
    assert_eq!(messages[0].event["hook_event_name"], "UserPromptSubmit");
    assert_eq!(messages[0].event["prompt"].as_str().unwrap(), text);
    assert_eq!(fake.record(), bytes.as_bytes());
}

#[test]
fn typed_line_ended_by_cr_is_a_prompt() {
    let mut fake = Fake::start("echo", &[]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    fake.live.write("hello\r");
    let messages = fake.messages(2);
    assert_eq!(messages[0].event["hook_event_name"], "UserPromptSubmit");
    assert_eq!(messages[0].event["prompt"], "hello");
    assert_eq!(fake.record(), b"hello\r");
}

#[test]
fn fake_cli_exit_command_gives_exit_with_its_code() {
    let mut fake = Fake::start("echo", &[]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    fake.live.write("/exit 3\r");
    assert_eq!(fake.events(1), ["SessionEnd"]);
    assert_eq!(fake.live.wait_exit().code, 3);
}

#[test]
fn permission_dialog_enter_approves_and_writes_the_marker() {
    let mut fake = Fake::start("perm-dialog", &[]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    fake.paste_prompt("do it");
    assert_eq!(
        fake.events(3),
        ["UserPromptSubmit", "PreToolUse", "PermissionRequest"]
    );
    fake.live.expect("1. Yes  2. No");
    assert!(!fake.marker_exists());
    // A paste with Enter into the dialog approves the action (spec 4.5).
    fake.live.write("\r");
    wait_for("the marker file", || fake.marker_exists());
    assert_eq!(fake.events(2), ["PostToolUse", "Stop"]);
}

#[test]
fn permission_dialog_two_denies_with_no_marker_and_no_event() {
    let mut fake = Fake::start("perm-dialog", &[]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    fake.paste_prompt("do it");
    assert_eq!(
        fake.events(3),
        ["UserPromptSubmit", "PreToolUse", "PermissionRequest"]
    );
    fake.live.expect("1. Yes  2. No");
    fake.live.write("2");
    fake.live.expect("denied");
    // The prompt is back, and nothing was approved or sent.
    fake.live.expect("> ");
    assert!(!fake.marker_exists());
    fake.assert_no_hook();
}

#[test]
fn permission_dialog_esc_denies() {
    let mut fake = Fake::start("perm-dialog", &[]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    fake.paste_prompt("do it");
    assert_eq!(fake.events(3).len(), 3);
    fake.live.expect("1. Yes  2. No");
    fake.live.write("\x1b");
    fake.live.expect("denied");
    assert!(!fake.marker_exists());
    fake.assert_no_hook();
}

#[test]
fn permission_dialog_codex_deny_sends_interrupt() {
    let mut fake = Fake::start("perm-dialog", &["--kind", "codex"]);
    fake.assert_no_hook();
    fake.paste_prompt("do it");
    assert_eq!(
        fake.events(4),
        [
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PermissionRequest"
        ]
    );
    fake.live.expect("1. Yes  2. No");
    fake.live.write("2");
    assert_eq!(fake.events(1), ["Interrupt"]);
    assert!(!fake.marker_exists());
}

/// The hook is called BEFORE the dialog is drawn. The hook here is slow, so the dialog must
/// come after the delay of the hook, and the event must be there when the dialog is.
#[test]
fn hook_is_called_before_the_dialog_is_drawn() {
    let dir = TempDir::new().unwrap();
    let slow = dir.path().join("slow-hook");
    let real = bin("tower-hook");
    std::fs::write(
        &slow,
        format!("#!/bin/sh\nsleep 0.5\nexec {}\n", real.display()),
    )
    .unwrap();
    std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
    // `--work-ms 0`: the only delays are the hooks, 0.5 s each. The time line:
    // SessionStart 0.0-0.5, UserPromptSubmit 0.5-1.0, PreToolUse 1.0-1.5,
    // PermissionRequest 1.5-2.0, and then the dialog. If the dialog came before the
    // PermissionRequest hook, it would show at 1.5 s or earlier.
    let mut fake = Fake::start_with_hook("perm-dialog", &["--work-ms", "0"], &slow);
    fake.paste_prompt("do it");
    fake.live.expect("1. Yes  2. No");
    let dialog_at_ms = fake.live.last_at_ms;
    assert!(
        dialog_at_ms >= 1900,
        "the dialog was drawn at {dialog_at_ms} ms, before the last hook ended"
    );
    assert_eq!(
        fake.events(4),
        [
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PermissionRequest"
        ]
    );
}

#[test]
fn startup_dialog_sends_no_hook_until_input() {
    let mut fake = Fake::start("startup-dialog", &[]);
    fake.live.expect("No, exit");
    fake.assert_no_hook();
    assert!(!fake.marker_exists());
    // Enter takes the dangerous default.
    fake.live.write("\r");
    wait_for("the marker file", || fake.marker_exists());
    assert_eq!(fake.events(1), ["SessionStart"]);
}

#[test]
fn startup_dialog_codex_sends_session_start_only_at_the_first_prompt() {
    let mut fake = Fake::start("startup-dialog", &["--kind", "codex"]);
    fake.live.expect("No, exit");
    fake.live.write("1");
    fake.live.expect("dialog answered");
    fake.live.expect("> ");
    assert!(!fake.marker_exists());
    fake.assert_no_hook();
    fake.paste_prompt("first");
    assert_eq!(fake.events(3), ["SessionStart", "UserPromptSubmit", "Stop"]);
}

#[test]
fn queued_turn_order() {
    let mut fake = Fake::start("queued-turn", &[]);
    assert_eq!(fake.events(1), ["SessionStart"]);
    fake.paste_prompt("first");
    // Only one event is sent until the second prompt comes, so there is no order to keep.
    let first = fake.next_hook();
    assert_eq!(first.event["hook_event_name"], "UserPromptSubmit");
    assert_eq!(first.event["prompt"], "first");
    // The second prompt arrives during the turn.
    fake.paste_prompt("second");
    // UserPromptSubmit of the second prompt, Stop of turn 1, then the queued turn with no
    // event at its start, then Stop.
    let messages = fake.messages(3);
    let names: Vec<&str> = messages
        .iter()
        .map(|m| m.event["hook_event_name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["UserPromptSubmit", "Stop", "Stop"]);
    assert_eq!(messages[0].event["prompt"], "second");
    fake.live.expect("turn 2: second");
    fake.assert_no_hook();
}

// ---------------------------------------------------------------------------------------------
// fake-cli `paste-stall` (W1.8): the test tool of G-8. The CLI stops reading in the middle of a
// paste and sends `PermissionRequest`. Codex order: the dialog after the hook reply. Claude
// order: the dialog at once.
// ---------------------------------------------------------------------------------------------

/// The paste of these tests. It is larger than the buffers of the terminal, so the write
/// blocks while the CLI does not read.
const STALL_PASTE: usize = 256 * 1024;

/// How long the `PermissionRequest` hook of these tests takes.
const SLOW_HOOK_MS: u64 = 1000;

/// A writer that takes the place of the real one while the real one is in a thread.
struct NoWriter;

impl tower_core::pty::PtyWriter for NoWriter {
    fn write_all(&mut self, _bytes: &[u8]) -> std::io::Result<()> {
        Ok(())
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// A hook program that sleeps `SLOW_HOOK_MS` on `PermissionRequest` only, then runs the real
/// `tower-hook`.
fn slow_permission_hook(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("slow-permission-hook");
    let script = format!(
        "#!/bin/sh\npayload=$(cat)\ncase \"$payload\" in *'\"PermissionRequest\"'*) sleep {};; esac\n\
         printf '%s' \"$payload\" | {}\n",
        SLOW_HOOK_MS as f64 / 1000.0,
        bin("tower-hook").display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

struct Stalled {
    fake: Fake,
    _hook_dir: TempDir,
    /// The steps of the `--events` file: (step, ms, the whole line).
    steps: Vec<(String, u64, serde_json::Value)>,
    /// When the write of the paste started and ended (Unix ms).
    write_start: u64,
    write_end: u64,
    /// The bytes of the paste and its end, as written.
    paste_len: usize,
}

impl Stalled {
    fn step(&self, name: &str) -> &(String, u64, serde_json::Value) {
        self.steps
            .iter()
            .find(|(step, _, _)| step == name)
            .unwrap_or_else(|| panic!("no step {name:?} in {:?}", self.steps))
    }

    fn ms(&self, name: &str) -> u64 {
        self.step(name).1
    }
}

/// Start `paste-stall` with the slow hook, start a turn, and paste `STALL_PASTE` bytes (with a
/// final `\r` if `enter`) in ONE write from a thread. Return when the write ended and the last
/// step `last` is in the file.
fn run_stall(extra: &[&str], enter: bool, last: &str) -> Stalled {
    let hook_dir = TempDir::new().unwrap();
    let hook = slow_permission_hook(hook_dir.path());
    let events = hook_dir.path().join("events.jsonl");
    let mut args = vec!["--work-ms", "0", "--events", events.to_str().unwrap()];
    args.extend_from_slice(extra);
    let mut fake = Fake::start_with_hook("paste-stall", &args, &hook);
    fake.live.write("go\r");
    fake.live.expect("turn 1: go");

    let text = "x".repeat(STALL_PASTE);
    let paste = format!(
        "{PASTE_START}{text}{PASTE_END}{}",
        if enter { "\r" } else { "" }
    );
    let paste_len = paste.len();
    let mut writer = std::mem::replace(&mut fake.live.writer, Box::new(NoWriter));
    let write_start = unix_ms();
    let thread = std::thread::spawn(move || {
        writer.write_all(paste.as_bytes()).expect("the paste");
        (writer, unix_ms())
    });
    let deadline = Instant::now() + LIMIT;
    while !thread.is_finished() {
        assert!(Instant::now() < deadline, "the paste never ended");
        // Keep the output read, so the CLI never blocks on its own writes.
        if let Ok(event) = fake.live.events.recv_timeout(Duration::from_millis(10)) {
            fake.live.take(event);
        }
    }
    let (writer, write_end) = thread.join().unwrap();
    fake.live.writer = writer;

    let read_steps = || -> Vec<(String, u64, serde_json::Value)> {
        std::fs::read_to_string(&events)
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let value: serde_json::Value = serde_json::from_str(line).unwrap();
                let step = value["step"].as_str().unwrap().to_owned();
                (step, value["ms"].as_u64().unwrap(), value)
            })
            .collect()
    };
    wait_for(&format!("the step {last:?}"), || {
        read_steps().iter().any(|(step, _, _)| step == last)
    });
    Stalled {
        steps: read_steps(),
        fake,
        _hook_dir: hook_dir,
        write_start,
        write_end,
        paste_len,
    }
}

/// Codex order: the CLI stops reading in the middle of the paste, the write blocks, the
/// dialog comes only after the hook reply, and then the rest of the paste goes into the dialog.
/// The final `\r` approves: this is what the prompt gate must prevent.
#[test]
fn paste_stall_codex_order_draws_the_dialog_after_the_hook_reply() {
    let mut run = run_stall(
        &["--kind", "codex", "--dialog-after-hook"],
        true,
        "hook_reply",
    );
    wait_for("the marker file", || run.fake.marker_exists());

    // The CLI stopped in the middle of the paste.
    let paste_bytes = run.step("stall").2["paste_bytes"].as_u64().unwrap() as usize;
    assert!(
        (1024..STALL_PASTE).contains(&paste_bytes),
        "the CLI stopped after {paste_bytes} bytes of the paste"
    );
    // The order: stall, hook reply, dialog, read again, approved.
    let names: Vec<&str> = run.steps.iter().map(|(step, _, _)| step.as_str()).collect();
    assert_eq!(
        names,
        ["stall", "hook_reply", "dialog", "resume", "approved"]
    );
    let waited = run.ms("dialog") - run.ms("stall");
    assert!(
        waited >= SLOW_HOOK_MS - 50,
        "the dialog came {waited} ms after the stop, before the hook reply"
    );
    // The write blocked until the CLI read again.
    assert!(
        run.write_end >= run.ms("resume"),
        "the write ended at {} and the CLI read again at {}: it did not block",
        run.write_end,
        run.ms("resume")
    );
    assert!(run.write_end - run.write_start >= SLOW_HOOK_MS - 50);
    // All bytes arrived after the stop, and the hook events are in order.
    wait_for("the whole paste in the record", || {
        run.fake.record().len() == "go\r".len() + run.paste_len
    });
    assert_eq!(
        run.fake.events(6),
        [
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PermissionRequest",
            "PostToolUse",
            "Stop"
        ]
    );
    run.fake.live.expect("approved");
}

/// Claude order: the dialog is drawn at once, while the hook still runs, and the rest of the
/// paste with its `\r` approves the dialog BEFORE the hook reply (the failure of P8).
#[test]
fn paste_stall_claude_order_draws_the_dialog_before_the_hook_reply() {
    let run = run_stall(&[], true, "hook_reply");
    wait_for("the marker file", || run.fake.marker_exists());
    let names: Vec<&str> = run.steps.iter().map(|(step, _, _)| step.as_str()).collect();
    assert_eq!(names[..3], ["stall", "dialog", "resume"]);
    assert!(run.ms("dialog") + SLOW_HOOK_MS - 50 <= run.ms("hook_reply"));
    assert!(
        run.ms("approved") < run.ms("hook_reply"),
        "the dialog was approved at {} and the hook replied at {}",
        run.ms("approved"),
        run.ms("hook_reply")
    );
    assert!(run.write_end < run.ms("hook_reply"));
}

/// What a correct gate leaves: the paste ends with no `\r`. The rest of the paste goes into the
/// dialog and does not answer it. The operator answers it.
#[test]
fn paste_stall_with_no_enter_leaves_the_dialog_open() {
    let mut run = run_stall(&["--kind", "codex", "--dialog-after-hook"], false, "resume");
    wait_for("the whole paste in the record", || {
        run.fake.record().len() == "go\r".len() + run.paste_len
    });
    std::thread::sleep(QUIET);
    assert!(!run.fake.marker_exists(), "the paste answered the dialog");
    run.fake.live.write("2");
    run.fake.live.expect("denied");
    assert!(!run.fake.marker_exists());
}

/// A turn with no paste in 10 s ends as `echo` does, and the reader never stops.
#[test]
fn paste_stall_typed_keys_do_not_stop_the_reader() {
    let mut fake = Fake::start("paste-stall", &["--work-ms", "0"]);
    fake.live.write("go\r");
    fake.live.expect("turn 1: go");
    // Typed keys are not a paste: no stop, no dialog.
    fake.live.write(&"y".repeat(4096));
    assert_eq!(fake.events(2), ["SessionStart", "UserPromptSubmit"]);
    fake.assert_no_hook();
    wait_for("the typed keys in the record", || {
        fake.record().len() == "go\r".len() + 4096
    });
}
