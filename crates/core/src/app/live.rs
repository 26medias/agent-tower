//! One live session of the app: the `Session`, its process handle, the output buffer, and the
//! three pump threads that connect it to the database and to the observers.
//!
//! # Threads of one session (all std threads, all end by themselves)
//!
//! - **hooks**: reads the hook events of this session from the `HookRouter`, stores the CLI
//!   session ID of a Codex session from the first event, and applies each event to the
//!   `Session` in this thread (`Session::on_hook`). So when it handles an event, the status
//!   machine has all the earlier events. It ends when the router drops the route.
//! - **status**: reads the status changes of the `Session`. It appends one status event to the
//!   database for each change. On `stopped` it sets the end time, marks the session as exited,
//!   removes the hook route and ends.
//! - **output**: reads the output chunks of the `Session`, keeps the latest bytes in a ring
//!   buffer, and gives each chunk to the attached sink. It ends after the session has exited
//!   and the queue is empty.
//!
//! # The attach algorithm (no gap, no duplicate)
//!
//! `OutBuf` holds the ring buffer (the latest `SCROLLBACK_LIMIT` bytes of output) and the sink.
//! The output thread takes the `out` mutex for each chunk, appends the chunk to the ring AND reads
//! the current sink in the same critical section. `attach` takes the same mutex, copies the ring
//! (this is the scrollback) AND installs the new sink in one critical section. So each chunk is
//! in exactly one of two places: the scrollback (it was appended before the attach), or the new
//! sink (it was appended after). The sink is called after the mutex is released, by the output
//! thread only, so one sink sees its chunks in order and a slow sink cannot block `attach`.
//! The old sink can still get a chunk that was appended before the attach. That is harmless: it
//! is a replaced sink.
//!
//! The ring buffer is used, and not the log file, for a session that this process runs: the log
//! is written by the PTY reader BEFORE the chunk goes through the channels (`pty.rs`, read_loop),
//! so the log is ahead of the stream by an unknown amount, and the rotation of the log makes
//! byte offsets of the file differ from byte offsets of the output. The log file has the same
//! bytes, and it serves the sessions of an earlier run of the app (`read_log_tail`).

use super::{Observer, OutputSink, SessionView};
use crate::adapter::cli_session_id_from_event;
use crate::hookrx::HookReply;
use crate::model::CliKind;
use crate::session::{HookRouter, OutputChunk, Routed, Session, SessionHandle, StatusChange};
use crate::status::{HookEvent, HookKind, Status};
use crate::store::Database;
use serde_json::Value;
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The most output that `attach` returns as scrollback (the contract says 256 KB).
pub const SCROLLBACK_LIMIT: usize = 256 * 1024;

/// How often the output thread checks whether the session has exited.
const OUTPUT_POLL: Duration = Duration::from_millis(100);

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Unix milliseconds.
pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub(crate) fn warn(message: &str) {
    eprintln!("agent-tower: {message}");
}

/// The observer, shared by the Tower and by the threads of the sessions.
#[derive(Default)]
pub(crate) struct Notifier {
    observer: Mutex<Option<Arc<dyn Observer>>>,
}

impl Notifier {
    pub fn set(&self, observer: Arc<dyn Observer>) {
        *locked(&self.observer) = Some(observer);
    }

    fn get(&self) -> Option<Arc<dyn Observer>> {
        locked(&self.observer).clone()
    }

    pub fn session_changed(&self, path: &Path, view: &SessionView) {
        if let Some(observer) = self.get() {
            observer.session_changed(path, view);
        }
    }

    pub fn floor_changed(&self, path: &Path) {
        if let Some(observer) = self.get() {
            observer.floor_changed(path);
        }
    }

    pub fn tasks_changed(&self, path: &Path) {
        if let Some(observer) = self.get() {
            observer.tasks_changed(path);
        }
    }

    pub fn questions_changed(&self, path: &Path) {
        if let Some(observer) = self.get() {
            observer.questions_changed(path);
        }
    }

    pub fn employee_started(&self, path: &Path, event: &super::EmployeeStarted) {
        if let Some(observer) = self.get() {
            observer.employee_started(path, event);
        }
    }

    pub fn notice(&self, path: &Path, kind: &str, text: &str) {
        if let Some(observer) = self.get() {
            observer.notice(path, kind, text);
        }
    }

    /// A notice about one employee (`Observer::notice_for`).
    pub fn notice_for(&self, path: &Path, kind: &str, text: &str, slug: &str) {
        if let Some(observer) = self.get() {
            observer.notice_for(path, kind, text, slug);
        }
    }

    pub fn operator_asked(&self, path: &Path, event: &super::OperatorAsked) {
        if let Some(observer) = self.get() {
            observer.operator_asked(path, event);
        }
    }

    pub fn question_asked(&self, path: &Path, event: &super::QuestionAsked) {
        if let Some(observer) = self.get() {
            observer.question_asked(path, event);
        }
    }

    pub fn message_delivered(&self, path: &Path, event: &super::MessageDelivered) {
        if let Some(observer) = self.get() {
            observer.message_delivered(path, event);
        }
    }

    pub fn mods_changed(&self, items: &[crate::layouts::ModsChangedItem]) {
        if let Some(observer) = self.get() {
            observer.mods_changed(items);
        }
    }
}

struct OutBuf {
    ring: VecDeque<u8>,
    sink: Option<Arc<dyn OutputSink>>,
}

pub(crate) struct Live {
    pub id: String,
    /// The key of the floor (a real path).
    pub path: PathBuf,
    pub slug: String,
    pub session: Session,
    handle: Mutex<Option<SessionHandle>>,
    out: Mutex<OutBuf>,
    /// The last view that was sent to the observer. The mutex also orders the notifications.
    last_view: Mutex<Option<SessionView>>,
    exited: AtomicBool,
    /// The CLI session has had at least one turn (a `working` status). `claude --resume` fails
    /// for a session with no turn (D3). A resume of a session that had a turn starts as `true`.
    had_turn: AtomicBool,
    /// The status as the status thread has seen it, change by change. Views use this and not
    /// `Session::status()`, so each change shows in the views, in order, and a thread that is
    /// late cannot send an older status after a newer one.
    reported: Mutex<Status>,
    cli_session_id: Mutex<Option<String>>,
    db: Mutex<Database>,
    notifier: Arc<Notifier>,
    /// Test only. Runs in `attach`, inside the critical section, after the copy of the ring.
    attach_pause: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Test only. Runs in the status thread before it handles a status change.
    before_status: Option<super::bus::StatusPause>,
    /// Setup session only. The status thread runs it after a turn ended (the status went from
    /// `working` to `idle` or `done`) and after the stop, with no lock of the session held.
    after_turn: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The status thread calls it after each status change (after the observer was told), with
    /// no lock held. The Tower uses it to deliver waiting messages and to drop the MCP token.
    on_status: Option<StatusHook>,
    /// A `working` status was seen in this run of the process. Before that, an `idle` is only the
    /// start of the CLI, and the first message is about to begin a turn. A session that started
    /// with no first message (an operator resume) has no first turn, so its first `idle` sets it
    /// too (`run_status`).
    worked: AtomicBool,
    /// The session started with a first message. See `worked`.
    has_first_message: bool,
    /// The online tools of the account at the start (W1.4). See `SessionView::account_tools`.
    account_tools: Option<bool>,
    /// What the app gave at the start (W1.5, W spec C.4). See `SessionView`.
    cli: CliKind,
    model: Option<String>,
    effort: Option<String>,
    /// The last `model` of a hook event (W1.5). `None` until one comes.
    reported_model: Mutex<Option<String>>,
    /// Sessions of employees only (Claude and Codex, not the setup session). The hook thread calls
    /// it for each `Stop` event that comes with a reply (spec 4.5: it decides if the stop is
    /// blocked to deliver messages), and for each `PostToolUse` that comes with a reply (W spec
    /// A.4, the hook path of a working Claude: it writes the waiting messages as
    /// `additionalContext`). It returns `true` when it wrote an answer.
    on_reply: Option<ReplyHook>,
    /// The status thread calls it when the status changes to `question`, with the status before.
    /// It tells the observer (the desktop notification).
    on_question: Option<QuestionHook>,
    /// What the Stop hook has done for this session (`StopState`).
    pub stop_state: Mutex<StopState>,
    /// The IDs of the messages whose paste the prompt gate stopped: their text is in the input
    /// box (T-110 item 7). The delivery paths hold them until the box ends
    /// (`Session::take_input_box_end`).
    pub in_input_box: Mutex<Vec<i64>>,
    /// How far the status thread is. See `wait_for_status`.
    status_seen: Mutex<StatusSeen>,
    status_moved: Condvar,
}

/// The progress of the status thread of a session.
#[derive(Default)]
struct StatusSeen {
    /// How many status changes the thread has handled completely (the flags, the view and the
    /// `on_status` hook). Compare with `Session::status_changes`.
    handled: u64,
    /// The thread has ended. It handles no more changes.
    ended: bool,
}

/// Marks the status thread as ended when `run_status` returns, on each path.
struct StatusEnd<'a>(&'a Live);

impl Drop for StatusEnd<'_> {
    fn drop(&mut self) {
        locked(&self.0.status_seen).ended = true;
        self.0.status_moved.notify_all();
    }
}

/// See `Live::on_status`.
pub(crate) type StatusHook = Arc<dyn Fn(&Live, Status) + Send + Sync>;

/// See `Live::on_reply`. It gets the session, the payload of the `Stop` event and the reply of
/// the hook program. It returns `true` if it blocked the stop (it wrote a `block` answer).
pub(crate) type ReplyHook = Arc<dyn Fn(&Live, &Value, &HookReply) -> bool + Send + Sync>;

/// See `Live::on_question`.
pub(crate) type QuestionHook = Arc<dyn Fn(&Live, Status) + Send + Sync>;

/// The most blocked stops in a row for one session. After this many, the next `Stop` ends the
/// turn, and the paste path delivers what waits (spec 4.5).
pub const STOP_BLOCK_LIMIT: u32 = 5;

/// What the Stop hook has done for one session: the loop guard.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct StopState {
    /// The stops that the hook blocked in a row. A `Stop` that is not blocked ends the row.
    pub blocked_in_row: u32,
    /// The highest ID of the messages that the last block gave.
    pub last_given_id: i64,
}

impl StopState {
    /// May this `Stop` be blocked? `active` is `stop_hook_active` of the payload. `newest` is the
    /// highest ID of the messages that would go out (`None`: no message). It returns `newest` if
    /// the stop may be blocked. The rules:
    /// - no message: no block;
    /// - `active` and no message newer than the last block: no block (the same message cannot
    ///   make the turn go on two times);
    /// - `STOP_BLOCK_LIMIT` blocks in a row: no block, so the turn ends and the paste path
    ///   delivers.
    ///
    /// A `Stop` that is not blocked ends the turn, so it ends the row. A `Stop` with `active`
    /// false is the start of a new row.
    pub fn may_block(&mut self, active: bool, newest: Option<i64>) -> Option<i64> {
        if !active {
            self.blocked_in_row = 0;
        }
        let allowed = newest.filter(|newest| {
            !(active && *newest <= self.last_given_id) && self.blocked_in_row < STOP_BLOCK_LIMIT
        });
        if allowed.is_none() {
            self.blocked_in_row = 0;
        }
        allowed
    }

    /// The hook wrote a block answer with messages up to `newest`.
    pub fn blocked(&mut self, newest: i64) {
        self.blocked_in_row += 1;
        self.last_given_id = self.last_given_id.max(newest);
    }
}

/// What `Live::new` needs.
pub(crate) struct LiveParts {
    pub id: String,
    pub path: PathBuf,
    pub slug: String,
    pub session: Session,
    pub handle: SessionHandle,
    pub cli_session_id: Option<String>,
    pub had_turn: bool,
    pub db: Database,
    pub notifier: Arc<Notifier>,
    pub attach_pause: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Test only. See `TestHooks::before_status`.
    pub before_status: Option<super::bus::StatusPause>,
    /// Setup session only. See `Live::after_turn`.
    pub after_turn: Option<Arc<dyn Fn() + Send + Sync>>,
    /// See `Live::on_status`.
    pub on_status: Option<StatusHook>,
    /// The session started with a first message. See `Live::worked`.
    pub has_first_message: bool,
    /// The online tools of the account at the start (W1.4). `None` for OpenCode.
    pub account_tools: Option<bool>,
    /// The CLI, the model and the effort that the app gave at the start (W1.5).
    pub cli: CliKind,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// See `Live::on_reply`.
    pub on_reply: Option<ReplyHook>,
    /// See `Live::on_question`.
    pub on_question: Option<QuestionHook>,
}

impl Live {
    pub fn new(parts: LiveParts) -> Arc<Live> {
        Arc::new(Live {
            id: parts.id,
            path: parts.path,
            slug: parts.slug,
            session: parts.session,
            handle: Mutex::new(Some(parts.handle)),
            out: Mutex::new(OutBuf {
                ring: VecDeque::new(),
                sink: None,
            }),
            last_view: Mutex::new(None),
            exited: AtomicBool::new(false),
            had_turn: AtomicBool::new(parts.had_turn),
            reported: Mutex::new(Status::Starting),
            cli_session_id: Mutex::new(parts.cli_session_id),
            db: Mutex::new(parts.db),
            notifier: parts.notifier,
            attach_pause: parts.attach_pause,
            before_status: parts.before_status,
            after_turn: parts.after_turn,
            on_status: parts.on_status,
            worked: AtomicBool::new(false),
            has_first_message: parts.has_first_message,
            account_tools: parts.account_tools,
            cli: parts.cli,
            model: parts.model,
            effort: parts.effort,
            reported_model: Mutex::new(None),
            on_reply: parts.on_reply,
            on_question: parts.on_question,
            stop_state: Mutex::new(StopState::default()),
            in_input_box: Mutex::new(Vec::new()),
            status_seen: Mutex::new(StatusSeen::default()),
            status_moved: Condvar::new(),
        })
    }

    /// A turn ran in this run of the process (a `working` status was seen).
    pub fn worked(&self) -> bool {
        self.worked.load(Ordering::SeqCst)
    }

    fn run_on_status(&self, status: Status) {
        if let Some(hook) = &self.on_status {
            hook(self, status);
        }
    }

    pub fn exited(&self) -> bool {
        self.exited.load(Ordering::SeqCst)
    }

    pub fn cli_session_id(&self) -> Option<String> {
        locked(&self.cli_session_id).clone()
    }

    /// The view of the session now.
    /// Keep the `model` text of a hook event, if it has one (W1.5). The view changes only when
    /// the model is new; `refresh` after the event sends it.
    fn note_reported_model(&self, event: &Value) {
        let Some(model) = event.get("model").and_then(Value::as_str) else {
            return;
        };
        let model = model.trim();
        if model.is_empty() {
            return;
        }
        let mut reported = locked(&self.reported_model);
        if reported.as_deref() != Some(model) {
            *reported = Some(model.to_owned());
        }
    }

    pub fn view(&self) -> SessionView {
        let status = *locked(&self.reported);
        let stopped = self.exited();
        let (draft, message_waiting, message_in_input_box) = if stopped {
            (false, false, false)
        } else {
            (
                self.session.draft(),
                self.session.message_waiting(),
                self.session.message_in_input_box(),
            )
        };
        SessionView {
            session_id: self.id.clone(),
            slug: self.slug.clone(),
            status: if stopped { Status::Stopped } else { status },
            draft,
            message_waiting,
            message_in_input_box,
            // The setup session never resumes.
            can_resume: self.slug != super::SETUP_SLUG
                && stopped
                && self.had_turn.load(Ordering::SeqCst)
                && self.cli_session_id().is_some(),
            account_tools: self.account_tools,
            cli: Some(self.cli),
            model: self.model.clone(),
            effort: self.effort.clone(),
            reported_model: locked(&self.reported_model).clone(),
        }
    }

    /// Tell the observer if the view changed since the last notification. The compare, the
    /// update and the call are in one critical section, so two threads cannot send two views
    /// in the wrong order. The observer must not call back into the Tower.
    pub fn refresh(&self) {
        let mut last = locked(&self.last_view);
        let view = self.view();
        if last.as_ref() != Some(&view) {
            *last = Some(view.clone());
            self.notifier.session_changed(&self.path, &view);
        }
    }

    /// A `Stop` event came with a reply. Ask the Stop hook of the app (employees only).
    /// With no hook, the reply is dropped and the program prints nothing.
    fn run_on_reply(&self, event: &Value, reply: &HookReply, limit: Duration) -> bool {
        match &self.on_reply {
            Some(hook) => {
                // The hook reads `worked` and the held messages, and the status thread writes
                // them. So the status thread must be level with the session first.
                self.wait_for_status(limit.saturating_sub(reply.age()));
                hook(self, event, reply)
            }
            None => false,
        }
    }

    /// Wait until the status thread has handled each status change that the session has sent
    /// until now. The hook thread calls it with no lock held. This is a wait for a condition and
    /// not a pause: it returns at once when the status thread is level, which is the usual case.
    /// `limit` only keeps the hook thread alive if a hook of the status thread hangs: after it,
    /// the caller continues with the state as it is.
    fn wait_for_status(&self, limit: Duration) {
        let sent = self.session.status_changes();
        let seen = locked(&self.status_seen);
        let _seen = self
            .status_moved
            .wait_timeout_while(seen, limit, |seen| seen.handled < sent && !seen.ended)
            .unwrap_or_else(PoisonError::into_inner);
    }

    /// The status thread handled one status change completely.
    fn status_handled(&self) {
        locked(&self.status_seen).handled += 1;
        self.status_moved.notify_all();
    }

    fn run_after_turn(&self) {
        if let Some(after_turn) = &self.after_turn {
            after_turn();
        }
    }

    /// Ask the process to end. The exit event then gives `stopped`.
    pub fn kill(&self) {
        if let Some(handle) = locked(&self.handle).as_mut() {
            let _ = handle.kill();
        }
    }

    /// Resize the terminal. A session that has ended ignores it.
    pub fn resize(&self, rows: u16, cols: u16) -> Result<(), String> {
        match locked(&self.handle).as_ref() {
            Some(handle) => handle.resize(rows, cols).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// Drop the handle: if the process still runs, this kills it and waits for it (at most about
    /// 2 s, `PtyProcess::drop`). The caller holds no other lock.
    pub fn release_process(&self) {
        let handle = locked(&self.handle).take();
        drop(handle);
    }

    /// Install `sink` and return the scrollback, in one critical section. See the module text.
    pub fn attach(&self, sink: Arc<dyn OutputSink>) -> Vec<u8> {
        let mut out = locked(&self.out);
        let scrollback: Vec<u8> = out.ring.iter().copied().collect();
        if let Some(pause) = &self.attach_pause {
            pause();
        }
        out.sink = Some(sink);
        scrollback
    }

    fn deliver(&self, bytes: &[u8]) {
        let sink = {
            let mut out = locked(&self.out);
            out.ring.extend(bytes);
            let excess = out.ring.len().saturating_sub(SCROLLBACK_LIMIT);
            if excess > 0 {
                out.ring.drain(..excess);
            }
            out.sink.clone()
        };
        if let Some(sink) = sink {
            sink.output(bytes);
        }
    }

    fn store_cli_session_id(&self, id: &str) {
        let result = locked(&self.db).set_cli_session_id(&self.id, id);
        match result {
            Ok(()) => *locked(&self.cli_session_id) = Some(id.to_owned()),
            Err(error) => warn(&format!(
                "cannot store the CLI session ID of {}: {error}",
                self.id
            )),
        }
    }

    fn record_status(&self, status: Status) {
        let result = locked(&self.db).append_status_event(&self.id, status.as_str(), now_ms());
        if let Err(error) = result {
            warn(&format!(
                "cannot store a status event of {}: {error}",
                self.id
            ));
        }
    }

    fn record_end(&self) {
        let result = locked(&self.db).set_ended_at(&self.id, now_ms());
        if let Err(error) = result {
            warn(&format!("cannot store the end of {}: {error}", self.id));
        }
    }
}

/// Start the three threads of a session.
pub(crate) fn spawn_pumps(
    live: &Arc<Live>,
    status: Receiver<StatusChange>,
    output: Receiver<OutputChunk>,
    hooks_in: Receiver<Routed>,
    router: Arc<HookRouter>,
    learn_cli_session_id: bool,
) -> std::io::Result<()> {
    {
        let live = Arc::clone(live);
        thread::Builder::new()
            .name("app-hooks".into())
            .spawn(move || run_hooks(&live, hooks_in, learn_cli_session_id))?;
    }
    {
        let live = Arc::clone(live);
        thread::Builder::new()
            .name("app-status".into())
            .spawn(move || run_status(&live, status, &router))?;
    }
    {
        let live = Arc::clone(live);
        thread::Builder::new()
            .name("app-output".into())
            .spawn(move || run_output(&live, output))?;
    }
    Ok(())
}

fn run_hooks(live: &Live, from_router: Receiver<Routed>, mut learn_cli_session_id: bool) {
    for Routed { event, reply } in from_router {
        // Codex: the ID comes in the first hook event. It is stored before the event goes on.
        if learn_cli_session_id && let Some(id) = cli_session_id_from_event(&event) {
            live.store_cli_session_id(&id);
            learn_cli_session_id = false;
        }
        // A `Stop` with a reply: the Stop hook of the app may block it. This thread handles the
        // events of the session one by one, and it applies each one to the status machine before
        // it takes the next one. So no later event can pass this one, and the machine has all the
        // earlier events (a `UserPromptSubmit`) when the Stop hook reads its status. If the stop was
        // blocked, the machine hears it BEFORE it gets the `Stop` event, so the `Stop` keeps
        // `working` and the status never shows `idle` (spec 4.3). With no reply, or with no
        // block, the `reply` is dropped here, and the connection of the hook program closes with
        // no answer.
        let parsed = HookEvent::from_json(&event);
        let blocked = match &reply {
            Some(reply) if parsed.kind == HookKind::Stop => {
                live.run_on_reply(&event, reply, super::bus::STOP_REPLY_LIMIT)
            }
            _ => false,
        };
        if blocked {
            live.session.stop_blocked_by_app();
        }
        // The model that the CLI runs (W spec C.4): Claude has it in `SessionStart`, Codex in
        // each event. The view shows it in place of the model of the start.
        live.note_reported_model(&event);
        // In this thread, and not through a channel to a thread of the session: a later event
        // of this session must find the machine with this event applied.
        match reply {
            // The hook path of a working Claude (W spec A.4): the event first, so the machine is
            // `working`, then the waiting messages go into the turn as `additionalContext`.
            Some(reply) if parsed.kind == HookKind::PostToolUse => {
                live.session.on_hook(&event);
                live.run_on_reply(&event, &reply, super::bus::POST_TOOL_REPLY_LIMIT);
            }
            // A gate event (W spec A.5): `question` under the lock, then the answer after
            // `SETTLE`.
            reply => {
                live.session.on_hook_answered(&event, reply);
            }
        }
        // The view has the flags now (a draft cleared by a hook). The status thread sends the
        // status of the view.
        live.refresh();
    }
}

fn run_status(live: &Live, status: Receiver<StatusChange>, router: &HookRouter) {
    let _end = StatusEnd(live);
    let mut working = false;
    for change in status {
        if let Some(pause) = &live.before_status {
            pause(change.new);
        }
        live.record_status(change.new);
        if change.new == Status::Stopped {
            // Order matters. A `stopped` view must never be sent while the registry still
            // counts the session as live: the operator would click "resume" and be refused.
            // So `exited` is set before any view can say `stopped`.
            live.record_end();
            live.exited.store(true, Ordering::SeqCst);
            *locked(&live.reported) = Status::Stopped;
            router.unsubscribe(&live.id);
            live.refresh();
            live.run_on_status(Status::Stopped);
            // The process has ended. This frees the PTY handles and does not wait.
            live.release_process();
            live.run_after_turn();
            return;
        }
        if change.new == Status::Working {
            live.had_turn.store(true, Ordering::SeqCst);
            live.worked.store(true, Ordering::SeqCst);
            working = true;
        } else if change.new == Status::Idle && !live.has_first_message {
            // No first message, so no first turn is coming: this `idle` is the CLI that waits
            // for its first prompt (after `SessionStart`), and a message can be pasted now.
            live.worked.store(true, Ordering::SeqCst);
        }
        let old = std::mem::replace(&mut *locked(&live.reported), change.new);
        live.refresh();
        if change.new == Status::Question
            && old != Status::Question
            && let Some(hook) = &live.on_question
        {
            hook(live, old);
        }
        live.run_on_status(change.new);
        if matches!(change.new, Status::Idle | Status::Done) && working {
            working = false;
            live.run_after_turn();
        }
        live.status_handled();
    }
}

fn run_output(live: &Live, output: Receiver<OutputChunk>) {
    loop {
        match output.recv_timeout(OUTPUT_POLL) {
            Ok(chunk) => {
                live.deliver(&chunk.bytes);
                live.refresh();
            }
            Err(RecvTimeoutError::Timeout) => {
                // A hook can clear the draft flag (`UserPromptSubmit`) with no status change
                // (a queued message in `working`) and with no output. The session sends no
                // event for flags, so the Tower looks at the flags on each timeout.
                live.refresh();
                if live.exited() {
                    // Every chunk was sent before the status `stopped` (`Session::on_pty_event`
                    // runs in order), so what is in the queue now is all that is left.
                    while let Ok(chunk) = output.try_recv() {
                        live.deliver(&chunk.bytes);
                    }
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// The latest `limit` bytes of a log file, with the older file (`<path>.1`) before it.
/// A missing file is an empty log.
pub(crate) fn read_log_tail(path: &Path, limit: usize) -> Vec<u8> {
    let mut old_name = path.as_os_str().to_owned();
    old_name.push(".1");
    let mut bytes = tail_of(Path::new(&old_name), limit);
    bytes.extend(tail_of(path, limit));
    if bytes.len() > limit {
        bytes.drain(..bytes.len() - limit);
    }
    bytes
}

fn tail_of(path: &Path, limit: usize) -> Vec<u8> {
    let Ok(mut file) = fs::File::open(path) else {
        return Vec::new();
    };
    let length = file.metadata().map_or(0, |m| m.len());
    let start = length.saturating_sub(limit as u64);
    let mut bytes = Vec::new();
    if file.seek(SeekFrom::Start(start)).is_ok() {
        let _ = file.read_to_end(&mut bytes);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_message_means_no_block_and_ends_the_row() {
        let mut state = StopState {
            blocked_in_row: 3,
            last_given_id: 9,
        };
        assert_eq!(state.may_block(true, None), None);
        assert_eq!(state.blocked_in_row, 0);
    }

    #[test]
    fn a_new_message_may_block_with_stop_hook_active_or_not() {
        let mut state = StopState::default();
        assert_eq!(state.may_block(false, Some(4)), Some(4));
        state.blocked(4);
        // The turn goes on after the block, and the next `Stop` has `stop_hook_active`.
        assert_eq!(state.may_block(true, Some(7)), Some(7));
    }

    #[test]
    fn stop_hook_active_never_blocks_twice_for_the_same_message() {
        let mut state = StopState::default();
        assert_eq!(state.may_block(false, Some(4)), Some(4));
        state.blocked(4);
        // The message came back (for example a failed mark): it is not new.
        assert_eq!(state.may_block(true, Some(4)), None);
        assert_eq!(state.may_block(true, Some(3)), None);
        // With `stop_hook_active` false it is a new turn: the same rule does not apply.
        assert_eq!(state.may_block(false, Some(4)), Some(4));
    }

    #[test]
    fn at_most_five_blocks_in_a_row() {
        let mut state = StopState::default();
        for id in 1..=STOP_BLOCK_LIMIT as i64 {
            assert_eq!(state.may_block(id > 1, Some(id)), Some(id), "block {id}");
            state.blocked(id);
        }
        // The sixth stop in the row is not blocked, even with a new message.
        let sixth = STOP_BLOCK_LIMIT as i64 + 1;
        assert_eq!(state.may_block(true, Some(sixth)), None);
        // The row ended: a later turn can be blocked again.
        assert_eq!(state.may_block(false, Some(sixth)), Some(sixth));
    }
}
