//! `tower-hook`: the hook program that a CLI runs on each hook event.
//!
//! It reads the hook JSON on stdin and sends one line to the Unix socket in `TOWER_SOCKET`:
//! `{"session": "<TOWER_SESSION>", "event": <stdin JSON>}\n`.
//!
//! Rules: it takes no arguments, it always exits 0, and a hook must never block or change a CLI
//! turn. Most events end within 1 s and print nothing.
//!
//! # The Stop event (spec 4.5)
//!
//! For a `Stop` event the line also has `"reply": true`, and the program waits for one answer
//! line from the app, for 2 s at the most (the whole run, stdin read included). The app answers
//! `{"decision":"block","reason":"<messages>"}` when messages wait for the session. The program
//! then prints that JSON to stdout, and the CLI continues the turn with the reason as a new
//! instruction. In every other case it prints nothing: a closed connection with no answer, a
//! bad answer, a time out, a dead socket. The turn then ends as it does with no hook.
//!
//! # The prompt gate (W spec A.5)
//!
//! A `PermissionRequest`, and a `PreToolUse` of a question tool (`AskUserQuestion`,
//! `ExitPlanMode`), come before a dialog of the CLI. For them the line also has `"reply": true`,
//! and the program waits while the connection lives, for 20 s at the most (under the hook time-out
//! of each CLI). The app closes the connection when no paste can reach the dialog. Then the
//! program ends at once. It NEVER prints a decision ("allow" or "deny"): it prints nothing in
//! each case, and the CLI shows its dialog as usual. The command text of the hook is the same
//! for each event, so a CLI that stores the trust of a hook (Codex) asks no new review.
//!
//! # PostToolUse of Claude (W spec A.4, the hook path; D-7)
//!
//! With `TOWER_POST_TOOL_REPLY=1` in the environment (the Claude adapter sets it, the others do
//! not), a `PostToolUse` line also has `"reply": true`. The program waits 300 ms at the most for
//! the answer. The answer `{"additionalContext":"<text>"}` with a text that is not empty prints
//! `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"<text>"}}`, and
//! Claude gives the text to the model in the same turn (PROBED in P5, T-35). Any other answer, a
//! close, or a late answer prints nothing.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Total time limit for the whole run of an event that gets no answer, stdin read included.
const TOTAL_LIMIT: Duration = Duration::from_millis(1000);
/// Total time limit for a `Stop` event, which waits for the answer of the app.
const STOP_LIMIT: Duration = Duration::from_millis(2000);
/// Total time limit for a gate event, which waits while the connection lives (W spec A.5 step
/// 6): under the hook time-out of Claude (60 s) and Codex (more than 90 s, probe P8).
const GATE_LIMIT: Duration = Duration::from_secs(20);
/// The tools that show a question. Their `PreToolUse` holds the gate (W spec A.5 step 1). The
/// same list is `QUESTION_TOOLS` in `tower-core` (`status.rs`).
const QUESTION_TOOLS: &[&str] = &["AskUserQuestion", "ExitPlanMode", "request_user_input"];
/// The variable that asks for an answer on `PostToolUse` (`POST_TOOL_REPLY_ENV` in the Claude
/// adapter of `tower-core`).
const POST_TOOL_REPLY_ENV: &str = "TOWER_POST_TOOL_REPLY";
/// The longest wait for the answer to a `PostToolUse` (W spec A.4: at most 300 ms of wait).
const POST_TOOL_LIMIT: Duration = Duration::from_millis(300);
/// Write time limit on the socket. It stops a write to an app that does not read.
const WRITE_LIMIT: Duration = Duration::from_millis(1000);
/// The longest answer line that the program reads.
const ANSWER_MAX_BYTES: u64 = 4 * 1024 * 1024;

/// What the worker tells the watchdog.
enum Note {
    /// The event waits for the app: the time limit is this.
    Waits(Duration),
    Done,
}

/// What the program does with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Send the line and end.
    Plain,
    /// A `Stop`: wait for a `block` answer.
    Stop,
    /// A gate event: wait while the connection lives, print nothing.
    Gate,
    /// A `PostToolUse` of Claude: wait 300 ms at the most for `additionalContext`.
    PostTool,
}

impl Kind {
    /// The kind of `event`. `post_tool_reply` is true when `POST_TOOL_REPLY_ENV` is `1`.
    fn of(event: &serde_json::Value, post_tool_reply: bool) -> Kind {
        let text = |key: &str| event.get(key).and_then(|value| value.as_str());
        match text("hook_event_name") {
            Some("Stop") => Kind::Stop,
            Some("PostToolUse") if post_tool_reply => Kind::PostTool,
            Some("PermissionRequest") => Kind::Gate,
            Some("PreToolUse")
                if text("tool_name").is_some_and(|tool| QUESTION_TOOLS.contains(&tool)) =>
            {
                Kind::Gate
            }
            _ => Kind::Plain,
        }
    }

    /// The time limit of the whole run.
    fn limit(self) -> Duration {
        match self {
            Kind::Plain | Kind::PostTool => TOTAL_LIMIT,
            Kind::Stop => STOP_LIMIT,
            Kind::Gate => GATE_LIMIT,
        }
    }
}

fn main() {
    // A panic must not print to stderr.
    std::panic::set_hook(Box::new(|_| {}));

    let start = Instant::now();
    let (notes, watch) = mpsc::channel::<Note>();
    let worker = std::thread::spawn(move || {
        let _ = run(start, &notes);
        let _ = notes.send(Note::Done);
    });
    // The watchdog: when the worker is stuck (stdin, connect, write or read), end the process.
    let mut limit = TOTAL_LIMIT;
    loop {
        let left = limit.saturating_sub(start.elapsed());
        match watch.recv_timeout(left) {
            Ok(Note::Waits(new_limit)) => limit = new_limit,
            Ok(Note::Done) | Err(_) => break,
        }
    }
    drop(worker);
    std::process::exit(0);
}

fn run(start: Instant, notes: &mpsc::Sender<Note>) -> Option<()> {
    let session = std::env::var("TOWER_SESSION")
        .ok()
        .filter(|value| !value.is_empty())?;
    let socket = std::env::var_os("TOWER_SOCKET").filter(|value| !value.is_empty())?;

    let mut input = Vec::new();
    std::io::stdin().lock().read_to_end(&mut input).ok()?;
    let event: serde_json::Value = serde_json::from_slice(&input).ok()?;
    let post_tool_reply = std::env::var(POST_TOOL_REPLY_ENV).is_ok_and(|value| value == "1");
    let kind = Kind::of(&event, post_tool_reply);
    if !matches!(kind, Kind::Plain | Kind::PostTool) {
        let _ = notes.send(Note::Waits(kind.limit()));
    }

    let mut request = serde_json::json!({ "session": session, "event": event });
    if kind != Kind::Plain {
        request["reply"] = serde_json::Value::Bool(true);
    }
    let mut line = serde_json::to_vec(&request).ok()?;
    line.push(b'\n');

    let mut stream = UnixStream::connect(socket).ok()?;
    stream.set_write_timeout(Some(WRITE_LIMIT)).ok()?;
    stream.write_all(&line).ok()?;
    if kind == Kind::Plain {
        return Some(());
    }

    let mut left = kind.limit().saturating_sub(start.elapsed());
    if kind == Kind::PostTool {
        left = left.min(POST_TOOL_LIMIT);
    }
    if left.is_zero() {
        return None;
    }
    stream.set_read_timeout(Some(left)).ok()?;
    let mut answer = Vec::new();
    BufReader::new(stream)
        .take(ANSWER_MAX_BYTES)
        .read_until(b'\n', &mut answer)
        .ok()?;
    if kind == Kind::Gate {
        // The app answered or closed the connection: the CLI may draw its dialog now. Nothing
        // is printed, whatever the answer was.
        return Some(());
    }
    let output = if kind == Kind::PostTool {
        context_output(&answer)?
    } else {
        block_output(&answer)?
    };
    // One write, so a stop of the process cannot leave half a line.
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&output).ok()?;
    stdout.flush().ok()
}

/// The text to print for an answer line of the app. `None` means print nothing: the answer is
/// not exactly a `block` decision with a text. The program prints its own JSON, never the bytes
/// of the answer.
fn block_output(answer: &[u8]) -> Option<Vec<u8>> {
    let value: serde_json::Value = serde_json::from_slice(answer).ok()?;
    if value.get("decision")?.as_str()? != "block" {
        return None;
    }
    let reason = value.get("reason")?.as_str()?;
    if reason.is_empty() {
        return None;
    }
    let mut output =
        serde_json::to_vec(&serde_json::json!({ "decision": "block", "reason": reason })).ok()?;
    output.push(b'\n');
    Some(output)
}

/// The text to print for an answer to a `PostToolUse`. `None` means print nothing: the answer is
/// not exactly an `additionalContext` with a text. The program prints its own JSON.
fn context_output(answer: &[u8]) -> Option<Vec<u8>> {
    let value: serde_json::Value = serde_json::from_slice(answer).ok()?;
    let context = value.get("additionalContext")?.as_str()?;
    if context.is_empty() {
        return None;
    }
    let mut output = serde_json::to_vec(&serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "additionalContext": context,
        }
    }))
    .ok()?;
    output.push(b'\n');
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_events_wait_twenty_seconds_and_the_others_do_not() {
        let kind = |value: serde_json::Value| Kind::of(&value, false);
        let gate = kind(serde_json::json!({"hook_event_name": "PermissionRequest"}));
        assert_eq!(gate, Kind::Gate);
        assert_eq!(gate.limit(), Duration::from_secs(20));
        for tool in ["AskUserQuestion", "ExitPlanMode"] {
            assert_eq!(
                kind(serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": tool})),
                Kind::Gate
            );
        }
        assert_eq!(
            kind(serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"})),
            Kind::Plain
        );
        assert_eq!(
            kind(serde_json::json!({"hook_event_name": "Stop"})),
            Kind::Stop
        );
        assert_eq!(Kind::Plain.limit(), Duration::from_millis(1000));
        // `PostToolUse` asks for an answer only with the variable of the Claude adapter.
        let post = serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": "Bash"});
        assert_eq!(Kind::of(&post, false), Kind::Plain);
        assert_eq!(Kind::of(&post, true), Kind::PostTool);
        assert_eq!(Kind::Stop.limit(), Duration::from_millis(2000));
    }

    #[test]
    fn a_block_answer_gives_the_decision_and_the_reason_only() {
        let output =
            block_output(br#"{"decision":"block","reason":"hi\nthere","extra":1}"#).unwrap();
        assert_eq!(
            output,
            b"{\"decision\":\"block\",\"reason\":\"hi\\nthere\"}\n"
        );
    }

    #[test]
    fn any_other_answer_prints_nothing() {
        for answer in [
            &b""[..],
            b"\n",
            b"not json",
            br#"{"decision":"approve","reason":"x"}"#,
            br#"{"decision":"block"}"#,
            br#"{"decision":"block","reason":""}"#,
            br#"{"decision":"block","reason":5}"#,
            br#"["block"]"#,
        ] {
            assert_eq!(block_output(answer), None, "{answer:?}");
        }
    }
}
