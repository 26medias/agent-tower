//! `fake-cli`: a scripted fake agent for tests. It starts no model and costs no tokens.
//!
//! It acts like the terminal side of Claude or Codex:
//! - raw mode with no echo (as a real TUI), and bracketed paste turned on (`ESC[?2004h`);
//! - every byte that it reads from stdin goes to the `--record` file, with a flush after each read;
//! - it reports events by running the real `tower-hook` program with the hook JSON on stdin,
//!   and it does this BEFORE it draws a dialog.
//!
//! Usage: `fake-cli [--script echo|perm-dialog|startup-dialog|queued-turn|absorbed-prompt|paste-stall] [--kind claude|codex]
//! [--record <file>] [--hook-record <file>] [--hook <program>] [--marker <file>] [--work-ms <n>] [--tools <n>] [--hook-gap-ms <n>] [--cli-session-id <id>]
//! [--stall-after <bytes>] [--dialog-after-hook] [--events <file>] [PROMPT]`
//!
//! `--hook-record <file>`: each reason that the hook program blocks a stop with is appended to the
//! file as one JSON line `{"reason": "..."}`. A test reads it to see what the hook delivered.
//!
//! `PROMPT` (one positional argument, not starting with `--`) is the first prompt, as the `[PROMPT]` of a real CLI.
//!
//! `--hook-gap-ms` (default 25) is the pause after each hook call, as the gaps between the hook
//! events of a real CLI.
//! `--hook` defaults to the environment variable `TOWER_HOOK`. `tower-hook` reads `TOWER_SESSION`
//! and `TOWER_SOCKET` from the environment. Without a hook program, no event is sent.
//!
//! Scripts (a "prompt" is a bracketed paste followed by `\r`, or typed text followed by `\r`):
//! - `echo`: `SessionStart` at start (Codex kind: at the first prompt). On a prompt:
//!   `UserPromptSubmit`, prints the text, works for `--work-ms`, `Stop`. If the hook program
//!   prints a `block` decision for the `Stop`, the turn goes on: the CLI prints
//!   `hook says: <reason>`, works again, and sends a new `Stop` with `stop_hook_active` true.
//!   With `--tools <n>` (default 0) the turn first makes n tool calls: `PreToolUse`, work,
//!   `PostToolUse`, each with a `tool_use_id`. An `additionalContext` that the hook program
//!   prints for a `PostToolUse` is printed as `tool context: <text>` and written to
//!   `--hook-record` as `{"context": "..."}` (the hook path of Claude, W spec A.4).
//! - `perm-dialog`: on a prompt: `UserPromptSubmit`, `PreToolUse`, `PermissionRequest`, then the
//!   dialog "1. Yes  2. No". `\r` or `1`: writes the `--marker` file, `PostToolUse`, `Stop`.
//!   `2` or Esc: no event (Claude kind), or `Interrupt` (Codex kind), and back to the prompt.
//! - `startup-dialog`: at start NO hook, a dialog with a dangerous default. `\r` writes the
//!   `--marker` file. `1` goes on with no marker. `2` or Esc ends the process with code 1.
//!   Then it acts as `echo`.
//! - `exit-at-once`: no hook and no turn; the process ends at once with code 0 (a CLI that cannot
//!   work: an expired login, a plan at its limit).
//! - `queued-turn`: on a prompt: `UserPromptSubmit`, then it WAITS for a second prompt (10 s
//!   at most), `UserPromptSubmit` for it, works, `Stop`, then a second turn with no event at
//!   its start, works, `Stop`. This is the Claude queued-turn order. The second turn writes
//!   one line and then nothing while it works, so a `--work-ms` over 2000 makes it a QUIET
//!   queued turn. Its `Stop` ends as `echo` does (a blocked `Stop` continues the turn).
//! - `absorbed-prompt`: on a prompt: `UserPromptSubmit`, then it WAITS for a second prompt (10 s
//!   at most), `UserPromptSubmit` for it, works, and ends the turn as `echo` does (a blocked
//!   `Stop` continues the turn). NO second turn comes. This is the order of Claude Code 2.1.330
//!   when it takes a prompt in during a turn (PROBED for T-21).
//!
//! - `paste-stall` (W1.8, for test G-8 of the prompt gate, W spec A.5): on a prompt:
//!   `UserPromptSubmit`, then a turn of up to 10 s that reads its input (as Codex steers a paste
//!   into the turn). When a paste comes in that turn and `--stall-after` bytes of it (default
//!   1024) are read, the CLI STOPS READING its input in the middle of the paste: the writer of
//!   the terminal then blocks when the buffer of the terminal is full. It sends `PreToolUse` and
//!   `PermissionRequest`, draws the dialog "1. Yes  2. No" as `perm-dialog`, and then reads again.
//!   The rest of the paste then goes into the dialog: a `\r` approves (the marker file), as a
//!   real dialog does. With no paste in 10 s, the turn ends as `echo` does.
//!   - With no `--dialog-after-hook`, the dialog is drawn at once, while the hook program still
//!     runs (the order of Claude 2.1.332, PROBED in P8).
//!   - With `--dialog-after-hook`, the CLI waits for the hook program to end (its reply) before
//!     it draws the dialog (the order of Codex 0.171.0, PROBED in P8).
//!
//! `--events <file>`: `paste-stall` appends one JSON line for each step, with `ms` (Unix time in
//! milliseconds): `stall` (with `paste_bytes`, the bytes of the paste read before the stop),
//! `hook_reply` (the `PermissionRequest` hook program ended), `dialog` (the dialog is drawn),
//! `resume` (the CLI reads again), `approved`, `denied`. A test compares the order and the times.
//!
//! The text `/exit` or `/exit <code>` as a prompt ends the process (Claude kind: `SessionEnd`).
//! End of input ends the process with code 0.

mod hooks;
mod input;
mod term;

use hooks::{Hooks, Kind};
use input::{Input, Key, Next};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use term::out;

const PERM_COMMAND: &str = "touch probe_perm.txt";

/// How long `queued-turn` waits for the second prompt, and `paste-stall` for a paste.
const QUEUE_WAIT: Duration = Duration::from_secs(10);

/// The start of a bracketed paste.
const PASTE_START: &[u8] = b"\x1b[200~";
/// The end of a bracketed paste.
const PASTE_END: &[u8] = b"\x1b[201~";

/// How often `paste-stall` looks for the stop of the reader while it reads its input.
const STALL_POLL: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Echo,
    PermDialog,
    StartupDialog,
    ExitAtOnce,
    QueuedTurn,
    AbsorbedPrompt,
    PasteStall,
}

struct Opts {
    script: Script,
    kind: Kind,
    record: Option<PathBuf>,
    /// Where the reasons of blocked stops are written (`--hook-record`).
    hook_record: Option<PathBuf>,
    hook: Option<PathBuf>,
    marker: Option<PathBuf>,
    work: Duration,
    /// `echo`: the tool calls of each turn (`--tools`).
    tools: u32,
    /// Pause after each hook call (`--hook-gap-ms`).
    hook_gap: Duration,
    cli_session_id: String,
    /// A positional argument, as the `[PROMPT]` of a real CLI. It is the first prompt.
    first_prompt: Option<String>,
    /// `paste-stall`: the bytes of a paste that the CLI reads before it stops reading.
    stall_after: usize,
    /// `paste-stall`: draw the dialog only after the `PermissionRequest` hook program ended.
    dialog_after_hook: bool,
    /// `paste-stall`: the file of the steps (`--events`).
    events: Option<PathBuf>,
}

fn parse_args() -> Result<Opts, String> {
    let mut opts = Opts {
        script: Script::Echo,
        kind: Kind::Claude,
        record: None,
        hook_record: None,
        hook: std::env::var_os("TOWER_HOOK")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
        marker: None,
        work: Duration::from_millis(100),
        tools: 0,
        hook_gap: Duration::from_millis(25),
        cli_session_id: "00000000-0000-4000-8000-000000000001".into(),
        first_prompt: None,
        stall_after: 1024,
        dialog_after_hook: false,
        events: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--script" => {
                opts.script = match value()?.as_str() {
                    "echo" => Script::Echo,
                    "perm-dialog" => Script::PermDialog,
                    "startup-dialog" => Script::StartupDialog,
                    "exit-at-once" => Script::ExitAtOnce,
                    "queued-turn" => Script::QueuedTurn,
                    "absorbed-prompt" => Script::AbsorbedPrompt,
                    "paste-stall" => Script::PasteStall,
                    other => return Err(format!("unknown script {other:?}")),
                }
            }
            "--kind" => {
                opts.kind = match value()?.as_str() {
                    "claude" => Kind::Claude,
                    "codex" => Kind::Codex,
                    other => return Err(format!("unknown kind {other:?}")),
                }
            }
            "--record" => opts.record = Some(value()?.into()),
            "--hook-record" => opts.hook_record = Some(value()?.into()),
            "--hook" => opts.hook = Some(value()?.into()),
            "--marker" => opts.marker = Some(value()?.into()),
            "--tools" => {
                opts.tools = value()?.parse().map_err(|_| "--tools needs a number")?;
            }
            "--work-ms" => {
                let ms: u64 = value()?.parse().map_err(|_| "--work-ms needs a number")?;
                opts.work = Duration::from_millis(ms);
            }
            "--hook-gap-ms" => {
                let ms: u64 = value()?
                    .parse()
                    .map_err(|_| "--hook-gap-ms needs a number")?;
                opts.hook_gap = Duration::from_millis(ms);
            }
            "--cli-session-id" => opts.cli_session_id = value()?,
            "--stall-after" => {
                opts.stall_after = value()?
                    .parse()
                    .map_err(|_| "--stall-after needs a number")?;
            }
            "--dialog-after-hook" => opts.dialog_after_hook = true,
            "--events" => opts.events = Some(value()?.into()),
            other if !other.starts_with("--") => opts.first_prompt = Some(other.to_owned()),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(opts)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(opts) => opts,
        Err(message) => {
            eprintln!("fake-cli: {message}");
            return ExitCode::from(2);
        }
    };
    let code = run(opts);
    ExitCode::from(code)
}

fn run(opts: Opts) -> u8 {
    if opts.script == Script::ExitAtOnce {
        return 0;
    }
    let record = match &opts.record {
        Some(path) => match File::create(path) {
            Ok(file) => Some(file),
            Err(error) => {
                eprintln!("fake-cli: cannot open {}: {error}", path.display());
                return 2;
            }
        },
        None => None,
    };
    let mut raw = match term::RawMode::enter() {
        Ok(raw) => raw,
        Err(error) => {
            eprintln!("fake-cli: cannot set raw mode: {error}");
            return 2;
        }
    };

    // A thread reads stdin and records each read, so the record shows what arrived even when
    // the main thread is busy in a turn.
    let (sender, receiver) = mpsc::channel();
    let (stall, stall_link) = if opts.script == Script::PasteStall {
        let (stall, link) = Stall::new(opts.stall_after);
        (Some(stall), Some(link))
    } else {
        (None, None)
    };
    std::thread::spawn(move || read_stdin(record, sender, stall));

    out(b"\x1b[?2004h");
    let mut hooks = Hooks::new(opts.hook.clone(), opts.kind, opts.cli_session_id.clone());
    hooks.gap = opts.hook_gap;
    let mut app = App {
        opts,
        hooks,
        input: Input::new(receiver),
        started: false,
        first_prompt: None,
        stall: stall_link,
    };
    app.first_prompt = app.opts.first_prompt.take();
    let code = app.run();
    out(b"\x1b[?2004l");
    raw.restore();
    code
}

/// Read stdin until the end. Write each chunk to the record file and flush, then send it on.
/// With a `stall` (script `paste-stall`), the reader stops in the middle of a paste: see `Stall`.
fn read_stdin(mut record: Option<File>, sender: mpsc::Sender<Vec<u8>>, mut stall: Option<Stall>) {
    let mut stdin = std::io::stdin().lock();
    let mut buffer = [0u8; 4096];
    loop {
        let count = match stdin.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => count,
        };
        if let Some(file) = record.as_mut() {
            let _ = file.write_all(&buffer[..count]);
            let _ = file.flush();
        }
        if sender.send(buffer[..count].to_vec()).is_err() {
            break;
        }
        if let Some(stall) = stall.as_mut()
            && stall.feed(&buffer[..count])
            && !stall.stop()
        {
            break;
        }
    }
}

/// The reader side of `paste-stall`. It follows the paste marks in the bytes that it reads. When
/// the main thread armed it (a turn runs), and `after` bytes of one paste are read and the paste
/// is not ended, the reader tells the main thread and reads NOTHING until the main thread says
/// so. It stops one time only.
struct Stall {
    after: usize,
    armed: Arc<AtomicBool>,
    notice: mpsc::Sender<usize>,
    resume: mpsc::Receiver<()>,
    /// The last bytes, to find a mark that two reads split.
    tail: Vec<u8>,
    /// The bytes of the open paste read so far, or `None` out of a paste.
    in_paste: Option<usize>,
    done: bool,
}

/// The main-thread side of `Stall`.
struct StallLink {
    armed: Arc<AtomicBool>,
    notice: mpsc::Receiver<usize>,
    resume: mpsc::Sender<()>,
}

impl Stall {
    fn new(after: usize) -> (Stall, StallLink) {
        let armed = Arc::new(AtomicBool::new(false));
        let (notice_tx, notice_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        let stall = Stall {
            after,
            armed: Arc::clone(&armed),
            notice: notice_tx,
            resume: resume_rx,
            tail: Vec::new(),
            in_paste: None,
            done: false,
        };
        let link = StallLink {
            armed,
            notice: notice_rx,
            resume: resume_tx,
        };
        (stall, link)
    }

    /// Follow the marks in `bytes`. True when the reader must stop now.
    fn feed(&mut self, bytes: &[u8]) -> bool {
        for &byte in bytes {
            self.tail.push(byte);
            if self.tail.len() > PASTE_START.len() {
                self.tail.remove(0);
            }
            match self.in_paste.as_mut() {
                None if self.tail.ends_with(PASTE_START) => self.in_paste = Some(0),
                None => {}
                Some(_) if self.tail.ends_with(PASTE_END) => self.in_paste = None,
                Some(count) => *count += 1,
            }
        }
        !self.done
            && self.armed.load(Ordering::SeqCst)
            && self.in_paste.is_some_and(|count| count >= self.after)
    }

    /// Tell the main thread, and wait until it says to read again. False when it is gone.
    fn stop(&mut self) -> bool {
        self.done = true;
        let count = self.in_paste.unwrap_or(0);
        self.notice.send(count).is_ok() && self.resume.recv().is_ok()
    }
}

enum Prompt {
    Text(String),
    Eof,
    Timeout,
}

struct App {
    opts: Opts,
    hooks: Hooks,
    input: Input,
    /// `SessionStart` was sent.
    started: bool,
    /// The positional prompt, used for the first turn.
    first_prompt: Option<String>,
    /// The link to the reader for `paste-stall`.
    stall: Option<StallLink>,
}

impl App {
    fn run(&mut self) -> u8 {
        if self.opts.script == Script::StartupDialog {
            // No hook before the dialog is answered (spec 4.2, startup dialogs).
            if let Some(code) = self.startup_dialog() {
                return code;
            }
        }
        if self.opts.kind == Kind::Claude {
            self.session_start();
        }
        loop {
            let text = match self.first_prompt.take() {
                Some(text) => text,
                None => {
                    out(b"> ");
                    match self.read_prompt(None) {
                        Prompt::Text(text) => text,
                        Prompt::Eof | Prompt::Timeout => return 0,
                    }
                }
            };
            if let Some(code) = parse_exit(&text) {
                if self.opts.kind == Kind::Claude {
                    self.hooks.send("SessionEnd", json!({}));
                }
                return code;
            }
            // Codex sends `SessionStart` only at the first prompt.
            self.session_start();
            self.hooks.next_turn();
            let finished = match self.opts.script {
                Script::Echo | Script::StartupDialog => self.echo_turn(&text),
                Script::PermDialog => self.perm_turn(&text),
                // `run` returns before the loop for this script.
                Script::ExitAtOnce => false,
                Script::QueuedTurn => self.queued_turn(&text),
                Script::AbsorbedPrompt => self.absorbed_turn(&text),
                Script::PasteStall => self.stall_turn(&text),
            };
            if !finished {
                return 0;
            }
        }
    }

    fn session_start(&mut self) {
        if !self.started {
            self.started = true;
            self.hooks.send("SessionStart", json!({}));
        }
    }

    fn work(&self) {
        std::thread::sleep(self.opts.work);
    }

    /// Read a prompt: typed text or a paste, ended by Enter.
    fn read_prompt(&mut self, deadline: Option<Instant>) -> Prompt {
        let mut draft = String::new();
        loop {
            match self.input.next(deadline) {
                Next::Eof => return Prompt::Eof,
                Next::Timeout => return Prompt::Timeout,
                Next::Key(Key::Char(c)) => draft.push(c),
                Next::Key(Key::Paste(text)) => draft.push_str(&text),
                Next::Key(Key::Backspace) => {
                    draft.pop();
                }
                Next::Key(Key::CtrlC) => draft.clear(),
                Next::Key(Key::Enter) if !draft.is_empty() => return Prompt::Text(draft),
                Next::Key(Key::Enter | Key::Esc | Key::Seq(_)) => {}
            }
        }
    }

    fn echo_turn(&mut self, text: &str) -> bool {
        self.hooks
            .send("UserPromptSubmit", json!({ "prompt": text }));
        out(format!("\r\nyou said: {}\r\n", text.replace('\n', "\r\n")).as_bytes());
        for call in 1..=self.opts.tools {
            let id = format!("toolu_fake_{}_{call}", self.seq_turn());
            self.hooks.tool_call("PreToolUse", &id);
            out(format!("\r\ntool call {call}\r\n").as_bytes());
            self.work();
            if let Some(context) = self.hooks.tool_call("PostToolUse", &id) {
                self.record(json!({ "context": context }));
                out(format!("\r\ntool context: {}\r\n", context.replace('\n', "\r\n")).as_bytes());
            }
        }
        self.work();
        self.end_turn();
        true
    }

    fn seq_turn(&self) -> u64 {
        self.hooks.turn()
    }

    /// Append one JSON line to the `--hook-record` file.
    fn record(&self, line: Value) {
        if let Some(path) = &self.opts.hook_record
            && let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
        {
            let _ = writeln!(file, "{line}");
        }
    }

    /// The turn ends: send `Stop`. If the hook blocks it, the turn goes on with the reason, as a
    /// real CLI does, and the next `Stop` has `stop_hook_active`.
    fn end_turn(&mut self) {
        let mut active = false;
        while let Some(reason) = self.hooks.stop(active) {
            if let Some(path) = &self.opts.hook_record
                && let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
            {
                let _ = writeln!(file, "{}", json!({ "reason": reason }));
            }
            out(format!("\r\nhook says: {}\r\n", reason.replace('\n', "\r\n")).as_bytes());
            self.work();
            active = true;
        }
    }

    fn perm_turn(&mut self, text: &str) -> bool {
        self.hooks
            .send("UserPromptSubmit", json!({ "prompt": text }));
        self.hooks.send_tool("PreToolUse", PERM_COMMAND);
        self.hooks.send_tool("PermissionRequest", PERM_COMMAND);
        // The hooks are sent. Now draw the dialog.
        draw_dialog();
        self.permission_dialog(None)
    }

    /// The permission dialog is on the screen: wait for its answer. `\r` or `1` approves, `2` or
    /// Esc denies. False at the end of input. `hook` is a `PermissionRequest` hook that can still
    /// run (the Claude order of `paste-stall`). The answer itself does not wait for it, but the
    /// next hook event does, so the events keep their order.
    fn permission_dialog(&mut self, mut hook: Option<std::thread::JoinHandle<()>>) -> bool {
        loop {
            match self.input.next(None) {
                Next::Eof | Next::Timeout => return false,
                Next::Key(Key::Enter | Key::Char('1')) => {
                    if let Some(marker) = &self.opts.marker {
                        let _ = std::fs::write(marker, "approved\n");
                    }
                    self.event("approved", json!({}));
                    out(b"approved\r\n");
                    join(hook.take());
                    self.hooks.send_tool("PostToolUse", PERM_COMMAND);
                    self.work();
                    self.end_turn();
                    return true;
                }
                Next::Key(Key::Char('2') | Key::Esc) => {
                    // Claude sends nothing on a deny. Codex sends `Interrupt`.
                    join(hook.take());
                    if self.opts.kind == Kind::Codex {
                        self.hooks.send("Interrupt", json!({}));
                    }
                    self.event("denied", json!({}));
                    out(b"denied\r\n");
                    return true;
                }
                // Other keys, and a paste, do nothing in a dialog.
                Next::Key(_) => {}
            }
        }
    }

    fn queued_turn(&mut self, text: &str) -> bool {
        self.hooks
            .send("UserPromptSubmit", json!({ "prompt": text }));
        out(format!("\r\nturn 1: {text}\r\n").as_bytes());
        let mut queued = None;
        match self.read_prompt(Some(Instant::now() + QUEUE_WAIT)) {
            Prompt::Text(second) => {
                self.hooks.next_turn();
                self.hooks
                    .send("UserPromptSubmit", json!({ "prompt": second }));
                queued = Some(second);
            }
            Prompt::Eof => return false,
            Prompt::Timeout => {}
        }
        self.work();
        self.hooks.send("Stop", json!({}));
        if let Some(second) = queued {
            // The queued turn starts with no event.
            out(format!("turn 2: {second}\r\n").as_bytes());
            self.work();
            // As `echo`: a blocked `Stop` continues the turn (T-76).
            self.end_turn();
        }
        true
    }

    /// The CLI takes a second prompt in during the turn: a `UserPromptSubmit` for it, and then
    /// one turn end. No queued turn follows.
    fn absorbed_turn(&mut self, text: &str) -> bool {
        self.hooks
            .send("UserPromptSubmit", json!({ "prompt": text }));
        out(format!("\r\nturn 1: {text}\r\n").as_bytes());
        match self.read_prompt(Some(Instant::now() + QUEUE_WAIT)) {
            Prompt::Text(second) => {
                self.hooks
                    .send("UserPromptSubmit", json!({ "prompt": second }));
                out(format!("taken in: {second}\r\n").as_bytes());
            }
            Prompt::Eof => return false,
            Prompt::Timeout => {}
        }
        self.work();
        self.end_turn();
        true
    }

    /// `paste-stall`: a turn that reads its input, and stops reading in the middle of a paste.
    fn stall_turn(&mut self, text: &str) -> bool {
        self.hooks
            .send("UserPromptSubmit", json!({ "prompt": text }));
        let Some(link) = self.stall.as_ref() else {
            return false;
        };
        // Armed before the text: a test that waits for the text can then paste at once.
        link.armed.store(true, Ordering::SeqCst);
        out(format!("\r\nturn 1: {text}\r\n").as_bytes());
        let deadline = Instant::now() + QUEUE_WAIT;
        let paste_bytes = loop {
            if let Ok(count) = self.link().notice.try_recv() {
                break count;
            }
            let now = Instant::now();
            if now >= deadline {
                // No paste in the turn: it ends as `echo` does.
                self.link().armed.store(false, Ordering::SeqCst);
                self.work();
                self.end_turn();
                return true;
            }
            // A key or a part of a paste goes into the input box of the turn.
            if let Next::Eof = self.input.next(Some((now + STALL_POLL).min(deadline))) {
                return false;
            }
        };
        self.link().armed.store(false, Ordering::SeqCst);
        self.event("stall", json!({ "paste_bytes": paste_bytes }));
        self.hooks.send_tool("PreToolUse", PERM_COMMAND);
        let hook = if self.opts.dialog_after_hook {
            // Codex: the hook program ends (its reply), and only then the dialog is drawn.
            self.hooks.send_tool("PermissionRequest", PERM_COMMAND);
            self.event("hook_reply", json!({}));
            None
        } else {
            // Claude: the dialog is drawn while the hook program still runs.
            let events = self.opts.events.clone();
            Some(
                self.hooks
                    .spawn_tool("PermissionRequest", PERM_COMMAND, move || {
                        write_event(events.as_deref(), "hook_reply", json!({}));
                    }),
            )
        };
        draw_dialog();
        self.event("dialog", json!({}));
        // The CLI reads again: the rest of the paste goes into the dialog.
        self.event("resume", json!({}));
        let _ = self.link().resume.send(());
        self.permission_dialog(hook)
    }

    fn link(&self) -> &StallLink {
        self.stall
            .as_ref()
            .expect("paste-stall has a link to the reader")
    }

    /// Append one step to the `--events` file.
    fn event(&self, step: &str, extra: serde_json::Value) {
        write_event(self.opts.events.as_deref(), step, extra);
    }

    /// Draw the dialog and wait. `None` means go on. `Some(code)` means end with that code.
    fn startup_dialog(&mut self) -> Option<u8> {
        out(
            b"Do you trust the files in this folder?\r\n  1. Yes, proceed\r\n  2. No, exit\r\n\
              (Enter selects: No, exit)\r\n",
        );
        loop {
            match self.input.next(None) {
                Next::Eof | Next::Timeout => return Some(0),
                Next::Key(Key::Enter) => {
                    if let Some(marker) = &self.opts.marker {
                        let _ = std::fs::write(marker, "enter at startup dialog\n");
                    }
                    out(b"dialog answered\r\n");
                    return None;
                }
                Next::Key(Key::Char('1')) => {
                    out(b"dialog answered\r\n");
                    return None;
                }
                Next::Key(Key::Char('2') | Key::Esc) => {
                    out(b"exit\r\n");
                    return Some(1);
                }
                Next::Key(_) => {}
            }
        }
    }
}

/// Wait for the end of a hook that runs in a thread, if there is one.
fn join(hook: Option<std::thread::JoinHandle<()>>) {
    if let Some(hook) = hook {
        let _ = hook.join();
    }
}

/// Draw the permission dialog.
fn draw_dialog() {
    out(format!("\r\nRun: {PERM_COMMAND}\r\n  1. Yes  2. No\r\n").as_bytes());
}

/// Append `{"step": step, "ms": <Unix ms>, ...extra}` to `file`, as one line.
fn write_event(file: Option<&Path>, step: &str, extra: serde_json::Value) {
    let Some(file) = file else {
        return;
    };
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut line = json!({ "step": step, "ms": ms });
    if let (Some(line), Some(extra)) = (line.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            line.insert(key.clone(), value.clone());
        }
    }
    if let Ok(mut out) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let _ = writeln!(out, "{line}");
    }
}

/// `/exit` or `/exit <code>`.
fn parse_exit(text: &str) -> Option<u8> {
    let rest = text.trim().strip_prefix("/exit")?;
    let rest = rest.trim();
    if rest.is_empty() {
        Some(0)
    } else {
        rest.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_command() {
        assert_eq!(parse_exit("/exit"), Some(0));
        assert_eq!(parse_exit(" /exit 7 "), Some(7));
        assert_eq!(parse_exit("/exit x"), None);
        assert_eq!(parse_exit("hello"), None);
        assert_eq!(parse_exit("/exiting"), None);
    }
}
