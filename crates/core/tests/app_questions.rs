//! The question queue of the operator (W spec C.3, task W1.6): `ask_operator`, `withdraw_question`,
//! and the commands of the operator. Proofs Q-2 and Q-3.

mod app_support;

use app_support::{Rig, Shared, wait_for};
use serde_json::json;
use std::sync::Arc;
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
