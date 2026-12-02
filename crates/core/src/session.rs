//! One session: a PTY, the status machine, the draft flag and the paste gate (spec 4.3, 4.5).
//!
//! # The lock
//!
//! ONE mutex holds the PTY writer, the [`Machine`], the draft flag and the "message waiting"
//! flag. A hook event changes the machine inside the same mutex that a write holds. This is the
//! write lock of spec 4.5 rule 2: `paste` checks the status inside the lock and writes inside
//! the lock, so no hook event can change the status between the check and the write.
//!
//! # The prompt gate (W spec A.5)
//!
//! A hook event that comes before a dialog of the CLI (`PermissionRequest`, or `PreToolUse` of a
//! question tool, [`HookEvent::holds_gate`]) sets the [`GateMark`] of the session at once, in the
//! thread of the [`HookRouter`], OUTSIDE the mutex. A paste writes in parts of at most
//! [`PASTE_PART_BYTES`] and reads the mark before each part. When the mark is set, the paste
//! closes the bracketed paste, writes no `\r`, sets the draft flag and stops. Then the hook
//! event takes the mutex, sets `question`, and clears the mark. The app answers the hook (an
//! empty answer) only when [`SETTLE_MS`] passed since the last write of a paste
//! ([`Session::settle_left`]). A CLI that waits for that answer before it draws its dialog (Codex,
//! probe P8) has read the bytes of the paste into its input box before the dialog shows.
//!
//! The writes go through a writer thread, so that a part of a paste can have a time limit
//! ([`PASTE_PART_LIMIT`]). A part that is in the writer thread when the paste stops is written
//! when the CLI reads again. It has no `\r`: the final `\r` is a part of its own, always the last.
//!
//! # The clock
//!
//! The machine takes times as [`Millis`]. A [`Clock`] gives them: milliseconds since the clock
//! was made (a monotonic `Instant`). Every input is stamped with the clock, inside the lock, and
//! the stamps never go back. The PTY layer stamps its chunks with `at_ms`, the time since the
//! process started. `Session::start` reads the clock just BEFORE it spawns the process
//! (`pty_origin`), so a chunk is on the session clock at `pty_origin + at_ms`. This is a little
//! early (by the time that `spawn` takes), never late. The converted time is cut at "now" and at
//! the last stamp. Tests use [`Clock::manual`].
//!
//! # Threads (`Session::start`)
//!
//! - the PTY pump: PTY events to `on_pty_event`;
//! - the hook pump: hook JSON from a channel to `on_hook`;
//! - the timer: it waits on a condition variable until `Machine::next_deadline()` and then
//!   applies `Input::Tick`. It does not poll. It ends when the process has exited.

use crate::model::CliKind;
use crate::pty::{PtyError, PtyEvent, PtyProcess, PtyWriter, SpawnSpec, spawn};
use crate::status::{HookEvent, HookKind, Input, KeyKind, Machine, Millis, Status};
use serde_json::Value;
use std::collections::HashMap;
use std::io;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

pub const PASTE_START: &[u8] = b"\x1b[200~";
pub const PASTE_END: &[u8] = b"\x1b[201~";

/// The largest part of a paste (W spec A.5 step 5). The paste reads the gate mark before each
/// part.
pub const PASTE_PART_BYTES: usize = 4096;

/// A part of a paste that is not written in this time stops the paste (W spec A.5 step 5).
pub const PASTE_PART_LIMIT: Duration = Duration::from_secs(2);

/// How often a paste looks at the gate mark while a part waits in the writer thread.
const GATE_POLL: Duration = Duration::from_millis(10);

/// The time that a CLI takes to read the bytes of a paste into its input box: probe P8 step 3
/// for Codex 0.171.0 (the largest time 42.7 ms, times 3). The answer to a gate hook waits until
/// this time passed since the last write of a paste (W spec A.5 step 3). The same value is used
/// for each CLI: only Codex gets a paste in `working`, and for the others the wait is harmless.
pub const SETTLE_MS: u64 = 128;

/// The CLIs that passed probe P8 (W spec A.7, DECISION A4): only they get a paste in
/// `working`. Claude failed P8, and OpenCode is not probed.
pub fn pastes_in_working(cli: CliKind) -> bool {
    cli == CliKind::Codex
}

/// How the text of a stopped paste left the input box (T-110 item 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputBoxEnd {
    /// `UserPromptSubmit`: the operator sent the text, so the message reached the agent.
    Sent,
    /// The operator cleared the mark or emptied the box: the message did not reach the agent.
    Dropped,
}

/// The shortest wait of the timer after a tick that did not remove its own deadline. It stops a
/// busy loop if a rule ever keeps a deadline in the past.
const TIMER_FLOOR: Duration = Duration::from_millis(50);

// ---------------------------------------------------------------------------------------------
// Clock
// ---------------------------------------------------------------------------------------------

/// The source of [`Millis`]. Cloning shares the clock.
#[derive(Debug, Clone)]
pub enum Clock {
    /// Milliseconds since this instant (monotonic).
    Real(Instant),
    /// A clock that the test moves by hand.
    Manual(Arc<AtomicU64>),
}

impl Clock {
    pub fn real() -> Clock {
        Clock::Real(Instant::now())
    }

    pub fn manual() -> Clock {
        Clock::Manual(Arc::new(AtomicU64::new(0)))
    }

    pub fn now(&self) -> Millis {
        match self {
            Clock::Real(origin) => Millis(origin.elapsed().as_millis() as u64),
            Clock::Manual(ms) => Millis(ms.load(Ordering::SeqCst)),
        }
    }

    /// Move a manual clock. Does nothing for a real clock.
    pub fn advance(&self, ms: u64) {
        if let Clock::Manual(now) = self {
            now.fetch_add(ms, Ordering::SeqCst);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Key classifier (spec 4.5 rule 4)
// ---------------------------------------------------------------------------------------------

/// What the session learns from one chunk of operator input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyClass {
    /// The chunk sets the draft flag.
    pub sets_draft: bool,
    /// The chunk is one Ctrl+C (`\x03` and nothing else) in `idle` or `done`. Ctrl+C at the
    /// idle prompt empties the input box of Claude Code, Codex and OpenCode (probe
    /// `probes/logs/t38-draft-keys.md`). The session clears the flag only if the draft is
    /// "typed only" (see `State::draft_typed`).
    pub clears_draft: bool,
    /// Each key of the chunk is text, a paste, a key that only edits the text at the cursor
    /// (see [`edits_text_only`], [`csi_is_neutral`]) or an answer of the terminal, and `status`
    /// is `idle`, `done` or `working`. An empty chunk is `true`.
    pub edit_only: bool,
    /// The key that the machine gets. `None` for an empty chunk.
    pub key: Option<KeyKind>,
}

/// Classify a chunk of operator input (what xterm.js sends in one `onData`).
///
/// - A bracketed paste (`ESC[200~ ... ESC[201~`) and printable text (also multi-byte UTF-8 and
///   digits) set the draft flag when `status` is `idle`, `done` or `working`.
/// - They do not set it in `question` or `starting` (answers to a dialog), nor in `stopped`.
/// - Keys that can put text into the input box of a CLI with no printable byte from the operator
///   also set it. See [`puts_text_in_box`] for the list and the reason for each key. A wrong
///   flag only delays a paste (the operator can clear it); a missing flag merges text.
/// - Other escape sequences (arrows and so on), other Alt keys, other control keys, backspace,
///   Enter (`\r`), Ctrl-C (`\x03`) and a lone ESC never set it.
/// - Answers of the terminal never set it: an OSC, DCS, APC, PM or SOS string (`ESC ]`,
///   `ESC P`, `ESC _`, `ESC ^`, `ESC X` up to BEL or `ESC \`), and an X10 mouse report
///   (`ESC [ M` and 3 bytes). Their bodies are not text (T-38).
/// - `key`: a lone `\x1b` is `Esc`, `\x03` is `CtrlC`, `\r` is `Enter`, an ASCII digit is `Digit`.
///   Anything else is `Other`. If a chunk has several keys, the first one that is not `Other`
///   wins. A bracketed paste is text, so it is `Other` whatever it contains.
/// - `clears_draft` and `edit_only`: see [`KeyClass`].
pub fn classify(bytes: &[u8], status: Status) -> KeyClass {
    let mut printable = false;
    let mut edit_only = true;
    let mut key: Option<KeyKind> = None;
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let (kind, is_text, is_edit, length) = scan_key(rest);
        printable |= is_text;
        edit_only &= is_edit;
        key = match key {
            None => Some(kind),
            Some(KeyKind::Other) if kind != KeyKind::Other => Some(kind),
            keep => keep,
        };
        at += length.max(1);
    }
    let takes_draft = matches!(status, Status::Idle | Status::Done | Status::Working);
    KeyClass {
        sets_draft: printable && takes_draft,
        clears_draft: bytes == b"\x03" && matches!(status, Status::Idle | Status::Done),
        edit_only: edit_only && takes_draft,
        key,
    }
}

/// Read the key at the start of `rest` (never empty): (kind, the key is text, the key only
/// edits text or is an answer of the terminal, length in bytes).
fn scan_key(rest: &[u8]) -> (KeyKind, bool, bool, usize) {
    match rest[0] {
        0x1b => {
            if rest.starts_with(PASTE_START) {
                let body = &rest[PASTE_START.len()..];
                let length = match find(body, PASTE_END) {
                    Some(end) => PASTE_START.len() + end + PASTE_END.len(),
                    // The end of the paste is in a later chunk.
                    None => rest.len(),
                };
                (KeyKind::Other, true, true, length)
            } else {
                match rest.get(1) {
                    None => (KeyKind::Esc, false, false, 1),
                    Some(b'[') if rest.get(2) == Some(&b'M') => {
                        // X10 mouse report: `ESC [ M` and 3 raw bytes (button, x, y).
                        let length = rest.len().min(6);
                        let neutral = length == 6 && mouse_is_neutral(rest[3].wrapping_sub(32));
                        (KeyKind::Other, false, neutral, length)
                    }
                    Some(b'[') => {
                        let length = csi_length(rest);
                        let sequence = &rest[..length];
                        // Up arrow: it recalls an old prompt into the box (history).
                        let up = sequence == b"\x1b[A";
                        (KeyKind::Other, up, csi_is_neutral(sequence), length)
                    }
                    Some(b'O') => {
                        let length = rest.len().min(3);
                        let sequence = &rest[..length];
                        // Up arrow in application cursor mode: the same as `ESC [ A`.
                        let up = sequence == b"\x1bOA";
                        let cursor =
                            matches!(sequence, b"\x1bOC" | b"\x1bOD" | b"\x1bOH" | b"\x1bOF");
                        (KeyKind::Other, up, cursor, length)
                    }
                    // A control string (an answer of the terminal), up to BEL or ST.
                    Some(b']' | b'P' | b'_' | b'^' | b'X') => match string_length(rest) {
                        Some(length) => (KeyKind::Other, false, true, length),
                        // No end in this chunk: not text, and not neutral.
                        None => (KeyKind::Other, false, false, rest.len()),
                    },
                    // ESC ESC: the first one is a lone ESC.
                    Some(0x1b) => (KeyKind::Esc, false, false, 1),
                    // Alt + a key.
                    Some(&alt) => (
                        KeyKind::Other,
                        alt_puts_text_in_box(alt),
                        alt_edits_text_only(alt),
                        2,
                    ),
                }
            }
        }
        0x03 => (KeyKind::CtrlC, false, false, 1),
        b'\r' => (KeyKind::Enter, false, false, 1),
        b'0'..=b'9' => (KeyKind::Digit, true, true, 1),
        0x00..=0x1f | 0x7f => (
            KeyKind::Other,
            puts_text_in_box(rest[0]),
            edits_text_only(rest[0]),
            1,
        ),
        _ => (KeyKind::Other, true, true, 1),
    }
}

/// A control byte that only moves the cursor or deletes text in the box. After such a key the
/// box still holds only text that the operator typed, so a Ctrl+C can still empty it.
/// Ctrl+A, B, E, F (cursor), Ctrl+H and 0x7f (backspace), Ctrl+K, U, W (delete).
/// Not in the list (when in doubt, a key is not neutral): Ctrl+D (on an empty box it is the
/// first press of "exit"), Ctrl+J (a new line; a CLI can read it as Enter), Tab, and all keys of
/// [`puts_text_in_box`].
fn edits_text_only(byte: u8) -> bool {
    matches!(
        byte,
        0x01 | 0x02 | 0x05 | 0x06 | 0x08 | 0x0b | 0x15 | 0x17 | 0x7f
    )
}

/// `ESC` + a byte (an Alt key) that only moves or deletes: Alt+b, Alt+f (word), Alt+d,
/// Alt+Backspace (delete a word).
fn alt_edits_text_only(byte: u8) -> bool {
    matches!(byte, b'b' | b'f' | b'd' | 0x7f | 0x08)
}

/// A CSI sequence that does not change what is in the box: the cursor keys Left, Right, Home,
/// End (also with modifiers), Delete (`ESC[3~`), and the answers of the terminal: focus in and
/// out (`I`, `O`), cursor position (`R`), device attributes (`c`), status (`n`), mode report
/// (`y`), and an SGR mouse report of a move or the wheel. Up and Down recall history, so they
/// are not neutral. A click (SGR mouse, buttons 0 to 2) is not neutral: it can act on the UI.
fn csi_is_neutral(sequence: &[u8]) -> bool {
    if sequence == b"\x1b[3~" {
        return true;
    }
    let Some(&last) = sequence.last() else {
        return false;
    };
    if sequence.len() < 3 || !(0x40..=0x7e).contains(&last) {
        // An unfinished sequence.
        return false;
    }
    if sequence.get(2) == Some(&b'<') && matches!(last, b'M' | b'm') {
        let button = sequence[3..sequence.len() - 1]
            .split(|byte| *byte == b';')
            .next()
            .and_then(|field| std::str::from_utf8(field).ok())
            .and_then(|field| field.parse::<u32>().ok());
        return button.is_some_and(|button| mouse_is_neutral(button.min(255) as u8));
    }
    matches!(
        last,
        b'C' | b'D' | b'H' | b'F' | b'I' | b'O' | b'R' | b'c' | b'n' | b'y'
    )
}

/// A mouse button code (xterm): bit 32 is a move, bit 64 is the wheel. Clicks are not neutral.
fn mouse_is_neutral(button: u8) -> bool {
    button & (32 | 64) != 0
}

/// The length of a control string at the start of `rest` (`ESC ]`, `ESC P` and so on), up to
/// and with its end: BEL (`\x07`) or ST (`ESC \`). `None` if the end is not in the chunk.
fn string_length(rest: &[u8]) -> Option<usize> {
    let mut index = 2;
    while index < rest.len() {
        match rest[index] {
            0x07 => return Some(index + 1),
            0x1b if rest.get(index + 1) == Some(&b'\\') => return Some(index + 2),
            _ => index += 1,
        }
    }
    None
}

/// A single control byte that can put text into the input box of a CLI, with no printable byte
/// from the operator. Each one sets the draft flag, because a paste after it would merge with
/// that text (D1: Ctrl+V and 500 pasted lines merged with an injected message). The list is
/// for Claude Code and Codex. When in doubt, the flag is set.
///
/// | Byte | Key | Why it sets the flag |
/// |---|---|---|
/// | 0x16 | Ctrl+V | The CLI reads the X clipboard itself and puts the text (or an image) in the box. |
/// | 0x19 | Ctrl+Y | Yank: puts the last killed text back in the box. |
/// | 0x12 | Ctrl+R | History search: it ends with an old prompt in the box. |
/// | 0x10 | Ctrl+P | Same as Up: history recall puts an old prompt in the box. |
/// | 0x09 | Tab | Completion (file path, slash command) or accept of a suggestion writes text. |
/// | 0x07 | Ctrl+G | Opens the external editor; its text comes back into the box. |
/// | 0x13 | Ctrl+S | Stash: restores a stashed prompt into the box (Claude Code). |
/// | 0x0a | Ctrl+J | Inserts a new line in the box (also what Shift+Enter can send). |
/// | 0x18 | Ctrl+X | Start of the chord Ctrl+X Ctrl+E (edit in the editor); we do not track chords. |
///
/// These do NOT set it (they move the cursor, delete text, or act on the screen): Ctrl+A, B, E,
/// F (cursor), Ctrl+D (delete or exit), Ctrl+H and 0x7f (backspace), Ctrl+K, U, W (delete),
/// Ctrl+L (redraw), Ctrl+N (history forward, only after Up, which set the flag already),
/// Ctrl+O, Ctrl+T, Ctrl+Z, Ctrl+C (cancel), Enter, and the rest of the control bytes.
fn puts_text_in_box(byte: u8) -> bool {
    matches!(
        byte,
        0x16 | 0x19 | 0x12 | 0x10 | 0x09 | 0x07 | 0x13 | 0x0a | 0x18
    )
}

/// `ESC` + a byte (an Alt key) that puts text in the box.
/// `y`: yank-pop, the Alt form of Ctrl+Y. `v`: paste from the clipboard (image or text) in
/// some CLIs. `\r`: Alt+Enter inserts a new line.
fn alt_puts_text_in_box(byte: u8) -> bool {
    matches!(byte, b'y' | b'Y' | b'v' | b'V' | b'\r')
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// The length of the CSI sequence at the start of `rest` (`ESC [ params final`). An unfinished
/// sequence takes the rest of the chunk.
fn csi_length(rest: &[u8]) -> usize {
    for (index, byte) in rest.iter().enumerate().skip(2) {
        if (0x40..=0x7e).contains(byte) {
            return index + 1;
        }
    }
    rest.len()
}

/// Remove every ESC byte and C1 control character from a message, so that it cannot contain
/// `ESC[201~` (or anything that forms it after a removal) and end the paste early.
pub fn sanitize_paste(text: &str) -> String {
    text.chars()
        .filter(|c| *c != '\x1b' && !('\u{80}'..='\u{9f}').contains(c))
        .collect()
}

/// The most groups of keys that the "draft on" log line shows.
const DRAFT_LOG_GROUPS: usize = 8;

/// The log line when the draft flag goes from off to on (T-38). It shows the session, the
/// status, the class of each key of the chunk and the length of the chunk. It NEVER shows a byte
/// of typed or pasted text (review T-56: a pasted token must not go to a log): text is `text`, a
/// paste is `paste`. Equal neighbours are grouped (`text x5`).
fn draft_on_line(session_id: &str, status: Status, bytes: &[u8]) -> String {
    let mut groups: Vec<(&'static str, usize)> = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let length = scan_key(&bytes[at..]).3.max(1);
        let label = key_label(&bytes[at..at + length]);
        match groups.last_mut() {
            Some((last, count)) if *last == label => *count += 1,
            _ => groups.push((label, 1)),
        }
        at += length;
    }
    let mut shown: Vec<String> = groups
        .iter()
        .take(DRAFT_LOG_GROUPS)
        .map(|(label, count)| match count {
            1 => (*label).to_string(),
            _ => format!("{label} x{count}"),
        })
        .collect();
    if groups.len() > DRAFT_LOG_GROUPS {
        shown.push("...".to_string());
    }
    format!(
        "agent-tower: draft on: session {session_id}, status {}, keys [{}], {} bytes",
        status.as_str(),
        shown.join(", "),
        bytes.len()
    )
}

/// The class of one key (one `scan_key` unit) for the log line. A fixed name, so that no byte
/// of the input can go to the log.
fn key_label(key: &[u8]) -> &'static str {
    const CTRL: [&str; 32] = [
        "ctrl+@", "ctrl+A", "ctrl+B", "ctrl+C", "ctrl+D", "ctrl+E", "ctrl+F", "ctrl+G", "ctrl+H",
        "tab", "ctrl+J", "ctrl+K", "ctrl+L", "enter", "ctrl+N", "ctrl+O", "ctrl+P", "ctrl+Q",
        "ctrl+R", "ctrl+S", "ctrl+T", "ctrl+U", "ctrl+V", "ctrl+W", "ctrl+X", "ctrl+Y", "ctrl+Z",
        "esc", "ctrl+\\", "ctrl+]", "ctrl+^", "ctrl+_",
    ];
    if key.starts_with(PASTE_START) {
        return "paste";
    }
    match key {
        [] => "empty",
        [0x7f] => "backspace",
        [byte @ 0x00..=0x1f] => CTRL[usize::from(*byte)],
        [0x1b, b'[', b'M', ..] | [0x1b, b'[', b'<', ..] => "mouse",
        [0x1b, b'[' | b'O', ..] => match &key[2..] {
            b"A" => "up",
            b"B" => "down",
            b"C" => "right",
            b"D" => "left",
            b"H" => "home",
            b"F" => "end",
            b"Z" => "shift+tab",
            b"I" => "focus-in",
            b"O" => "focus-out",
            b"3~" => "delete",
            _ => "escape-sequence",
        },
        [0x1b, b']', ..] => "osc",
        [0x1b, b'P', ..] => "dcs",
        [0x1b, b'_' | b'^' | b'X', ..] => "control-string",
        [0x1b, alt] if alt_puts_text_in_box(*alt) => "alt-text-key",
        [0x1b, alt] if alt_edits_text_only(*alt) => "alt-edit-key",
        [0x1b, _] => "alt-key",
        _ => "text",
    }
}

// ---------------------------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------------------------

/// Why a paste was refused. In each case nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PasteRefused {
    /// The status does not permit a paste (spec 4.5 rule 1 and the table).
    #[error("the status is {}", .0.as_str())]
    Status(Status),
    /// The operator has a draft in the prompt (rule 4).
    #[error("the operator has a draft")]
    Draft,
    /// The status is `idle` or `done`, but the machine says no: a tool event came after the last
    /// turn end (rule 3), or a Codex session has had no prompt.
    #[error("the status machine does not allow a paste")]
    NotAllowedByMachine,
    /// There is no live process.
    #[error("the session has stopped")]
    Stopped,
    /// A gate hook came (W spec A.5): a dialog of the CLI is about to show.
    #[error("a prompt of the CLI is about to show")]
    Gate,
    /// The paste stopped in the middle: a gate hook came, or a part was not written in time. The
    /// text that went in is in the input box, with no Enter, and the draft flag is set.
    #[error("the paste stopped; its text is in the input box and was not sent")]
    Interrupted,
    /// The write failed.
    #[error("the write failed: {0:?}")]
    Write(io::ErrorKind),
}

/// A status change, as the subscriber gets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusChange {
    pub old: Status,
    pub new: Status,
    /// On the clock of the session.
    pub at: Millis,
}

/// Output of the process, for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputChunk {
    pub bytes: Vec<u8>,
    /// On the clock of the session.
    pub at: Millis,
}

/// The channels of a session. Drop a receiver if you do not need it.
pub struct SessionStreams {
    pub status: Receiver<StatusChange>,
    pub output: Receiver<OutputChunk>,
}

/// The gate mark of a session (W spec A.5 step 5): a hook event that comes before a dialog was
/// received, and its handling has not taken the session mutex yet. It is outside the mutex, so a
/// paste that holds the mutex sees it. Clones share the mark.
#[derive(Debug, Clone, Default)]
pub struct GateMark(Arc<AtomicBool>);

impl GateMark {
    pub fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn clear(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// The PTY writer in a thread of its own. A write waits for the end of the write in that thread.
/// A part of a paste waits with a time limit and looks at the gate mark while it waits.
struct WriterThread {
    jobs: Sender<WriteJob>,
    /// See `PtyWriter::ready_probe`.
    probe: Option<crate::pty::WriteProbe>,
}

struct WriteJob {
    bytes: Vec<u8>,
    done: Sender<io::Result<()>>,
}

impl WriterThread {
    fn start(mut writer: Box<dyn PtyWriter + Send>) -> WriterThread {
        let probe = writer.ready_probe();
        let (jobs, queue) = mpsc::channel::<WriteJob>();
        // If the thread cannot start, `queue` is dropped and each write gives `BrokenPipe`.
        let _ = thread::Builder::new()
            .name("session-writer".into())
            .spawn(move || {
                for job in queue {
                    let _ = job.done.send(writer.write_all(&job.bytes));
                }
            });
        WriterThread { jobs, probe }
    }

    /// A write of one byte goes in now, with no wait. `true` when the writer cannot tell.
    fn ready_now(&self) -> bool {
        self.probe.as_ref().is_none_or(|probe| probe())
    }

    /// Give bytes to the writer thread. The receiver gets the result of the write.
    fn queue(&self, bytes: Vec<u8>) -> Receiver<io::Result<()>> {
        let (done, result) = mpsc::channel();
        if let Err(mpsc::SendError(job)) = self.jobs.send(WriteJob { bytes, done }) {
            let _ = job.done.send(Err(io::ErrorKind::BrokenPipe.into()));
        }
        result
    }

    /// Write and wait for the end of the write.
    fn write(&self, bytes: &[u8]) -> io::Result<()> {
        self.queue(bytes.to_vec())
            .recv()
            .unwrap_or_else(|_| Err(io::ErrorKind::BrokenPipe.into()))
    }
}

/// How a part of a paste ended.
enum PartEnd {
    Written,
    /// The gate mark came, or the time limit passed. The part may still be written later.
    Stopped,
    Failed(io::Error),
}

struct State {
    writer: Option<WriterThread>,
    machine: Machine,
    /// The operator has text in the input box of the CLI (spec 4.5 rule 4).
    ///
    /// RULE: this flag ends in three ways ONLY. A `UserPromptSubmit` hook clears it (`on_hook`),
    /// the operator clears it by hand (`clear_draft`), or the operator presses Ctrl+C in `idle`
    /// or `done` while `draft_typed` is set (`operator_input`, T-38). It is NOT cleared by a
    /// timer, and an Enter from the operator does not clear it. Reason (defect N1): after
    /// `/help` + Enter the CLI fires no `UserPromptSubmit`, but its dialog is still open, and
    /// Ctrl+C does not close it (probe `probes/logs/t38-draft-keys.md`). If the flag ended
    /// then, a paste would be accepted: the message is lost in the dialog, and the `\r` of the
    /// paste can select an option of a picker (`/model`, `/resume`, `/permissions`). A flag
    /// that stays too long only delays a paste, and the operator can clear it. Do not add an
    /// automatic clear.
    draft: bool,
    /// The draft is "typed only": since the flag went on, each chunk of the operator was text,
    /// a paste, a key that only edits the text, or an answer of the terminal
    /// (`KeyClass::edit_only`), and no chunk came in `question`, `starting` or `stopped`. Then
    /// the box holds only typed text and no dialog is open, so Ctrl+C empties it. Any other
    /// chunk (Enter, Esc, Up, Tab, Ctrl+R, a click and so on) ends it until the flag goes on
    /// again.
    draft_typed: bool,
    message_waiting: bool,
    /// A paste that the prompt gate stopped left its text in the input box, not sent (W spec A.5
    /// step 5). It ends with the draft flag.
    message_in_input_box: bool,
    /// How the last `message_in_input_box` ended (T-110 item 7). See [`InputBoxEnd`].
    input_box_end: Option<InputBoxEnd>,
    /// A paste may go out in `working` (W spec A.4): the CLI passed probe P8 and the setting
    /// `codex_paste_in_working` is on. `Session::new` gives `pastes_in_working(cli)`; the app
    /// sets the setting with `set_paste_in_working`.
    paste_in_working: bool,
    /// The time of the last write of a paste (a part, or the end of a stopped paste). See
    /// `Session::settle_left`.
    last_paste_at: Option<Millis>,
    /// `ProcessExit` was applied. The writer is gone.
    exited: bool,
    last_time: Millis,
    pty_origin: Millis,
    status_tx: Sender<StatusChange>,
    /// How many status changes went to `status_tx`. See `Session::status_changes`.
    status_sent: u64,
    output_tx: Sender<OutputChunk>,
}

struct Inner {
    id: String,
    state: Mutex<State>,
    /// Wakes the timer when the next deadline may have changed, and at the end.
    changed: Condvar,
    clock: Clock,
    /// See the module text, "The prompt gate".
    gate: GateMark,
    /// Test only: runs in `paste`, inside the lock, after the checks and before the write.
    #[cfg(test)]
    pause: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Test only: runs in `on_hook`, inside the lock, before the event is applied.
    #[cfg(test)]
    hook_pause: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

/// One session. Cloning gives another handle to the same session.
#[derive(Clone)]
pub struct Session {
    inner: Arc<Inner>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Session {
    /// A session over a writer. It has no process of its own: `on_pty_event` and `tick` are
    /// called by the caller (`Session::start` does this with threads).
    pub fn new(
        cli: CliKind,
        id: impl Into<String>,
        writer: Box<dyn PtyWriter + Send>,
        clock: Clock,
    ) -> (Session, SessionStreams) {
        let (status_tx, status) = mpsc::channel();
        let (output_tx, output) = mpsc::channel();
        let now = clock.now();
        let state = State {
            writer: Some(WriterThread::start(writer)),
            machine: Machine::new(cli, now),
            draft: false,
            draft_typed: false,
            message_waiting: false,
            message_in_input_box: false,
            input_box_end: None,
            paste_in_working: pastes_in_working(cli),
            last_paste_at: None,
            exited: false,
            last_time: now,
            pty_origin: now,
            status_tx,
            status_sent: 0,
            output_tx,
        };
        let inner = Inner {
            id: id.into(),
            state: Mutex::new(state),
            changed: Condvar::new(),
            clock,
            gate: GateMark::default(),
            #[cfg(test)]
            pause: Mutex::new(None),
            #[cfg(test)]
            hook_pause: Mutex::new(None),
        };
        (
            Session {
                inner: Arc::new(inner),
            },
            SessionStreams { status, output },
        )
    }

    pub fn id(&self) -> &str {
        &self.inner.id
    }

    pub fn status(&self) -> Status {
        locked(&self.inner.state).machine.status()
    }

    /// How many status changes this session has sent to its status channel. The count and the
    /// send are in one critical section. The reader of the channel compares this with the number
    /// of changes that it handled, to know that it is not behind (`Live::wait_for_status`).
    pub fn status_changes(&self) -> u64 {
        locked(&self.inner.state).status_sent
    }

    pub fn cli(&self) -> CliKind {
        locked(&self.inner.state).machine.cli()
    }

    /// The status `idle` or `done` came from a queued-mark quiet watch: no paste, and the Stop
    /// hook of the app may deliver as in `working` (T-76, see `Machine::quiet_turn_end`).
    pub fn quiet_turn_end(&self) -> bool {
        locked(&self.inner.state).machine.quiet_turn_end()
    }

    /// A turn of the CLI may run now: the status is `working`, or it is the `idle` or `done` of a
    /// queued-mark quiet watch (T-76). One read under the lock. The Stop hook of the app delivers
    /// only then.
    pub fn turn_may_run(&self) -> bool {
        let state = locked(&self.inner.state);
        state.machine.status() == Status::Working || state.machine.quiet_turn_end()
    }

    /// The draft flag (spec 4.5 rule 4).
    pub fn draft(&self) -> bool {
        locked(&self.inner.state).draft
    }

    /// The operator clears the marks by hand (the click on the mark of the tab). This clears the
    /// draft flag AND the "message waiting" flag (D5). With `UserPromptSubmit`, it is the only
    /// way that the draft flag ends (see the rule at `State::draft`).
    pub fn clear_draft(&self) {
        let mut state = locked(&self.inner.state);
        state.draft = false;
        state.message_waiting = false;
        if state.message_in_input_box {
            state.input_box_end = Some(InputBoxEnd::Dropped);
        }
        state.message_in_input_box = false;
    }

    /// How the text of the last stopped paste left the input box, one time: the next call gives
    /// `None`. `None` also while the text is still there (`message_in_input_box`).
    pub fn take_input_box_end(&self) -> Option<InputBoxEnd> {
        locked(&self.inner.state).input_box_end.take()
    }

    /// The setting `codex_paste_in_working` (T-110 item 2c). It counts only for a CLI that
    /// passed probe P8 (`pastes_in_working`).
    pub fn set_paste_in_working(&self, on: bool) {
        let mut state = locked(&self.inner.state);
        state.paste_in_working = on && pastes_in_working(state.machine.cli());
    }

    /// A paste may go out in `working` for this session (see `set_paste_in_working`).
    pub fn pastes_in_working(&self) -> bool {
        locked(&self.inner.state).paste_in_working
    }

    /// A paste that the prompt gate stopped is in the input box, not sent (W spec A.5 step 5).
    /// The tab shows "A message is in the input box; it was not sent."
    pub fn message_in_input_box(&self) -> bool {
        let state = locked(&self.inner.state);
        state.message_in_input_box && state.draft
    }

    /// A paste was refused (or failed), and no later paste has worked.
    pub fn message_waiting(&self) -> bool {
        locked(&self.inner.state).message_waiting
    }

    /// For the caller that delivered the waiting messages by another path.
    pub fn clear_message_waiting(&self) {
        locked(&self.inner.state).message_waiting = false;
    }

    /// For the caller that holds a message back with no paste attempt (the first-turn guard of
    /// the app). A paste that works, or `clear_message_waiting`, ends the mark.
    pub fn set_message_waiting(&self) {
        locked(&self.inner.state).message_waiting = true;
    }

    /// The time at which the machine needs a tick, if any.
    pub fn next_deadline(&self) -> Option<Millis> {
        locked(&self.inner.state).machine.next_deadline()
    }

    /// Set the time zero of the PTY layer on the clock of the session (see the module text).
    pub fn set_pty_origin(&self, origin: Millis) {
        locked(&self.inner.state).pty_origin = origin;
    }

    /// A hook event (the JSON of the CLI, as `tower-hook` sent it). `UserPromptSubmit` clears
    /// the draft flag. A gate event (`HookEvent::holds_gate`) clears the gate mark after it is
    /// applied: the status is then `question`, which a paste reads inside the lock. Returns the
    /// new status if it changed.
    pub fn on_hook(&self, event: &Value) -> Option<Status> {
        let event = HookEvent::from_json(event);
        let clears_draft = event.kind == HookKind::UserPromptSubmit;
        let gate = event.holds_gate();
        let mut state = locked(&self.inner.state);
        #[cfg(test)]
        self.inner.hook_pause_point();
        if clears_draft {
            state.draft = false;
            if state.message_in_input_box {
                // The operator sent the text of the stopped paste: the message reached the agent.
                state.input_box_end = Some(InputBoxEnd::Sent);
            }
            state.message_in_input_box = false;
        }
        let now = self.inner.stamp(&mut state, None);
        let changed = self.inner.apply(&mut state, Input::Hook(event), now);
        if gate {
            self.inner.gate.clear();
        }
        changed
    }

    /// Apply a hook event, then answer its sender (W spec A.5 steps 2 and 3). For a gate event
    /// the status is `question` under the lock first. Then the answer, which has no decision (the
    /// connection closes), waits until [`SETTLE_MS`] passed since the last write of a paste. So a
    /// CLI that waits for the answer before it draws its dialog has read the paste into its input
    /// box first. Any other reply closes at once. The CLI runs one hook at a time, so the wait
    /// holds no other event of this session.
    pub fn on_hook_answered(
        &self,
        event: &Value,
        reply: Option<crate::hookrx::HookReply>,
    ) -> Option<Status> {
        let gate = HookEvent::from_json(event).holds_gate();
        let changed = self.on_hook(event);
        if gate {
            thread::sleep(self.settle_left());
        }
        drop(reply);
        changed
    }

    /// The gate mark of this session. The [`HookRouter`] sets it (`HookRouter::set_gate`).
    pub fn gate_mark(&self) -> GateMark {
        self.inner.gate.clone()
    }

    /// The time that the answer to a gate hook must still wait: [`SETTLE_MS`] after the last
    /// write of a paste, or zero (W spec A.5 step 3).
    pub fn settle_left(&self) -> Duration {
        let mut state = locked(&self.inner.state);
        let now = self.inner.stamp(&mut state, None);
        let left = state
            .last_paste_at
            .map_or(0, |at| SETTLE_MS.saturating_sub(now.since(at)));
        Duration::from_millis(left)
    }

    /// An event of the PTY layer. Output goes to the machine and to the output channel. `Exit`
    /// gives `ProcessExit`, and then the writer is dropped: the child has ended, so the
    /// writer's last bytes (a newline and EOF) reach nobody.
    pub fn on_pty_event(&self, event: PtyEvent) {
        let mut state = locked(&self.inner.state);
        match event {
            PtyEvent::Output { bytes, at_ms } => {
                let converted = state.pty_origin.plus(at_ms);
                let now = self.inner.stamp(&mut state, Some(converted));
                self.inner.apply(&mut state, Input::PtyOutput, now);
                let _ = state.output_tx.send(OutputChunk { bytes, at: now });
            }
            PtyEvent::Exit(_) => {
                let now = self.inner.stamp(&mut state, None);
                self.inner.apply(&mut state, Input::ProcessExit, now);
                state.exited = true;
                state.writer = None;
                self.inner.changed.notify_all();
            }
        }
    }

    /// The agent set its task to `review` or `done`. The next turn end gives `done`.
    pub fn mark_task_done(&self) {
        let mut state = locked(&self.inner.state);
        let now = self.inner.stamp(&mut state, None);
        self.inner.apply(&mut state, Input::TaskMarkedDone, now);
    }

    /// The Stop hook of the app returned `block`. Call this BEFORE the machine gets that `Stop`
    /// (spec 4.3, M2).
    pub fn stop_blocked_by_app(&self) {
        let mut state = locked(&self.inner.state);
        let now = self.inner.stamp(&mut state, None);
        self.inner.apply(&mut state, Input::StopBlockedByApp, now);
    }

    /// Apply a tick: time passed. Returns the new status if it changed.
    pub fn tick(&self) -> Option<Status> {
        let mut state = locked(&self.inner.state);
        let now = self.inner.stamp(&mut state, None);
        self.inner.apply(&mut state, Input::Tick, now)
    }

    /// Input of the operator. It always goes through, in every status (rule 5). The session
    /// classifies it: it can set the draft flag (rule 4) and it feeds the machine (`Esc`,
    /// `CtrlC`, `Enter` and digits matter for the quiet rule). After the process ended, this
    /// changes nothing and returns `BrokenPipe`.
    pub fn operator_input(&self, bytes: &[u8]) -> io::Result<()> {
        let mut state = locked(&self.inner.state);
        if state.exited {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let status = state.machine.status();
        let class = classify(bytes, status);
        let mut draft_on = false;
        if class.clears_draft && state.draft && state.draft_typed {
            // Ctrl+C at the prompt emptied a box of typed text (T-38).
            state.draft = false;
            state.draft_typed = false;
            if state.message_in_input_box {
                state.input_box_end = Some(InputBoxEnd::Dropped);
            }
            state.message_in_input_box = false;
        } else if class.sets_draft {
            draft_on = !state.draft;
            state.draft_typed = class.edit_only && (draft_on || state.draft_typed);
            state.draft = true;
        } else if !class.edit_only {
            state.draft_typed = false;
        }
        if let Some(key) = class.key {
            let now = self.inner.stamp(&mut state, None);
            self.inner.apply(&mut state, Input::OperatorKey(key), now);
        }
        let written = match state.writer.as_ref() {
            // The write happens inside the lock (spec 4.5 rule 2).
            Some(writer) => writer.write(bytes),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        };
        drop(state);
        if draft_on {
            // Diagnostic (T-38): the next false "draft" mark shows the chunk that set it.
            eprintln!("{}", draft_on_line(&self.inner.id, status, bytes));
        }
        written
    }

    /// Paste a message: `ESC[200~ text ESC[201~`, then `\r` (spec 4.5, W spec A.4 and A.5).
    ///
    /// The checks and the writes are inside the lock. A paste goes out in `idle` and `done` (when
    /// the machine agrees), and in `working` for a CLI that passed probe P8
    /// ([`pastes_in_working`]) when the setting is on (`set_paste_in_working`). It never goes out
    /// in `question`, `starting` or `stopped`, while a dialog of the CLI can be open
    /// (`Machine::dialog_may_be_open`, also in `working`), with a draft, or while the gate mark
    /// is set.
    ///
    /// The bytes go in parts of at most [`PASTE_PART_BYTES`], and the `\r` is the last part,
    /// alone. The `\r` goes only when the PTY takes it now (`PtyWriter::ready_probe`), else the
    /// paste stops as below. Before each part, and while a part waits, the paste reads the gate
    /// mark. When the
    /// mark is set, or a part is not written in [`PASTE_PART_LIMIT`], the paste stops: it closes
    /// the bracketed paste if needed, writes no `\r`, and sets the draft flag (the text is in the
    /// input box). It returns [`PasteRefused::Interrupted`], and the message is not delivered.
    ///
    /// A refusal writes nothing and sets the "message waiting" flag; a paste that works clears
    /// it. ESC bytes and C1 controls are removed from the text first (`sanitize_paste`), so a
    /// message cannot end the paste early and send keys.
    pub fn paste(&self, text: &str) -> Result<(), PasteRefused> {
        let mut state = locked(&self.inner.state);
        let now = self.inner.stamp(&mut state, None);
        // A rule whose time came must show before the check.
        self.inner.apply(&mut state, Input::Tick, now);

        let verdict = if state.exited {
            Err(PasteRefused::Stopped)
        } else {
            let status = state.machine.status();
            // In `working` only after the first prompt: the turn of that prompt runs.
            let working_paste =
                status == Status::Working && state.paste_in_working && state.machine.prompt_seen();
            if status == Status::Stopped {
                Err(PasteRefused::Stopped)
            } else if self.inner.gate.is_set() {
                Err(PasteRefused::Gate)
            } else if state.machine.dialog_may_be_open() {
                // A dialog of the CLI can be open (T-110 item 1): also in `working`, after a
                // `PostToolUse` of a parallel tool call.
                Err(PasteRefused::Status(Status::Question))
            } else if !matches!(status, Status::Idle | Status::Done) && !working_paste {
                Err(PasteRefused::Status(status))
            } else if !working_paste && !state.machine.paste_allowed() {
                Err(PasteRefused::NotAllowedByMachine)
            } else if state.draft {
                Err(PasteRefused::Draft)
            } else {
                Ok(())
            }
        };
        if let Err(reason) = verdict {
            state.message_waiting = true;
            return Err(reason);
        }

        #[cfg(test)]
        self.inner.pause_point();

        let clean = sanitize_paste(text);
        let mut body = Vec::with_capacity(PASTE_START.len() + clean.len() + PASTE_END.len());
        body.extend_from_slice(PASTE_START);
        body.extend_from_slice(clean.as_bytes());
        body.extend_from_slice(PASTE_END);
        let mut parts: Vec<&[u8]> = body.chunks(PASTE_PART_BYTES).collect();
        parts.push(b"\r");
        // The end mark is in the last part before the `\r`.
        let end_part = parts.len() - 2;
        let mut end_queued = false;
        let last = parts.len() - 1;
        for (index, part) in parts.into_iter().enumerate() {
            let end = if self.inner.gate.is_set() {
                PartEnd::Stopped
            } else if index == last && !state.writer.as_ref().is_some_and(WriterThread::ready_now) {
                // T-110 item 4: the `\r` would wait in the writer, and it could reach the CLI
                // after a dialog shows. The text stays in the input box with no `\r`.
                PartEnd::Stopped
            } else {
                end_queued |= index >= end_part;
                self.inner.write_part(&mut state, part)
            };
            match end {
                PartEnd::Written => {}
                PartEnd::Stopped => {
                    // If the end mark did not go to the writer yet, close the paste, so the CLI
                    // does not take later keys as a part of it.
                    if !end_queued && let Some(writer) = state.writer.as_ref() {
                        drop(writer.queue(PASTE_END.to_vec()));
                    }
                    let now = self.inner.stamp(&mut state, None);
                    state.last_paste_at = Some(now);
                    state.draft = true;
                    state.draft_typed = false;
                    state.message_waiting = true;
                    state.message_in_input_box = true;
                    state.input_box_end = None;
                    return Err(PasteRefused::Interrupted);
                }
                PartEnd::Failed(error) => {
                    state.message_waiting = true;
                    return Err(PasteRefused::Write(error.kind()));
                }
            }
        }
        state.message_waiting = false;
        Ok(())
    }

    /// Test only: set the pause point of `paste`.
    #[cfg(test)]
    fn set_pause_point(&self, pause: impl Fn() + Send + Sync + 'static) {
        *locked(&self.inner.pause) = Some(Arc::new(pause));
    }

    /// Test only: set the pause point of `on_hook`.
    #[cfg(test)]
    fn set_hook_pause_point(&self, pause: impl Fn() + Send + Sync + 'static) {
        *locked(&self.inner.hook_pause) = Some(Arc::new(pause));
    }

    fn downgrade(&self) -> Weak<Inner> {
        Arc::downgrade(&self.inner)
    }
}

impl Inner {
    /// The time for an input: the clock (or `hint`, cut at the clock), never before the last
    /// stamp.
    fn stamp(&self, state: &mut State, hint: Option<Millis>) -> Millis {
        let now = self.clock.now();
        let time = hint.map_or(now, |hint| hint.min(now)).max(state.last_time);
        state.last_time = time;
        time
    }

    /// Apply an input to the machine. A change goes to the status channel. If the next
    /// deadline moved, the timer wakes.
    fn apply(&self, state: &mut State, input: Input, now: Millis) -> Option<Status> {
        let old = state.machine.status();
        let deadline = state.machine.next_deadline();
        let held = state.machine.quiet_turn_end();
        let new = state.machine.apply(input, now);
        if let Some(new) = new {
            let _ = state.status_tx.send(StatusChange { old, new, at: now });
            state.status_sent += 1;
        } else if held && !state.machine.quiet_turn_end() && state.machine.paste_allowed() {
            // T-76: the `idle` of a queued-mark quiet watch became a real `idle` (a `Stop`, a
            // `SessionStart`) with no change of the status. The subscriber gets the status again,
            // so that it delivers the waiting messages now; else they wait for the next change.
            let _ = state.status_tx.send(StatusChange {
                old,
                new: old,
                at: now,
            });
            state.status_sent += 1;
        }
        if state.machine.next_deadline() != deadline {
            self.changed.notify_all();
        }
        new
    }

    /// Write one part of a paste. It waits for the write, but not after the gate mark is set and
    /// not longer than [`PASTE_PART_LIMIT`].
    fn write_part(&self, state: &mut State, part: &[u8]) -> PartEnd {
        let Some(writer) = state.writer.as_ref() else {
            return PartEnd::Failed(io::ErrorKind::BrokenPipe.into());
        };
        let result = writer.queue(part.to_vec());
        let limit = Instant::now() + PASTE_PART_LIMIT;
        loop {
            let left = limit.saturating_duration_since(Instant::now());
            match result.recv_timeout(left.min(GATE_POLL)) {
                Ok(Ok(())) => {
                    let now = self.stamp(state, None);
                    state.last_paste_at = Some(now);
                    return PartEnd::Written;
                }
                Ok(Err(error)) => return PartEnd::Failed(error),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return PartEnd::Failed(io::ErrorKind::BrokenPipe.into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if self.gate.is_set() || left.is_zero() {
                        return PartEnd::Stopped;
                    }
                }
            }
        }
    }

    #[cfg(test)]
    fn hook_pause_point(&self) {
        let pause = locked(&self.hook_pause).clone();
        if let Some(pause) = pause {
            pause();
        }
    }

    #[cfg(test)]
    fn pause_point(&self) {
        let pause = locked(&self.pause).clone();
        if let Some(pause) = pause {
            pause();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Router
// ---------------------------------------------------------------------------------------------

/// One hook event for a session, with the reply of the sender when it waits for an answer.
#[derive(Debug)]
pub struct Routed {
    pub event: Value,
    /// `Some` when the hook program waits for an answer (the Stop hook). Drop it to close the
    /// connection with no answer.
    pub reply: Option<crate::hookrx::HookReply>,
}

/// Where the events of one session go, and the gate mark of the session.
struct Route {
    target: Target,
    gate: Option<GateMark>,
}

enum Target {
    /// The events only. A reply that comes with an event is dropped, so its connection closes.
    Plain(Sender<Value>),
    /// The events with their replies.
    Replying(Sender<Routed>),
}

impl Route {
    /// Give the message to the session. `false` means the channel is closed. A gate event sets
    /// the gate mark first (see the module text, "The prompt gate").
    fn send(&self, message: crate::hookrx::HookMessage) -> bool {
        if let Some(gate) = &self.gate
            && HookEvent::from_json(&message.event).holds_gate()
        {
            gate.set();
        }
        match &self.target {
            Target::Plain(sender) => sender.send(message.event).is_ok(),
            Target::Replying(sender) => sender
                .send(Routed {
                    event: message.event,
                    reply: message.reply,
                })
                .is_ok(),
        }
    }
}

type Routes = Arc<Mutex<HashMap<String, Route>>>;

/// Sends the events of one `HookReceiver` to the sessions, by `HookMessage.session`.
///
/// Call `subscribe` BEFORE the process starts, so that no event is lost. An event for a session
/// that nobody subscribed to is counted and dropped. The thread ends when the source channel
/// closes.
pub struct HookRouter {
    routes: Routes,
    unrouted: Arc<AtomicU64>,
}

impl HookRouter {
    pub fn start(source: Receiver<crate::hookrx::HookMessage>) -> HookRouter {
        let routes = Routes::default();
        let unrouted = Arc::new(AtomicU64::new(0));
        {
            let routes = Arc::clone(&routes);
            let unrouted = Arc::clone(&unrouted);
            let _ = thread::Builder::new()
                .name("hook-router".into())
                .spawn(move || {
                    for message in source {
                        let mut routes = locked(&routes);
                        let session = message.session.clone();
                        let delivered = match routes.get(&session) {
                            Some(route) => route.send(message),
                            None => false,
                        };
                        if !delivered {
                            // A closed route is removed.
                            routes.remove(&session);
                            unrouted.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                });
        }
        HookRouter { routes, unrouted }
    }

    /// The channel of the events of one session. A second call for the same ID replaces the
    /// first channel.
    pub fn subscribe(&self, session_id: &str) -> Receiver<Value> {
        let (sender, receiver) = mpsc::channel();
        locked(&self.routes).insert(
            session_id.to_owned(),
            Route {
                target: Target::Plain(sender),
                gate: None,
            },
        );
        receiver
    }

    /// Like `subscribe`, and each event comes with the reply of its sender (if the sender
    /// waits for an answer).
    pub fn subscribe_replying(&self, session_id: &str) -> Receiver<Routed> {
        let (sender, receiver) = mpsc::channel();
        locked(&self.routes).insert(
            session_id.to_owned(),
            Route {
                target: Target::Replying(sender),
                gate: None,
            },
        );
        receiver
    }

    /// From now on, a gate event of this session sets `gate` in the thread of the router, before
    /// the event goes to the session (W spec A.5 step 5). Call it after `subscribe`.
    pub fn set_gate(&self, session_id: &str, gate: GateMark) {
        if let Some(route) = locked(&self.routes).get_mut(session_id) {
            route.gate = Some(gate);
        }
    }

    pub fn unsubscribe(&self, session_id: &str) {
        locked(&self.routes).remove(session_id);
    }

    /// Events that had no route.
    pub fn unrouted_count(&self) -> u64 {
        self.unrouted.load(Ordering::SeqCst)
    }
}

// ---------------------------------------------------------------------------------------------
// Driver
// ---------------------------------------------------------------------------------------------

/// A running session: the process and the session, with their threads.
///
/// Dropping it kills the process (`PtyProcess::drop`) and then drops the session. The writer
/// is dropped when the exit event arrives, which is after the child ended.
pub struct SessionHandle {
    // Order matters for drop: the process first.
    process: PtyProcess,
    session: Session,
}

impl Deref for SessionHandle {
    type Target = Session;

    fn deref(&self) -> &Session {
        &self.session
    }
}

impl SessionHandle {
    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn pid(&self) -> Option<u32> {
        self.process.pid()
    }

    pub fn resize(&self, rows: u16, cols: u16) -> Result<(), PtyError> {
        self.process.resize(rows, cols)
    }

    /// Ask the process to end (`SIGHUP`). The exit event then gives `stopped`.
    pub fn kill(&mut self) -> io::Result<()> {
        self.process.kill()
    }
}

impl Session {
    /// Start a process and run a session over it. `hook_events` is the channel of this session
    /// from `HookRouter::subscribe`.
    pub fn start(
        spec: SpawnSpec,
        cli: CliKind,
        id: &str,
        hook_events: Receiver<Value>,
    ) -> Result<(SessionHandle, SessionStreams), PtyError> {
        let clock = Clock::real();
        // Before the spawn, so that a chunk is never later on our clock than in fact.
        let pty_origin = clock.now();
        let mut process = spawn(spec)?;
        let (Some(events), Some(writer)) = (process.take_events(), process.take_writer()) else {
            return Err(PtyError::Open("events or writer already taken".into()));
        };
        let (session, streams) = Session::new(cli, id, writer, clock);
        {
            let mut state = locked(&session.inner.state);
            state.pty_origin = pty_origin;
            // The start limit counts from the start of the process.
            state.machine = Machine::new(cli, pty_origin);
        }

        let pty_pump = session.clone();
        thread::Builder::new()
            .name("session-pty".into())
            .spawn(move || {
                for event in events {
                    let exit = matches!(event, PtyEvent::Exit(_));
                    pty_pump.on_pty_event(event);
                    if exit {
                        break;
                    }
                }
            })?;

        // The hook pump holds only a weak reference. It ends when the channel closes or when
        // the session is gone.
        let weak = session.downgrade();
        thread::Builder::new()
            .name("session-hooks".into())
            .spawn(move || {
                for event in hook_events {
                    let Some(inner) = weak.upgrade() else {
                        break;
                    };
                    Session { inner }.on_hook(&event);
                }
            })?;

        let timer = session.clone();
        thread::Builder::new()
            .name("session-timer".into())
            .spawn(move || timer.run_timer())?;

        Ok((SessionHandle { process, session }, streams))
    }

    /// The timer loop. It sleeps until the next deadline of the machine. When a hook or an
    /// output moves the deadline, `apply` wakes it.
    fn run_timer(&self) {
        let inner = &self.inner;
        let mut state = locked(&inner.state);
        loop {
            if state.exited {
                return;
            }
            let Some(deadline) = state.machine.next_deadline() else {
                state = inner
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            let now = inner.clock.now();
            let wait = if deadline <= now {
                let now = inner.stamp(&mut state, None);
                inner.apply(&mut state, Input::Tick, now);
                match state.machine.next_deadline() {
                    // The tick did not remove the deadline: do not spin.
                    Some(next) if next <= now => TIMER_FLOOR,
                    _ => continue,
                }
            } else {
                Duration::from_millis(deadline.since(now))
            };
            state = inner
                .changed
                .wait_timeout(state, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::RecordingWriter;
    use serde_json::json;
    use std::sync::mpsc::RecvTimeoutError;

    fn hook(name: &str) -> Value {
        json!({ "hook_event_name": name })
    }

    /// A session with a recording writer and a manual clock. `idle`: Claude after SessionStart.
    struct Rig {
        session: Session,
        writer: RecordingWriter,
        clock: Clock,
        streams: SessionStreams,
    }

    impl Rig {
        fn new(cli: CliKind) -> Rig {
            let writer = RecordingWriter::new();
            let clock = Clock::manual();
            let (session, streams) =
                Session::new(cli, "s1", Box::new(writer.clone()), clock.clone());
            Rig {
                session,
                writer,
                clock,
                streams,
            }
        }

        fn claude_idle() -> Rig {
            let rig = Rig::new(CliKind::Claude);
            rig.hook("SessionStart");
            assert_eq!(rig.session.status(), Status::Idle);
            rig
        }

        fn hook(&self, name: &str) {
            self.clock.advance(10);
            self.session.on_hook(&hook(name));
        }

        fn changes(&self) -> Vec<(Status, Status)> {
            self.streams
                .status
                .try_iter()
                .map(|change| (change.old, change.new))
                .collect()
        }
    }

    // ---- classifier ---------------------------------------------------------------------------

    fn class(bytes: &[u8], status: Status) -> (bool, Option<KeyKind>) {
        let class = classify(bytes, status);
        (class.sets_draft, class.key)
    }

    #[test]
    fn classifier_table() {
        use KeyKind::*;
        use Status::*;
        let paste = b"\x1b[200~hello\nworld\x1b[201~";
        type Case<'a> = (&'a str, &'a [u8], Status, (bool, Option<KeyKind>));
        let cases: Vec<Case> = vec![
            ("xterm.js paste, idle", paste, Idle, (true, Some(Other))),
            ("xterm.js paste, done", paste, Done, (true, Some(Other))),
            (
                "xterm.js paste, working",
                paste,
                Working,
                (true, Some(Other)),
            ),
            (
                "xterm.js paste, question",
                paste,
                Question,
                (false, Some(Other)),
            ),
            (
                "xterm.js paste, starting",
                paste,
                Starting,
                (false, Some(Other)),
            ),
            (
                "xterm.js paste, stopped",
                paste,
                Stopped,
                (false, Some(Other)),
            ),
            ("text, idle", b"hello", Idle, (true, Some(Other))),
            ("text, working", b"h", Working, (true, Some(Other))),
            ("text, done", b"h", Done, (true, Some(Other))),
            ("text, question", b"hello", Question, (false, Some(Other))),
            ("text, starting", b"hello", Starting, (false, Some(Other))),
            ("space, idle", b" ", Idle, (true, Some(Other))),
            (
                "utf-8, idle",
                "é€日本".as_bytes(),
                Idle,
                (true, Some(Other)),
            ),
            (
                "utf-8, question",
                "é€日本".as_bytes(),
                Question,
                (false, Some(Other)),
            ),
            ("Enter, question", b"\r", Question, (false, Some(Enter))),
            ("Enter, idle", b"\r", Idle, (false, Some(Enter))),
            ("digit, question", b"1", Question, (false, Some(Digit))),
            ("digit, idle", b"1", Idle, (true, Some(Digit))),
            ("digit, starting", b"2", Starting, (false, Some(Digit))),
            ("lone ESC", b"\x1b", Idle, (false, Some(Esc))),
            ("lone ESC, question", b"\x1b", Question, (false, Some(Esc))),
            ("Ctrl-C", b"\x03", Working, (false, Some(CtrlC))),
            // Up arrow recalls an old prompt into the box (history): a draft (D1).
            ("arrow up", b"\x1b[A", Idle, (true, Some(Other))),
            ("arrow up, SS3", b"\x1bOA", Idle, (true, Some(Other))),
            (
                "arrow up, question",
                b"\x1b[A",
                Question,
                (false, Some(Other)),
            ),
            (
                "arrow up, starting",
                b"\x1b[A",
                Starting,
                (false, Some(Other)),
            ),
            ("arrow up, working", b"\x1b[A", Working, (true, Some(Other))),
            ("arrow down", b"\x1b[B", Idle, (false, Some(Other))),
            ("arrow left", b"\x1b[D", Idle, (false, Some(Other))),
            (
                "arrow up with Ctrl",
                b"\x1b[1;5A",
                Idle,
                (false, Some(Other)),
            ),
            ("Shift+Tab", b"\x1b[Z", Idle, (false, Some(Other))),
            (
                "arrow with modifier",
                b"\x1b[1;5C",
                Idle,
                (false, Some(Other)),
            ),
            ("SS3 key (F1)", b"\x1bOP", Idle, (false, Some(Other))),
            ("Alt+b", b"\x1bb", Idle, (false, Some(Other))),
            ("backspace", b"\x7f", Idle, (false, Some(Other))),
            ("Ctrl-D", b"\x04", Idle, (false, Some(Other))),
            ("Tab", b"\t", Idle, (true, Some(Other))),
            ("Tab, question", b"\t", Question, (false, Some(Other))),
            // Control bytes that put text in the box with no printable byte (D1).
            ("Ctrl+V, idle", b"\x16", Idle, (true, Some(Other))),
            ("Ctrl+V, done", b"\x16", Done, (true, Some(Other))),
            ("Ctrl+V, working", b"\x16", Working, (true, Some(Other))),
            ("Ctrl+V, question", b"\x16", Question, (false, Some(Other))),
            ("Ctrl+V, starting", b"\x16", Starting, (false, Some(Other))),
            ("Ctrl+V, stopped", b"\x16", Stopped, (false, Some(Other))),
            ("Ctrl+Y yank", b"\x19", Idle, (true, Some(Other))),
            ("Ctrl+R history search", b"\x12", Idle, (true, Some(Other))),
            ("Ctrl+P history", b"\x10", Idle, (true, Some(Other))),
            ("Ctrl+G editor", b"\x07", Idle, (true, Some(Other))),
            ("Ctrl+S stash", b"\x13", Idle, (true, Some(Other))),
            ("Ctrl+J new line", b"\n", Idle, (true, Some(Other))),
            ("Ctrl+X chord", b"\x18", Idle, (true, Some(Other))),
            ("Alt+y yank-pop", b"\x1by", Idle, (true, Some(Other))),
            ("Alt+v paste", b"\x1bv", Idle, (true, Some(Other))),
            ("Alt+Enter new line", b"\x1b\r", Idle, (true, Some(Other))),
            // Control bytes that only move the cursor, delete, or act on the screen.
            ("Ctrl+A", b"\x01", Idle, (false, Some(Other))),
            ("Ctrl+E", b"\x05", Idle, (false, Some(Other))),
            ("Ctrl+B", b"\x02", Idle, (false, Some(Other))),
            ("Ctrl+F", b"\x06", Idle, (false, Some(Other))),
            ("Ctrl+K", b"\x0b", Idle, (false, Some(Other))),
            ("Ctrl+U", b"\x15", Idle, (false, Some(Other))),
            ("Ctrl+W", b"\x17", Idle, (false, Some(Other))),
            ("Ctrl+H", b"\x08", Idle, (false, Some(Other))),
            ("Ctrl+L", b"\x0c", Idle, (false, Some(Other))),
            ("Ctrl+N", b"\x0e", Idle, (false, Some(Other))),
            ("Ctrl+O", b"\x0f", Idle, (false, Some(Other))),
            ("Ctrl+T", b"\x14", Idle, (false, Some(Other))),
            ("Ctrl+Z", b"\x1a", Idle, (false, Some(Other))),
            ("Alt+Backspace", b"\x1b\x7f", Idle, (false, Some(Other))),
            (
                "Backspace only, done",
                b"\x7f\x7f",
                Done,
                (false, Some(Other)),
            ),
            ("Esc only, working", b"\x1b", Working, (false, Some(Esc))),
            ("Ctrl-C only, idle", b"\x03", Idle, (false, Some(CtrlC))),
            ("empty", b"", Idle, (false, None)),
            // A chunk with several keys.
            ("text then Enter", b"ab\r", Idle, (true, Some(Enter))),
            ("Esc after text", b"ab\x1b", Idle, (true, Some(Esc))),
            (
                "paste then Enter",
                b"\x1b[200~x\x1b[201~\r",
                Idle,
                (true, Some(Enter)),
            ),
            ("arrow then text", b"\x1b[Ba", Idle, (true, Some(Other))),
            // A paste whose text looks like keys is still text.
            (
                "paste with keys inside",
                b"\x1b[200~\r\x03\x1b1\x1b[201~",
                Idle,
                (true, Some(Other)),
            ),
            // A paste that continues in the next chunk.
            (
                "paste without end",
                b"\x1b[200~abc",
                Idle,
                (true, Some(Other)),
            ),
            ("unfinished CSI", b"\x1b[1;", Idle, (false, Some(Other))),
        ];
        for (name, bytes, status, expected) in cases {
            assert_eq!(class(bytes, status), expected, "{name}");
        }
    }

    // ---- paste gate with a recording writer ---------------------------------------------------

    /// The writes of a short paste: the text in its marks, then the `\r` alone (W spec A.5).
    fn exact_paste(text: &str) -> Vec<Vec<u8>> {
        vec![
            format!("\x1b[200~{text}\x1b[201~").into_bytes(),
            b"\r".to_vec(),
        ]
    }

    #[test]
    fn paste_in_idle_is_the_text_then_the_enter_alone() {
        let rig = Rig::claude_idle();
        rig.session.paste("line one\nline two").unwrap();
        assert_eq!(rig.writer.write_count(), 2);
        assert_eq!(rig.writer.writes(), exact_paste("line one\nline two"));
        assert!(!rig.session.message_waiting());
        // Also in done.
        let rig = Rig::claude_idle();
        rig.session
            .on_hook(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "x"}));
        rig.session.mark_task_done();
        rig.hook("Stop");
        assert_eq!(rig.session.status(), Status::Done);
        rig.session.paste("hi").unwrap();
        assert_eq!(rig.writer.writes(), exact_paste("hi"));
    }

    #[test]
    fn paste_is_refused_in_each_wrong_status_with_zero_writes() {
        // starting
        let rig = Rig::new(CliKind::Claude);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Starting))
        );
        assert!(rig.session.message_waiting());
        // working
        rig.hook("SessionStart");
        rig.hook("UserPromptSubmit");
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Working))
        );
        // question
        rig.hook("PreToolUse");
        rig.hook("PermissionRequest");
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Question))
        );
        assert_eq!(rig.writer.write_count(), 0);
        // After the Stop it works, and the flag is cleared by the paste.
        rig.hook("Stop");
        assert!(rig.session.message_waiting());
        rig.session.paste("m").unwrap();
        assert!(!rig.session.message_waiting());
        assert_eq!(rig.writer.write_count(), 2);
    }

    #[test]
    fn paste_is_refused_when_a_tool_event_came_after_the_last_turn_end() {
        // Rule 3: Idle by a SessionStart after a tool event is not possible for Claude; use
        // PreToolUse then SessionStart (status idle, tool_since_stop set).
        let rig = Rig::claude_idle();
        rig.hook("PreToolUse");
        rig.hook("SessionStart");
        assert_eq!(rig.session.status(), Status::Idle);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::NotAllowedByMachine)
        );
        assert_eq!(rig.writer.write_count(), 0);
        assert!(rig.session.message_waiting());
    }

    #[test]
    fn paste_is_refused_with_a_draft() {
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"typing").unwrap();
        assert!(rig.session.draft());
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Draft));
        // Only the typing was written.
        assert_eq!(rig.writer.writes(), vec![b"typing".to_vec()]);
        assert!(rig.session.message_waiting());
        // The operator clears the marks by hand: the draft flag AND "message waiting" (D5).
        rig.session.clear_draft();
        assert!(!rig.session.draft());
        assert!(!rig.session.message_waiting());
        rig.session.paste("m").unwrap();
        assert_eq!(rig.writer.write_count(), 3);
        assert!(!rig.session.message_waiting());
    }

    // ---- the draft flag has no timer (N1) ------------------------------------------------------

    /// Move the manual clock and apply a tick, as the timer thread does.
    fn pass(rig: &Rig, ms: u64) {
        rig.clock.advance(ms);
        rig.session.tick();
    }

    #[test]
    fn enter_with_a_draft_and_no_prompt_event_keeps_the_flag_and_refuses_a_paste() {
        // N1: `/help` + Enter fires no UserPromptSubmit, and the dialog is still open. A timer
        // that cleared the flag would let a paste into the dialog.
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"/help").unwrap();
        rig.session.operator_input(b"\r").unwrap();
        assert!(rig.session.draft());
        for _ in 0..10 {
            pass(&rig, 1000);
        }
        assert!(rig.session.draft(), "10 s later the flag is still set");
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Draft));
        assert_eq!(rig.session.next_deadline(), None, "no timer for the flag");
        // Only the operator's keys were written.
        assert_eq!(rig.writer.all_bytes(), b"/help\r");
    }

    #[test]
    fn a_prompt_event_clears_the_draft_flag() {
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"hello").unwrap();
        rig.session.operator_input(b"\r").unwrap();
        pass(&rig, 10_000);
        assert!(rig.session.draft());
        rig.hook("UserPromptSubmit");
        assert!(!rig.session.draft());
        rig.hook("Stop");
        rig.session.paste("m").unwrap();
    }

    #[test]
    fn enter_in_working_with_a_draft_keeps_the_flag_until_the_prompt_event() {
        let rig = Rig::claude_idle();
        rig.hook("UserPromptSubmit");
        rig.session.operator_input(b"queued").unwrap();
        rig.session.operator_input(b"\r").unwrap();
        pass(&rig, 10_000);
        assert!(rig.session.draft());
        rig.hook("UserPromptSubmit");
        assert!(!rig.session.draft());
    }

    #[test]
    fn clear_draft_clears_a_flag_that_stayed_after_enter() {
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"/help\r").unwrap();
        pass(&rig, 10_000);
        assert!(rig.session.draft());
        rig.session.clear_draft();
        assert!(!rig.session.draft());
        rig.session.paste("m").unwrap();
    }

    #[test]
    fn ctrl_v_and_history_keys_set_the_draft_and_block_a_paste() {
        for keys in [&b"\x16"[..], b"\x19", b"\x12", b"\x10", b"\x1b[A", b"\t"] {
            let rig = Rig::claude_idle();
            rig.session.operator_input(keys).unwrap();
            assert!(rig.session.draft(), "{keys:?}");
            assert_eq!(rig.session.paste("m"), Err(PasteRefused::Draft), "{keys:?}");
        }
    }

    #[test]
    fn user_prompt_submit_clears_the_draft() {
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"typing").unwrap();
        rig.session.operator_input(b"\r").unwrap();
        assert!(
            rig.session.draft(),
            "Enter does not clear the flag by itself"
        );
        rig.hook("UserPromptSubmit");
        assert!(!rig.session.draft());
        rig.hook("Stop");
        rig.session.paste("m").unwrap();
    }

    #[test]
    fn operator_keys_set_the_draft_only_by_rule_4() {
        let rig = Rig::claude_idle();
        for keys in [&b"\r"[..], b"\x1b", b"\x03", b"\x1b[B", b"\x7f"] {
            rig.session.operator_input(keys).unwrap();
            assert!(!rig.session.draft(), "{keys:?}");
        }
        rig.session
            .operator_input(b"\x1b[200~pasted\x1b[201~")
            .unwrap();
        assert!(rig.session.draft(), "an operator paste sets the flag");
        rig.session.clear_draft();

        // Keys in question and in starting do not set it.
        let starting = Rig::new(CliKind::Claude);
        starting.session.operator_input(b"abc").unwrap();
        assert!(!starting.session.draft());
        let question = Rig::claude_idle();
        question.hook("UserPromptSubmit");
        question.hook("PreToolUse");
        question.hook("PermissionRequest");
        question.session.operator_input(b"1").unwrap();
        question.session.operator_input(b"\r").unwrap();
        question.session.operator_input(b"yes").unwrap();
        assert!(!question.session.draft());
        // And in working they do.
        let working = Rig::claude_idle();
        working.hook("UserPromptSubmit");
        working.session.operator_input(b"x").unwrap();
        assert!(working.session.draft());
        // All input went to the writer, in every status.
        assert_eq!(question.writer.all_bytes(), b"1\ryes");
        assert_eq!(starting.writer.all_bytes(), b"abc");
    }

    // ---- T-38: false "draft" marks -------------------------------------------------------------

    /// Answers of the terminal (xterm.js) to queries of a TUI. They are not keys of the
    /// operator, so they never set the flag. On the T-38 base, the body of an OSC or DCS answer
    /// was read as printable text.
    #[test]
    fn terminal_answers_do_not_set_the_draft() {
        let answers: [(&str, &[u8]); 9] = [
            ("OSC 11 colour, ST", b"\x1b]11;rgb:0000/0000/0000\x1b\\"),
            ("OSC 10 colour, BEL", b"\x1b]10;rgb:ffff/ffff/ffff\x07"),
            ("OSC 4 palette", b"\x1b]4;1;rgb:cdcd/0000/0000\x1b\\"),
            ("OSC, end in a later chunk", b"\x1b]11;rgb:00"),
            ("DECRQSS, DCS", b"\x1bP1$r0m\x1b\\"),
            ("XTGETTCAP, DCS", b"\x1bP1+r544e=787465726d\x1b\\"),
            ("DCS, end in a later chunk", b"\x1bP1$r"),
            ("DA1", b"\x1b[?62;22c"),
            ("focus out", b"\x1b[O"),
        ];
        for status in [Status::Idle, Status::Done, Status::Working] {
            for (name, bytes) in answers {
                assert_eq!(
                    class(bytes, status),
                    (false, Some(KeyKind::Other)),
                    "{name}, {status:?}"
                );
            }
        }
        // Text after an answer in the same chunk is still text.
        assert!(classify(b"\x1b]11;rgb:0000/0000/0000\x07a", Status::Idle).sets_draft);
        assert!(classify(b"\x1bP1$r0m\x1b\\a", Status::Idle).sets_draft);
        // Through the session too.
        let rig = Rig::claude_idle();
        for (_, bytes) in answers {
            rig.session.operator_input(bytes).unwrap();
        }
        assert!(!rig.session.draft());
        rig.session.paste("m").unwrap();
    }

    /// Probe T-38 step 5 (Claude), step 4 (Codex), step 2 (OpenCode): Ctrl+C at the idle
    /// prompt clears the typed text.
    #[test]
    fn ctrl_c_after_typed_text_clears_the_draft() {
        for cli in [CliKind::Claude, CliKind::Codex, CliKind::Opencode] {
            let rig = Rig::new(cli);
            rig.hook("SessionStart");
            rig.hook("UserPromptSubmit");
            rig.hook("Stop");
            assert_eq!(rig.session.status(), Status::Idle, "{cli:?}");
            rig.session.operator_input(b"hello").unwrap();
            assert!(rig.session.draft(), "{cli:?}");
            rig.session.operator_input(b"\x03").unwrap();
            assert!(!rig.session.draft(), "{cli:?}: Ctrl+C cleared the box");
            rig.session.paste("m").unwrap();
        }
        // Edit keys between the text and Ctrl+C: the box still has only typed text.
        let rig = Rig::claude_idle();
        for keys in [
            &b"helo"[..],
            b"\x1b[D",
            b"l",
            b"\x1b[C",
            b"\x7f",
            b"\x08",
            b"o world",
            b"\x1b[H",
            b"\x1b[F",
            b"\x1b[3~",
            b"\x01",
            b"\x05",
            b"\x17",
            b"\x15",
            b"\x0b",
            b"\x1b[1;5D",
        ] {
            rig.session.operator_input(keys).unwrap();
        }
        assert!(rig.session.draft());
        rig.session.operator_input(b"\x03").unwrap();
        assert!(
            !rig.session.draft(),
            "edit keys keep the draft 'typed only'"
        );
        // In done too.
        let rig = Rig::claude_idle();
        rig.hook("UserPromptSubmit");
        rig.session.mark_task_done();
        rig.hook("Stop");
        assert_eq!(rig.session.status(), Status::Done);
        rig.session.operator_input(b"x").unwrap();
        rig.session.operator_input(b"\x03").unwrap();
        assert!(!rig.session.draft(), "done");
    }

    /// The cases where Ctrl+C does NOT empty the box, or where the box can hold text that the
    /// operator did not type. The flag stays.
    #[test]
    fn ctrl_c_keeps_the_draft_when_the_box_may_not_be_empty() {
        // Probe step 10: Ctrl+C does not close the Claude /help dialog (N1).
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"/help").unwrap();
        rig.session.operator_input(b"\r").unwrap();
        rig.session.operator_input(b"\x03").unwrap();
        assert!(rig.session.draft(), "/help + Enter + Ctrl+C");
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Draft));
        // Enter in the same chunk as the text.
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"/help\r").unwrap();
        rig.session.operator_input(b"\x03").unwrap();
        assert!(rig.session.draft(), "/help\\r + Ctrl+C");
        // Probe step 15: Ctrl+C in working keeps the text in the box.
        let rig = Rig::claude_idle();
        rig.hook("UserPromptSubmit");
        rig.session.operator_input(b"queued").unwrap();
        rig.session.operator_input(b"\x03").unwrap();
        assert!(rig.session.draft(), "Ctrl+C in working");
        // Probe step 17: Ctrl+R + Enter puts an old prompt in the box. Up and the other
        // keys of `puts_text_in_box` can put text in the box that we cannot see.
        for keys in [
            &b"\x12"[..],
            b"\x1b[A",
            b"\x10",
            b"\t",
            b"\x16",
            b"\x19",
            b"\x07",
            b"\x13",
            b"\x18",
            b"\x1by",
        ] {
            let rig = Rig::claude_idle();
            rig.session.operator_input(keys).unwrap();
            rig.session.operator_input(b"\x03").unwrap();
            assert!(rig.session.draft(), "{keys:?} then Ctrl+C");
            // Also after typed text.
            let rig = Rig::claude_idle();
            rig.session.operator_input(b"abc").unwrap();
            rig.session.operator_input(keys).unwrap();
            rig.session.operator_input(b"\x03").unwrap();
            assert!(rig.session.draft(), "text, {keys:?}, then Ctrl+C");
        }
        // Probe steps 2, 3 and 6: Esc is not a clear. A fast Esc Esc clears the Claude box,
        // but on an empty box it opens the Rewind dialog. Esc then Ctrl+C keeps the flag too.
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"abc").unwrap();
        rig.session.operator_input(b"\x1b").unwrap();
        assert!(rig.session.draft(), "Esc");
        rig.session.operator_input(b"\x1b").unwrap();
        assert!(rig.session.draft(), "Esc Esc");
        rig.session.operator_input(b"\x03").unwrap();
        assert!(rig.session.draft(), "Esc, then Ctrl+C");
        // A permission dialog came while the text was in the box; the operator answered it.
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"abc").unwrap();
        rig.hook("UserPromptSubmit");
        rig.session.operator_input(b"more").unwrap();
        rig.hook("PreToolUse");
        rig.hook("PermissionRequest");
        assert_eq!(rig.session.status(), Status::Question);
        rig.session.operator_input(b"1").unwrap();
        rig.hook("PostToolUse");
        rig.hook("Stop");
        assert_eq!(rig.session.status(), Status::Idle);
        rig.session.operator_input(b"\x03").unwrap();
        assert!(rig.session.draft(), "keys in question end 'typed only'");
        // Text and Ctrl+C in ONE chunk: the flag is set, not cleared.
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"ab\x03").unwrap();
        assert!(rig.session.draft(), "ab + Ctrl+C in one chunk");
        // A new draft after a clear starts as 'typed only' again.
        let rig = Rig::claude_idle();
        rig.session.operator_input(b"\x12").unwrap();
        rig.session.clear_draft();
        rig.session.operator_input(b"abc").unwrap();
        rig.session.operator_input(b"\x03").unwrap();
        assert!(!rig.session.draft(), "a new draft after clear_draft");
    }

    /// Mouse reports. On the T-38 base, the 3 raw bytes of an X10 report were read as text.
    #[test]
    fn mouse_reports_do_not_set_the_draft() {
        let reports: [(&str, &[u8]); 5] = [
            ("X10 click", b"\x1b[M !!"),
            ("X10 wheel up", b"\x1b[M`!!"),
            ("SGR click", b"\x1b[<0;10;5M"),
            ("SGR release", b"\x1b[<0;10;5m"),
            ("SGR wheel down", b"\x1b[<65;10;5M"),
        ];
        for (name, bytes) in reports {
            assert_eq!(
                class(bytes, Status::Idle),
                (false, Some(KeyKind::Other)),
                "{name}"
            );
        }
        // A move, the wheel and a focus change keep a typed draft "typed only"; a click does not.
        for (keys, clears) in [
            (&b"\x1b[<64;10;5M"[..], true),
            (b"\x1b[<35;10;5M", true),
            (b"\x1b[M`!!", true),
            (b"\x1b[O", true),
            (b"\x1b[I", true),
            (b"\x1b]11;rgb:0000/0000/0000\x1b\\", true),
            (b"\x1b[<0;10;5M", false),
            (b"\x1b[M !!", false),
        ] {
            let rig = Rig::claude_idle();
            rig.session.operator_input(b"abc").unwrap();
            rig.session.operator_input(keys).unwrap();
            rig.session.operator_input(b"\x03").unwrap();
            assert_eq!(rig.session.draft(), !clears, "{keys:?}");
        }
    }

    /// Review T-56: the line shows no byte of typed or pasted text, only key classes.
    #[test]
    fn the_draft_log_line_shows_no_text_byte() {
        let cases: [(&[u8], &str); 7] = [
            (b"h", "keys [text]"),
            (b"hunter2", "keys [text x7]"),
            (b"\x1b[200~sk-ant-SECRET-token\x1b[201~", "keys [paste]"),
            (b"\x1b[200~sk-ant-SECRET", "keys [paste]"),
            (b"\x12", "keys [ctrl+R]"),
            (b"\x1b[A", "keys [up]"),
            ("é€".as_bytes(), "keys [text x5]"),
        ];
        for (bytes, tail) in cases {
            let line = draft_on_line("s1", Status::Idle, bytes);
            assert_eq!(
                line,
                format!(
                    "agent-tower: draft on: session s1, status idle, {tail}, {} bytes",
                    bytes.len()
                ),
                "{bytes:?}"
            );
        }
        // No byte of the text, in any form.
        let secret = b"\x1b[Dab\x1b[200~Q7Z-TOKEN\x1b[201~xyz\x1byQ";
        let line = draft_on_line("s2", Status::Working, secret);
        for word in ["Q7Z", "TOKEN", "ab", "xyz", "yQ", "\\x"] {
            assert!(!line.contains(word), "{word} in {line}");
        }
        assert_eq!(
            line,
            format!(
                "agent-tower: draft on: session s2, status working, \
             keys [left, text x2, paste, text x3, alt-text-key, text], {} bytes",
                secret.len()
            )
        );
        // Many groups are cut.
        let line = draft_on_line("s3", Status::Idle, b"a\x01b\x01c\x01d\x01e\x01");
        assert!(
            line.ends_with(
                "keys [text, ctrl+A, text, ctrl+A, text, ctrl+A, text, ctrl+A, ...], 10 bytes"
            ),
            "{line}"
        );
    }

    /// T-76: no paste in the `idle` of a queued-mark quiet watch. When a real `Stop` ends it with
    /// no change of the status, the stream gets `idle` again, so that the app delivers then.
    #[test]
    fn the_idle_of_a_quiet_watch_refuses_a_paste_until_a_real_stop() {
        let rig = Rig::claude_idle();
        rig.hook("UserPromptSubmit");
        rig.hook("UserPromptSubmit"); // queued mark
        rig.hook("Stop"); // kept working, the quiet watch starts
        pass(&rig, crate::status::QUIET_MS);
        assert_eq!(rig.session.status(), Status::Idle);
        assert!(rig.session.quiet_turn_end());
        let _ = rig.changes();
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::NotAllowedByMachine)
        );
        assert_eq!(rig.writer.write_count(), 0);
        assert!(rig.session.message_waiting());
        // The real end: the status stays `idle`, and the stream gets it again (one time).
        let sent = rig.session.status_changes();
        rig.hook("Stop");
        assert_eq!(rig.changes(), vec![(Status::Idle, Status::Idle)]);
        assert_eq!(rig.session.status_changes(), sent + 1);
        assert!(!rig.session.quiet_turn_end());
        rig.session.paste("m").unwrap();
        assert_eq!(rig.writer.write_count(), 2);
        // A Stop in a normal `idle` sends nothing.
        rig.hook("Stop");
        assert_eq!(rig.changes(), vec![]);
    }

    #[test]
    fn codex_session_with_no_prompt_gets_no_paste() {
        let rig = Rig::new(CliKind::Codex);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Starting))
        );
        // The first hook event (SessionStart) gives working, not idle.
        rig.hook("SessionStart");
        assert_eq!(rig.session.status(), Status::Working);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Working))
        );
        rig.hook("UserPromptSubmit");
        rig.hook("Stop");
        assert_eq!(rig.session.status(), Status::Idle);
        rig.session.paste("m").unwrap();
        assert_eq!(rig.writer.write_count(), 2);
        // Idle with no prompt: Interrupt (a Codex dialog answered by Esc, for example).
        let rig = Rig::new(CliKind::Codex);
        rig.hook("SessionStart");
        rig.hook("Interrupt");
        assert_eq!(rig.session.status(), Status::Idle);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::NotAllowedByMachine)
        );
        assert_eq!(rig.writer.write_count(), 0);
    }

    #[test]
    fn after_process_exit_everything_is_refused_and_nothing_changes() {
        let rig = Rig::claude_idle();
        rig.changes();
        rig.session
            .on_pty_event(PtyEvent::Exit(crate::pty::PtyExit {
                code: 0,
                signal: None,
            }));
        assert_eq!(rig.session.status(), Status::Stopped);
        assert_eq!(rig.changes(), vec![(Status::Idle, Status::Stopped)]);
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Stopped));
        assert!(rig.session.message_waiting());
        assert!(rig.session.operator_input(b"abc").is_err());
        assert!(!rig.session.draft());
        rig.hook("UserPromptSubmit");
        rig.session.on_pty_event(PtyEvent::Output {
            bytes: b"x".to_vec(),
            at_ms: 5,
        });
        assert_eq!(rig.session.tick(), None);
        assert_eq!(rig.session.status(), Status::Stopped);
        assert_eq!(rig.writer.write_count(), 0);
        assert_eq!(rig.changes(), vec![]);
        assert_eq!(rig.session.next_deadline(), None);
    }

    #[test]
    fn sessionend_hook_gives_stopped_and_refuses_paste() {
        let rig = Rig::claude_idle();
        rig.hook("SessionEnd");
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Stopped));
    }

    #[test]
    fn the_end_mark_in_the_text_cannot_end_the_paste() {
        let rig = Rig::claude_idle();
        let evil = "before\x1b[201~\rrm -rf ~\r\x1b[200~after";
        rig.session.paste(evil).unwrap();
        let bytes = rig.writer.all_bytes();
        // Exactly one end mark, at the end, and no ESC in the middle.
        assert_eq!(
            bytes
                .windows(PASTE_END.len())
                .filter(|w| *w == PASTE_END)
                .count(),
            1
        );
        assert!(bytes.ends_with(b"\x1b[201~\r"));
        let middle = &bytes[PASTE_START.len()..bytes.len() - PASTE_END.len() - 1];
        assert!(!middle.contains(&0x1b));
        // A mark that forms after one removal is also gone.
        let rig = Rig::claude_idle();
        rig.session.paste("a\x1b[2\x1b[201~01~b").unwrap();
        let bytes = rig.writer.all_bytes();
        assert_eq!(
            bytes
                .windows(PASTE_END.len())
                .filter(|w| *w == PASTE_END)
                .count(),
            1,
            "{bytes:?}"
        );
        // Plain text, tabs and newlines are not changed.
        assert_eq!(sanitize_paste("a\tb\nc é"), "a\tb\nc é");
    }

    // ---- clock, ticks, streams ----------------------------------------------------------------

    #[test]
    fn status_changes_and_output_go_to_the_streams() {
        let rig = Rig::new(CliKind::Claude);
        rig.clock.advance(100);
        rig.session.set_pty_origin(Millis(0));
        rig.session.on_pty_event(PtyEvent::Output {
            bytes: b"hi".to_vec(),
            at_ms: 40,
        });
        rig.hook("SessionStart");
        let output: Vec<OutputChunk> = rig.streams.output.try_iter().collect();
        assert_eq!(
            output,
            vec![OutputChunk {
                bytes: b"hi".to_vec(),
                at: Millis(40)
            }]
        );
        let change = rig.streams.status.try_recv().unwrap();
        assert_eq!((change.old, change.new), (Status::Starting, Status::Idle));
        assert_eq!(change.at, Millis(110));
        // A converted time never passes "now".
        rig.session.on_pty_event(PtyEvent::Output {
            bytes: vec![1],
            at_ms: 10_000,
        });
        assert_eq!(rig.streams.output.try_recv().unwrap().at, Millis(110));
    }

    #[test]
    fn start_limit_is_applied_by_tick_and_by_paste() {
        let rig = Rig::new(CliKind::Claude);
        assert_eq!(rig.session.next_deadline(), Some(Millis(20_001)));
        rig.clock.advance(20_001);
        assert_eq!(rig.session.tick(), Some(Status::Question));
        assert_eq!(rig.changes(), vec![(Status::Starting, Status::Question)]);
        // A paste applies the timed rules before its check, so the reason is up to date.
        let rig = Rig::new(CliKind::Claude);
        rig.clock.advance(20_001);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Question))
        );
    }

    #[test]
    fn quiet_rule_with_a_manual_clock() {
        let rig = Rig::claude_idle();
        rig.hook("UserPromptSubmit");
        rig.hook("PreToolUse");
        rig.hook("PermissionRequest");
        rig.changes();
        rig.session.operator_input(b"2").unwrap(); // deny: no hook follows
        let deadline = rig.session.next_deadline().expect("quiet watch");
        assert_eq!(rig.session.tick(), None);
        rig.clock.advance(deadline.since(rig.clock.now()));
        assert_eq!(rig.session.tick(), Some(Status::Idle));
        // The deny ended the turn, so a paste is allowed again (spec 4.5 rule 3).
        rig.session.paste("m").unwrap();
    }

    #[test]
    fn router_sends_events_to_the_session_by_id() {
        use crate::hookrx::HookMessage;
        let (source, messages) = mpsc::channel();
        let router = HookRouter::start(messages);
        let one = router.subscribe("one");
        let two = router.subscribe("two");
        let send = |session: &str, name: &str| {
            source
                .send(HookMessage {
                    session: session.into(),
                    event: hook(name),
                    reply: None,
                })
                .unwrap();
        };
        send("one", "A");
        send("two", "B");
        send("none", "C");
        send("one", "D");
        let wait = Duration::from_secs(5);
        assert_eq!(one.recv_timeout(wait).unwrap()["hook_event_name"], "A");
        assert_eq!(one.recv_timeout(wait).unwrap()["hook_event_name"], "D");
        assert_eq!(two.recv_timeout(wait).unwrap()["hook_event_name"], "B");
        assert_eq!(router.unrouted_count(), 1);
        router.unsubscribe("one");
        send("one", "E");
        send("two", "F");
        assert_eq!(two.recv_timeout(wait).unwrap()["hook_event_name"], "F");
        assert_eq!(router.unrouted_count(), 2);
        assert!(matches!(
            one.recv_timeout(Duration::from_millis(50)),
            Err(RecvTimeoutError::Disconnected)
        ));
    }

    // ---- the race test (plan step 4) ------------------------------------------------------------

    /// A recording writer that also writes a line in a shared log.
    struct LoggingWriter {
        log: Arc<Mutex<Vec<&'static str>>>,
        inner: RecordingWriter,
    }

    impl PtyWriter for LoggingWriter {
        fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
            locked(&self.log).push("write");
            self.inner.write_all(bytes)
        }
    }

    /// Thread A pastes and stops at the pause point (inside the lock). Thread B applies
    /// `PermissionRequest`. B must wait for the lock until the write ends. If the status was
    /// read before the lock, B goes first and A writes during `question`.
    #[test]
    fn race_paste_and_permission_request() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let recorder = RecordingWriter::new();
        let writer = LoggingWriter {
            log: Arc::clone(&log),
            inner: recorder.clone(),
        };
        let (session, _streams) =
            Session::new(CliKind::Claude, "s1", Box::new(writer), Clock::manual());
        session.on_hook(&hook("SessionStart"));
        assert_eq!(session.status(), Status::Idle);

        let (reached_tx, reached) = mpsc::channel::<()>();
        let (release_tx, release) = mpsc::channel::<()>();
        let release = Mutex::new(release);
        session.set_pause_point(move || {
            let _ = reached_tx.send(());
            let _ = locked(&release).recv_timeout(Duration::from_secs(10));
        });

        let a = {
            let session = session.clone();
            thread::spawn(move || session.paste("hello"))
        };
        reached
            .recv_timeout(Duration::from_secs(10))
            .expect("A reaches the pause point");

        let (b_done_tx, b_done) = mpsc::channel::<()>();
        let b = {
            let session = session.clone();
            let log = Arc::clone(&log);
            thread::spawn(move || {
                session.on_hook(&hook("PermissionRequest"));
                locked(&log).push("hook applied");
                let _ = b_done_tx.send(());
            })
        };
        // B must be blocked on the mutex while A is paused. In the wrong build B returns at
        // once, so this wait fails on each run. In the right build B cannot return, so the
        // wait always ends by its limit.
        assert!(
            b_done.recv_timeout(Duration::from_millis(300)).is_err(),
            "B did not wait for A: the status was read outside the lock"
        );
        assert!(
            locked(&log).is_empty(),
            "nothing happened while A was paused"
        );

        release_tx.send(()).unwrap();
        a.join().unwrap().expect("paste worked");
        b.join().unwrap();
        assert_eq!(*locked(&log), vec!["write", "write", "hook applied"]);
        assert_eq!(recorder.write_count(), 2);
        assert_eq!(session.status(), Status::Question);
        // And now a paste is refused.
        assert_eq!(
            session.paste("again"),
            Err(PasteRefused::Status(Status::Question))
        );
        assert_eq!(recorder.write_count(), 2);
    }

    // ---- the paste in `working` and the prompt gate (W spec A.4, A.5; W1.9) -----------------

    /// A session of `cli` in `working`: `SessionStart`, then `UserPromptSubmit`.
    fn working(cli: CliKind) -> Rig {
        let rig = Rig::new(cli);
        rig.hook("SessionStart");
        rig.session
            .on_hook(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "go"}));
        assert_eq!(rig.session.status(), Status::Working, "{cli:?}");
        rig
    }

    fn permission_request() -> Value {
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash"})
    }

    /// G-1: a paste goes out in `working` for Codex. It waits in `question`, `starting`,
    /// `stopped` and with a draft.
    #[test]
    fn g1_a_codex_paste_goes_out_in_working_and_waits_in_question_starting_stopped_and_a_draft() {
        let starting = Rig::new(CliKind::Codex);
        assert_eq!(
            starting.session.paste("m"),
            Err(PasteRefused::Status(Status::Starting))
        );
        let rig = working(CliKind::Codex);
        rig.session.paste("in the turn").unwrap();
        assert_eq!(rig.writer.writes(), exact_paste("in the turn"));
        assert!(!rig.session.message_waiting());
        // A prompt of the CLI.
        rig.hook("PreToolUse");
        rig.session.on_hook(&permission_request());
        assert_eq!(rig.session.status(), Status::Question);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Question))
        );
        // The answer: the turn goes on. A `PermissionRequest` has no `tool_use_id`, so its
        // dialog counts as open until the turn ends (T-110 item 1): no paste.
        rig.hook("PostToolUse");
        assert_eq!(rig.session.status(), Status::Working);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Question))
        );
        assert_eq!(rig.writer.write_count(), 2);
        // The next turn: the paste goes again.
        rig.hook("Stop");
        rig.session
            .on_hook(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "go"}));
        assert_eq!(rig.session.status(), Status::Working);
        rig.session.paste("in the next turn").unwrap();
        assert_eq!(rig.writer.write_count(), 4);
        // A draft of the operator.
        rig.session.operator_input(b"half").unwrap();
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Draft));
        assert_eq!(rig.writer.write_count(), 5);
        // No process.
        rig.hook("SessionEnd");
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Stopped));
        assert_eq!(rig.writer.write_count(), 5);
    }

    /// G-6: Claude in `working` gets no paste (P8 failed), Codex does, and a CLI with no P8
    /// pass (OpenCode) does not.
    #[test]
    fn g6_only_a_cli_that_passed_p8_gets_a_paste_in_working() {
        for (cli, pastes) in [
            (CliKind::Claude, false),
            (CliKind::Codex, true),
            (CliKind::Opencode, false),
        ] {
            let rig = working(cli);
            let result = rig.session.paste("m");
            if pastes {
                assert_eq!(result, Ok(()), "{cli:?}");
                assert_eq!(rig.writer.write_count(), 2, "{cli:?}");
            } else {
                assert_eq!(
                    result,
                    Err(PasteRefused::Status(Status::Working)),
                    "{cli:?}"
                );
                assert_eq!(rig.writer.write_count(), 0, "{cli:?}");
            }
        }
    }

    /// G-2: a gate hook that comes less than `SETTLE` after a paste gets its answer only when
    /// `SETTLE` passed. The status is `question` before the answer.
    #[test]
    fn g2_a_gate_hook_soon_after_a_paste_waits_for_settle_and_is_question_first() {
        let rig = working(CliKind::Codex);
        // No paste yet: no wait.
        assert_eq!(rig.session.settle_left(), Duration::ZERO);
        rig.session.paste("m").unwrap();
        rig.clock.advance(50);
        // The path of the app: `on_hook_answered` (T-110 item 5). A watcher sees `question`
        // before the answer goes.
        let (seen_tx, seen) = mpsc::channel();
        let watcher = {
            let session = rig.session.clone();
            thread::spawn(move || {
                let limit = Instant::now() + Duration::from_secs(5);
                while session.status() != Status::Question && Instant::now() < limit {
                    thread::sleep(Duration::from_millis(1));
                }
                let _ = seen_tx.send(Instant::now());
            })
        };
        let started = Instant::now();
        rig.session.on_hook_answered(&permission_request(), None);
        let answered = Instant::now();
        watcher.join().unwrap();
        assert_eq!(rig.session.status(), Status::Question);
        let waited = answered - started;
        assert!(
            waited >= Duration::from_millis(SETTLE_MS - 50 - 2),
            "the answer did not wait for SETTLE: {waited:?}"
        );
        assert!(
            seen.recv().unwrap() < answered,
            "question before the answer"
        );
        rig.clock.advance(SETTLE_MS);
        assert_eq!(rig.session.settle_left(), Duration::ZERO);
        // With no paste in SETTLE, the answer goes at once.
        let started = Instant::now();
        rig.session.on_hook_answered(&permission_request(), None);
        assert!(started.elapsed() < Duration::from_millis(SETTLE_MS / 2));
    }

    /// The `PreToolUse` of a question tool holds the gate like a `PermissionRequest`: the
    /// status is `question` and the mark is cleared.
    #[test]
    fn a_question_tool_gives_question_and_clears_the_gate_mark() {
        let rig = working(CliKind::Claude);
        let mark = rig.session.gate_mark();
        mark.set();
        rig.session
            .on_hook(&json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion"}));
        assert_eq!(rig.session.status(), Status::Question);
        assert!(!mark.is_set());
        rig.hook("PostToolUse");
        assert_eq!(rig.session.status(), Status::Working);
        // Another tool does not.
        rig.session
            .on_hook(&json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"}));
        assert_eq!(rig.session.status(), Status::Working);
    }

    /// G-3: a paste that tries to start while a gate hook holds the lock waits for the lock,
    /// then finds `question`, and writes nothing.
    #[test]
    fn g3_a_paste_that_waits_for_the_lock_of_a_gate_hook_finds_question() {
        let rig = working(CliKind::Codex);
        let (reached_tx, reached) = mpsc::channel::<()>();
        let (release_tx, release) = mpsc::channel::<()>();
        let release = Mutex::new(release);
        rig.session.set_hook_pause_point(move || {
            let _ = reached_tx.send(());
            let _ = locked(&release).recv_timeout(Duration::from_secs(10));
        });
        let hook = {
            let session = rig.session.clone();
            thread::spawn(move || session.on_hook(&permission_request()))
        };
        reached
            .recv_timeout(Duration::from_secs(10))
            .expect("the hook holds the lock");
        let (done_tx, done) = mpsc::channel();
        let paste = {
            let session = rig.session.clone();
            thread::spawn(move || {
                let result = session.paste("m");
                let _ = done_tx.send(());
                result
            })
        };
        assert!(
            done.recv_timeout(Duration::from_millis(300)).is_err(),
            "the paste did not wait for the lock: it read the status outside the lock"
        );
        release_tx.send(()).unwrap();
        hook.join().unwrap();
        assert_eq!(
            paste.join().unwrap(),
            Err(PasteRefused::Status(Status::Question))
        );
        assert_eq!(rig.writer.write_count(), 0);
    }

    /// A writer whose first write blocks until the test says so.
    struct StuckWriter {
        inner: RecordingWriter,
        release: Arc<Mutex<Receiver<()>>>,
        stuck: bool,
    }

    impl PtyWriter for StuckWriter {
        fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
            if self.stuck {
                self.stuck = false;
                let _ = locked(&self.release).recv_timeout(Duration::from_secs(10));
            }
            self.inner.write_all(bytes)
        }
    }

    /// A Codex session in `working` whose first write blocks until the sender gets a value.
    fn stuck_codex() -> (Session, RecordingWriter, mpsc::Sender<()>) {
        let recorder = RecordingWriter::new();
        let (release_tx, release) = mpsc::channel();
        let writer = StuckWriter {
            inner: recorder.clone(),
            release: Arc::new(Mutex::new(release)),
            stuck: true,
        };
        let (session, _streams) =
            Session::new(CliKind::Codex, "s1", Box::new(writer), Clock::manual());
        session.on_hook(&hook("SessionStart"));
        session.on_hook(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "go"}));
        (session, recorder, release_tx)
    }

    /// T-110 item 1: parallel tool calls. B shows its dialog; the `PostToolUse` of A gives
    /// `working`. The paste must not go: its `\r` would answer the dialog of B.
    #[test]
    fn t110_no_paste_after_a_post_tool_use_of_another_tool_while_a_dialog_shows() {
        let rig = working(CliKind::Codex);
        rig.session.on_hook(
            &json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_use_id": "a"}),
        );
        rig.session.on_hook(
            &json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_use_id": "b"}),
        );
        rig.session.on_hook(&permission_request());
        rig.session.on_hook(
            &json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_use_id": "a"}),
        );
        assert_eq!(rig.session.status(), Status::Working);
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Question))
        );
        assert_eq!(rig.writer.write_count(), 0);
        assert!(rig.session.message_waiting());
        // The turn ends: the paste goes.
        rig.hook("Stop");
        rig.session.paste("m").unwrap();
        assert_eq!(rig.writer.write_count(), 2);
    }

    /// T-110 item 2c: with the setting off, a working Codex gets no paste. Claude never does.
    #[test]
    fn t110_the_setting_turns_the_paste_in_working_off() {
        let rig = working(CliKind::Codex);
        assert!(rig.session.pastes_in_working());
        rig.session.set_paste_in_working(false);
        assert!(!rig.session.pastes_in_working());
        assert_eq!(
            rig.session.paste("m"),
            Err(PasteRefused::Status(Status::Working))
        );
        assert_eq!(rig.writer.write_count(), 0);
        rig.session.set_paste_in_working(true);
        rig.session.paste("m").unwrap();
        let claude = working(CliKind::Claude);
        claude.session.set_paste_in_working(true);
        assert!(!claude.session.pastes_in_working());
    }

    /// A writer that sets the gate mark during its first write, which is fast.
    struct MarkOnFirstWrite {
        inner: RecordingWriter,
        mark: Arc<Mutex<Option<GateMark>>>,
    }

    impl PtyWriter for MarkOnFirstWrite {
        fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
            if let Some(mark) = locked(&self.mark).take() {
                mark.set();
            }
            self.inner.write_all(bytes)
        }
    }

    /// T-110 item 3: the check of the gate mark before each part. The mark comes during the
    /// first write, and that write ends at once. The paste stops before the `\r`.
    #[test]
    fn t110_the_mark_set_during_a_fast_write_stops_the_paste_before_the_enter() {
        let recorder = RecordingWriter::new();
        let slot = Arc::new(Mutex::new(None));
        let writer = MarkOnFirstWrite {
            inner: recorder.clone(),
            mark: Arc::clone(&slot),
        };
        let (session, _streams) =
            Session::new(CliKind::Codex, "s1", Box::new(writer), Clock::manual());
        session.on_hook(&hook("SessionStart"));
        session.on_hook(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "go"}));
        *locked(&slot) = Some(session.gate_mark());
        assert_eq!(session.paste("m"), Err(PasteRefused::Interrupted));
        assert_eq!(recorder.write_count(), 1);
        assert!(!recorder.all_bytes().contains(&b'\r'));
        assert!(session.message_in_input_box());
    }

    /// T-110 item 4: the PTY does not take one more byte now. The `\r` is not queued: it could
    /// reach the CLI later, after a dialog shows.
    #[test]
    fn t110_no_enter_when_the_pty_would_make_it_wait() {
        let rig = working(CliKind::Codex);
        rig.writer.set_full(true);
        assert_eq!(rig.session.paste("m"), Err(PasteRefused::Interrupted));
        assert_eq!(rig.writer.writes(), vec![exact_paste("m")[0].clone()]);
        assert!(!rig.writer.all_bytes().contains(&b'\r'));
        assert!(rig.session.message_in_input_box());
        assert!(rig.session.message_waiting());
    }

    /// T-110 item 7: how the text of a stopped paste left the input box, one time.
    #[test]
    fn t110_the_end_of_the_input_box_is_sent_or_dropped() {
        for (sent, end) in [(true, InputBoxEnd::Sent), (false, InputBoxEnd::Dropped)] {
            let rig = working(CliKind::Codex);
            rig.writer.set_full(true);
            assert_eq!(rig.session.paste("m"), Err(PasteRefused::Interrupted));
            rig.writer.set_full(false);
            assert_eq!(rig.session.take_input_box_end(), None, "still in the box");
            if sent {
                rig.session
                    .on_hook(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "m"}));
            } else {
                rig.session.clear_draft();
            }
            assert_eq!(rig.session.take_input_box_end(), Some(end));
            assert_eq!(rig.session.take_input_box_end(), None, "one time");
        }
    }

    /// G-8 (unit form; the PTY form is in `tests/session.rs`): the gate mark comes while a part
    /// of a long paste cannot be written. The paste stops at once: the end mark follows the part
    /// in flight, no `\r` and no later part is written, the draft flag is set, and a second paste
    /// is refused.
    #[test]
    fn g8_the_gate_mark_stops_a_paste_whose_write_blocks() {
        let (session, recorder, release_tx) = stuck_codex();
        let mark = session.gate_mark();
        let setter = {
            let mark = mark.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(100));
                mark.set();
            })
        };
        let text = "x".repeat(3 * PASTE_PART_BYTES);
        let started = Instant::now();
        assert_eq!(session.paste(&text), Err(PasteRefused::Interrupted));
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "the paste did not stop at the mark"
        );
        setter.join().unwrap();
        assert!(session.draft());
        assert!(session.message_waiting());
        // The tab says why (W1.11): the text is in the input box, not sent. The flag ends with
        // the draft.
        assert!(session.message_in_input_box());
        assert_eq!(session.paste("again"), Err(PasteRefused::Gate));
        // The gate hook takes the lock, and the status is `question`.
        session.on_hook(&permission_request());
        assert!(!mark.is_set());
        assert_eq!(
            session.paste("again"),
            Err(PasteRefused::Status(Status::Question))
        );
        // The CLI reads again: the part in flight, then the end mark. No other part, no `\r`.
        release_tx.send(()).unwrap();
        wait_until(|| recorder.write_count() == 2);
        let writes = recorder.writes();
        assert_eq!(writes[0].len(), PASTE_PART_BYTES);
        assert!(writes[0].starts_with(PASTE_START));
        assert_eq!(writes[1], PASTE_END);
        assert!(!recorder.all_bytes().contains(&b'\r'));
        // The click of the operator on the mark ends it.
        session.clear_draft();
        assert!(!session.message_in_input_box());
    }

    /// A part that is not written in `PASTE_PART_LIMIT` stops the paste in the same way, with no
    /// gate mark.
    #[test]
    fn a_part_that_is_not_written_in_time_stops_the_paste() {
        let (session, recorder, release) = stuck_codex();
        let started = Instant::now();
        assert_eq!(session.paste("m"), Err(PasteRefused::Interrupted));
        let took = started.elapsed();
        assert!(
            took >= PASTE_PART_LIMIT && took < PASTE_PART_LIMIT + Duration::from_secs(1),
            "took {took:?}"
        );
        assert!(session.draft());
        release.send(()).unwrap();
        wait_until(|| recorder.write_count() == 1);
        assert!(!recorder.all_bytes().contains(&b'\r'));
    }

    fn wait_until(mut condition: impl FnMut() -> bool) {
        let limit = Instant::now() + Duration::from_secs(5);
        while !condition() {
            assert!(Instant::now() < limit, "the condition never came");
            thread::sleep(Duration::from_millis(5));
        }
    }
}
