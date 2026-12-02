//! The question queue of the operator (W spec C.3, task W1.6): `ask_operator`, `withdraw_question`,
//! and the commands of the operator. Proofs Q-2 and Q-3.

mod app_support;

use app_support::{Rig, Shared, lock, wait_for};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tower_core::status::Status;
use tower_core::store::QuestionState;

/// Ask a question as `slug`. Returns the ID that the result text gives.
fn ask(rig: &Rig, slug: &str, args: serde_json::Value) -> i64 {
    let result = rig.tool(slug, "ask_operator", args);
    assert!(!result.is_error, "{}", result.text);
    let after = result
        .text
        .split("question ")
        .nth(1)
        .expect("the ID in the text");
    after
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// Q-2: 3 open questions for each employee, a 4th is refused, a call with the subject of an open
/// question updates it, and the open questions survive a restart of the core. Red on questions
/// in memory only.
#[test]
fn q_2_three_open_questions_a_fourth_is_refused_and_a_restart_keeps_them() {
    let rig = Rig::new();
    rig.create_floor();
    rig.start("ceo");
    rig.live_idle("ceo");

    let first = ask(
        &rig,
        "ceo",
        json!({"subject": "Which colour?", "context": "For the logo.", "choices": ["Teal", "Orange"], "task": null}),
    );
    let second = ask(&rig, "ceo", json!({"subject": "Run sudo apt install x"}));
    // The old form: `text` only.
    let third = ask(
        &rig,
        "ceo",
        json!({"text": "May I delete the old build folder?"}),
    );
    let refused = rig.tool("ceo", "ask_operator", json!({"subject": "A fourth one"}));
    assert!(refused.is_error, "{}", refused.text);
    assert!(
        refused.text.contains("3 open questions"),
        "{}",
        refused.text
    );

    // The same subject (case does not count) updates the open question.
    let updated = ask(
        &rig,
        "ceo",
        json!({"subject": "which colour?", "context": "For the logo and the icon.", "choices": ["Teal", "Orange", "Blue"]}),
    );
    assert_eq!(updated, first);

    let list = rig.tower.questions_list(&rig.cwd).unwrap();
    let ids: Vec<i64> = list.iter().map(|q| q.question.id).collect();
    assert_eq!(ids, [first, second, third], "oldest first");
    let colour = &list[0];
    assert_eq!(colour.name, "Ada");
    assert_eq!(colour.question.context, "For the logo and the icon.");
    assert_eq!(colour.question.choices, ["Teal", "Orange", "Blue"]);
    assert!(!colour.question.allow_text);
    assert!(list[1].question.allow_text, "no choice: a text answer");
    assert_eq!(
        list[2].question.subject,
        "May I delete the old build folder?"
    );
    // Today's top strip shows them as requests.
    let view = rig.tower.floor_open(&rig.cwd).unwrap();
    let requests: Vec<u64> = view.requests.iter().map(|r| r.id).collect();
    assert_eq!(requests, [first as u64, second as u64, third as u64]);

    // A new core on the same floor (a restart) has the same open questions.
    let socket = rig.root.path().join("second.sock");
    let restarted = Rig::make_tower(&rig.config, &socket, &Arc::new(Shared::default()), |_| {});
    restarted.floor_open(&rig.cwd).unwrap();
    let again: Vec<i64> = restarted
        .questions_list(&rig.cwd)
        .unwrap()
        .iter()
        .map(|q| q.question.id)
        .collect();
    assert_eq!(again, [first, second, third]);
}

/// The session got `text`: in a paste (an idle session) or in the Stop hook (a working Claude).
fn reached(rig: &Rig, session: &str, text: &str) -> bool {
    String::from_utf8_lossy(&rig.record(session)).contains(text)
        || rig.hook_texts(session).iter().any(|t| t.contains(text))
}

/// Q-3: an answer and a close are operator messages that reach the agent. Red on an answer that
/// is not delivered.
#[test]
fn q_3_an_answer_and_a_close_are_operator_messages_that_reach_the_agent() {
    let rig = Rig::new();
    rig.create_floor();
    rig.start("ceo");
    let session = rig.live_idle("ceo");
    let colour = ask(
        &rig,
        "ceo",
        json!({"subject": "Which colour?", "choices": ["Teal", "Orange"], "allow_text": true}),
    );
    let other = ask(&rig, "ceo", json!({"subject": "Run sudo x"}));

    // The errors of the contract.
    let error = |result: Result<_, tower_core::app::TowerError>| result.unwrap_err().to_string();
    assert!(
        error(rig.tower.question_answer(&rig.cwd, 999, Some("Teal"), None))
            .starts_with("NOT_FOUND:")
    );
    assert!(
        error(
            rig.tower
                .question_answer(&rig.cwd, colour, Some("Pink"), None)
        )
        .starts_with("BAD_ARGS:")
    );
    assert!(
        error(rig.tower.question_answer(&rig.cwd, colour, None, None)).starts_with("BAD_ARGS:")
    );

    let answered = rig
        .tower
        .question_answer(&rig.cwd, colour, Some("Teal"), Some("And make it big."))
        .unwrap();
    assert_eq!(answered.question.state, QuestionState::Answered);
    let text = "Answer to your question \"Which colour?\": Teal. And make it big.";
    assert_eq!(answered.question.answer.as_deref(), Some(text));
    wait_for("the answer reaches the session", || {
        reached(&rig, &session, text)
    });
    assert!(
        reached(&rig, &session, "[message from the operator]"),
        "the header of an operator message"
    );
    assert!(
        error(
            rig.tower
                .question_answer(&rig.cwd, colour, Some("Teal"), None)
        )
        .starts_with("NOT_OPEN:")
    );

    let closed = rig.tower.question_close(&rig.cwd, other).unwrap();
    assert_eq!(closed.question.state, QuestionState::Closed);
    wait_for("the close reaches the session", || {
        reached(
            &rig,
            &session,
            "The operator closed your question \"Run sudo x\" with no answer.",
        )
    });
    assert!(rig.tower.questions_list(&rig.cwd).unwrap().is_empty());
    let messages = rig.db().all_messages().unwrap();
    let from_operator: Vec<_> = messages
        .iter()
        .filter(|m| m.from_slug == "operator")
        .collect();
    assert_eq!(from_operator.len(), 2);
    assert!(
        from_operator.iter().all(|m| m.delivered_at.is_some()),
        "both delivered"
    );
}

/// `withdraw_question`: the agent closes its own question; another employee cannot.
#[test]
fn withdraw_closes_only_an_own_open_question() {
    let rig = Rig::new();
    rig.create_floor();
    rig.start("ceo");
    rig.start("pm");
    rig.live_idle("ceo");
    rig.live_idle("pm");
    let id = ask(&rig, "ceo", json!({"subject": "Run sudo x"}));
    let foreign = rig.tool("pm", "withdraw_question", json!({"id": id}));
    assert!(foreign.is_error, "{}", foreign.text);
    let own = rig.tool("ceo", "withdraw_question", json!({"id": format!("Q-{id}")}));
    assert!(!own.is_error, "{}", own.text);
    let row = rig.db().question(id).unwrap().unwrap();
    assert_eq!(row.state, QuestionState::Withdrawn);
    let again = rig.tool("ceo", "withdraw_question", json!({"id": id}));
    assert!(again.is_error, "not open any more");
    assert!(rig.tower.floor_open(&rig.cwd).unwrap().requests.is_empty());
}

// ---------------------------------------------------------------------------------------------
// Q-1: "Talk about it" uses the delivery of Part A (W spec C.3, task W1.12)
// ---------------------------------------------------------------------------------------------

/// The text of "Talk about it" for the subject "Colour".
const TALK: &str = "Let's talk about \"Colour\". Explain it to me.";

/// A short wait to check that something does NOT happen.
const QUIET: Duration = Duration::from_millis(500);

/// A rig with a live `ceo` and a raw `eng` session (a process that reads nothing and sends no
/// hook: the test sends the hook events). The terminal echoes what the app writes. `eng` has
/// started its first turn (`working`).
fn raw_rig(codex: bool) -> (Rig, String) {
    let rig = Rig::new();
    rig.create_floor();
    rig.add_employee("eng", Some("ceo"));
    if codex {
        rig.make_codex("eng");
        // The paste in `working` is off by default (T-110 item 2c).
        rig.tower.settings_set_codex_paste_in_working(true).unwrap();
    }
    rig.start("ceo");
    rig.live_idle("ceo");
    *lock(&rig.shared.program) = Some((
        PathBuf::from("/bin/sh"),
        vec!["-c".to_owned(), "exec sleep 120".to_owned()],
    ));
    let id = rig.start("eng").session_id;
    rig.send_hook(&id, "UserPromptSubmit");
    rig.events.wait_status(&id, Status::Working);
    (rig, id)
}

fn echoed(rig: &Rig, id: &str) -> String {
    String::from_utf8_lossy(&rig.log_bytes(id)).into_owned()
}

/// `eng` asks "Colour", and the operator clicks "Talk about it". The state is `discussing`.
fn talk(rig: &Rig) {
    let id = ask(rig, "eng", json!({"subject": "Colour"}));
    let question = rig.tower.question_talk(&rig.cwd, id).expect("talk");
    assert_eq!(question.question.state, QuestionState::Discussing);
}

/// A working Claude: no write into its terminal; the text goes at its next tool call.
#[test]
fn q_1_talk_to_a_working_claude_goes_by_the_hook_path_and_never_into_the_terminal() {
    let (rig, eng) = raw_rig(false);
    talk(&rig);
    std::thread::sleep(QUIET);
    assert!(
        !echoed(&rig, &eng).contains("talk about"),
        "no paste into a working Claude"
    );
    assert_eq!(rig.db().count_pending_messages("eng").unwrap(), 1);
    let answer = rig.post_tool_request(&eng).expect("the hook path answers");
    let context = answer["additionalContext"].as_str().unwrap();
    assert!(context.contains(TALK), "{context}");
    wait_for("delivered", || {
        rig.db().count_pending_messages("eng").unwrap() == 0
    });
    assert!(!echoed(&rig, &eng).contains("talk about"));
}

/// A permission prompt (`question`): nothing is written; the text goes after the answer.
#[test]
fn q_1_talk_waits_in_question_and_goes_after_the_answer() {
    let (rig, eng) = raw_rig(false);
    rig.send_hook(&eng, "PermissionRequest");
    rig.events.wait_status(&eng, Status::Question);
    talk(&rig);
    std::thread::sleep(QUIET);
    assert!(
        !echoed(&rig, &eng).contains("talk about"),
        "no write in question"
    );
    assert_eq!(rig.db().count_pending_messages("eng").unwrap(), 1);
    // The operator answers the prompt; the tool runs, and its `PostToolUse` gives the text.
    let answer = rig.post_tool_request(&eng).expect("the hook path answers");
    assert!(answer["additionalContext"].as_str().unwrap().contains(TALK));
}

/// A draft of the operator in an idle terminal: the text waits, and the typed text stays. After
/// the operator sends the draft and the turn ends, the text is pasted.
#[test]
fn q_1_talk_waits_for_a_draft_and_is_pasted_after_it() {
    let (rig, eng) = raw_rig(false);
    rig.send_hook(&eng, "Stop");
    rig.events.wait_status(&eng, Status::Idle);
    rig.tower.pty_write(&eng, b"half a sentence").unwrap();
    rig.events
        .wait("the draft flag", |e| e.latest(&eng).unwrap().draft);
    talk(&rig);
    std::thread::sleep(QUIET);
    assert!(
        !echoed(&rig, &eng).contains("talk about"),
        "no paste with a draft"
    );
    assert_eq!(rig.db().count_pending_messages("eng").unwrap(), 1);
    rig.send_hook(&eng, "UserPromptSubmit");
    rig.events.wait_status(&eng, Status::Working);
    rig.send_hook(&eng, "Stop");
    wait_for("the paste after the draft", || {
        echoed(&rig, &eng).contains(TALK)
    });
    wait_for("delivered", || {
        rig.db().count_pending_messages("eng").unwrap() == 0
    });
}

/// A working Codex: the text is pasted at once (W1.9).
#[test]
fn q_1_talk_to_a_working_codex_is_pasted_at_once() {
    let (rig, eng) = raw_rig(true);
    talk(&rig);
    wait_for("the paste", || echoed(&rig, &eng).contains(TALK));
    wait_for("delivered", || {
        rig.db().count_pending_messages("eng").unwrap() == 0
    });
}
