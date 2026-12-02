//! The questions of the employees for the operator (W spec C.3, task W1.6). An employee that is
//! blocked and waits for the operator calls the tool `ask_operator`. The question is a row of
//! `operator_questions` in the floor database, so a restart keeps it. An employee has 3 open
//! questions at most. The operator answers or closes a question; the agent gets the result as a
//! message from the operator. The agent can close its own question (`withdraw_question`).
//!
//! `FloorView.requests` and `operator_request_clear` (`docs/ipc-final.md`) stay until the dialog of
//! W1.7: they are made from the open questions of the store, not from a list in memory.
//!
//! Lock. `FloorHandle::store` is held for one read or one write of the questions, and nothing else
//! is taken while it is held. A message to the agent is stored and sent after the change.

use super::bus::{Identity, Sent, Slot, sanitize_message};
use super::live::{locked, now_ms};
use super::tasks::parse_task_ref;
use super::{FloorHandle, OPERATOR, Result, TowerCore, other, settings};
use crate::model::Employee;
use crate::store::{Asked, QuestionAsk, QuestionRecord, QuestionState};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

/// The most characters of a subject. One line.
pub const SUBJECT_MAX_CHARS: usize = 80;

/// The most characters of the context of a question, and of a text answer.
pub const CONTEXT_MAX_CHARS: usize = 2_000;

/// The most choices of a question, and the most characters of one choice.
pub const CHOICES_MAX: usize = 6;
pub const CHOICE_MAX_CHARS: usize = 80;

/// The most open questions (`open` or `discussing`) of one employee.
pub const OPEN_QUESTIONS_MAX: usize = 3;

/// The old name of the limit of a request. A context has `CONTEXT_MAX_CHARS` now.
pub const REQUEST_MAX_CHARS: usize = CONTEXT_MAX_CHARS;

/// The characters of the text that the desktop notification shows.
const NOTICE_CHARS: usize = 120;

/// One open question as a request of today's top strip (`docs/ipc-final.md`). The `id` is the ID
/// of the question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorRequest {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub role: String,
    pub text: String,
    /// Unix milliseconds.
    pub at: i64,
}

/// One question with the name and the role of the employee that asks (`docs/ipc-w1.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorQuestion {
    pub question: QuestionRecord,
    pub name: String,
    pub role: String,
}

/// The event for the observer: a new question was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorAsked {
    pub request: OperatorRequest,
    pub floor_name: String,
    /// The switch of the operator (`[interface] notify_on_question`) at the time of the request.
    pub notifications_on: bool,
}

/// The text of the notification, for example `Maya (CEO) needs you in Fin Check: Run sudo ...`.
pub fn request_body(name: &str, role: &str, floor_name: &str, text: &str) -> String {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut short: String = line.chars().take(NOTICE_CHARS).collect();
    if line.chars().count() > NOTICE_CHARS {
        short.push_str("...");
    }
    format!("{name} ({role}) needs you in {floor_name}: {short}")
}

/// The text to the agent for an answer: `Answer to your question "<subject>": <choice>. <text>`.
/// A missing part is left out.
pub fn answer_text(subject: &str, choice: Option<&str>, text: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(choice) = choice {
        if choice.ends_with(['.', '!', '?']) {
            parts.push(choice.to_owned());
        } else {
            parts.push(format!("{choice}."));
        }
    }
    if let Some(text) = text {
        parts.push(text.to_owned());
    }
    format!("Answer to your question \"{subject}\": {}", parts.join(" "))
}

/// The text to the agent when the operator closes its question with no answer.
pub fn closed_text(subject: &str) -> String {
    format!("The operator closed your question \"{subject}\" with no answer.")
}

/// The text to the agent for "Talk about it".
pub fn talk_text(subject: &str) -> String {
    format!("Let's talk about \"{subject}\". Explain it to me.")
}

/// A text with no control character, except a line break when `lines` is true. Outer spaces go.
fn clean(text: &str, lines: bool) -> String {
    sanitize_message(text)
        .chars()
        .map(|c| if c == '\n' && !lines { ' ' } else { c })
        .filter(|c| *c == '\n' || !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn too_long(what: &str, count: usize, max: usize) -> String {
    format!("The {what} is too long: {count} characters. The limit is {max}.")
}

/// The question from the arguments of `ask_operator`. The old form (`text` only) stays valid:
/// `text` is the context, and its first 80 characters, on one line, are the subject.
fn read_question(args: &Value) -> std::result::Result<QuestionAsk, String> {
    let text_of = |name: &str| -> std::result::Result<Option<String>, String> {
        match args.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(format!("The argument \"{name}\" must be a text.")),
        }
    };
    let old_text = text_of("text")?;
    let context = clean(
        &text_of("context")?
            .or_else(|| old_text.clone())
            .unwrap_or_default(),
        true,
    );
    let subject = match text_of("subject")? {
        Some(subject) => clean(&subject, false),
        None => match &old_text {
            Some(text) => clean(text, false)
                .chars()
                .take(SUBJECT_MAX_CHARS)
                .collect::<String>()
                .trim()
                .to_owned(),
            None => {
                return Err(
                    "The argument \"subject\" is missing. Give the question in one short line."
                        .to_owned(),
                );
            }
        },
    };
    if subject.is_empty() {
        return Err("The subject is empty. Say what you need from the operator.".to_owned());
    }
    let count = subject.chars().count();
    if count > SUBJECT_MAX_CHARS {
        return Err(format!(
            "{} Put the details in \"context\".",
            too_long("subject", count, SUBJECT_MAX_CHARS)
        ));
    }
    let count = context.chars().count();
    if count > CONTEXT_MAX_CHARS {
        return Err(format!(
            "{} Put the long details in a file and give its path.",
            too_long("context", count, CONTEXT_MAX_CHARS)
        ));
    }
    let choices = match args.get("choices") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            let mut choices = Vec::new();
            for item in items {
                let choice = item
                    .as_str()
                    .map(|c| clean(c, false))
                    .ok_or("Each choice must be a text.")?;
                if choice.is_empty() {
                    return Err("A choice is empty.".to_owned());
                }
                let count = choice.chars().count();
                if count > CHOICE_MAX_CHARS {
                    return Err(too_long("choice", count, CHOICE_MAX_CHARS));
                }
                if choices.contains(&choice) {
                    return Err(format!("The choice \"{choice}\" is there two times."));
                }
                choices.push(choice);
            }
            choices
        }
        Some(_) => return Err("The argument \"choices\" must be a list of texts.".to_owned()),
    };
    if choices.len() > CHOICES_MAX {
        return Err(format!(
            "There are {} choices. The limit is {CHOICES_MAX}.",
            choices.len()
        ));
    }
    let allow_text = match args.get("allow_text") {
        None | Some(Value::Null) => choices.is_empty(),
        Some(Value::Bool(allow)) => *allow,
        Some(_) => return Err("The argument \"allow_text\" must be true or false.".to_owned()),
    };
    // With no choice, the only answer is a text.
    let allow_text = allow_text || choices.is_empty();
    let task_id = match args.get("task") {
        None | Some(Value::Null) => None,
        value => Some(parse_task_ref(value)?),
    };
    Ok(QuestionAsk {
        subject,
        context,
        choices,
        allow_text,
        task_id,
    })
}

/// The ID of a question: a number, or a text such as "7" or "Q-7".
fn read_question_id(args: &Value) -> std::result::Result<i64, String> {
    let bad = || "The argument \"id\" must be the ID of your question, for example 7.".to_owned();
    match args.get("id") {
        Some(Value::Number(n)) => n.as_i64().ok_or_else(bad),
        Some(Value::String(text)) => {
            let text = text.trim();
            let digits = text
                .strip_prefix("Q-")
                .or_else(|| text.strip_prefix("q-"))
                .unwrap_or(text);
            digits.parse().map_err(|_| bad())
        }
        _ => Err(bad()),
    }
}

/// The text of a request in the top strip: the subject, then the context. When the context
/// starts with the subject (the old form of `ask_operator`), the context alone.
fn request_text(subject: &str, context: &str) -> String {
    if context.is_empty() {
        subject.to_owned()
    } else if context.replace('\n', " ").starts_with(subject) {
        context.to_owned()
    } else {
        format!("{subject}\n{context}")
    }
}

fn name_and_role(team: &[Employee], slug: &str) -> (String, String) {
    team.iter().find(|e| e.slug == slug).map_or_else(
        || (slug.to_owned(), "former employee".to_owned()),
        |e| (e.name.clone(), e.role.clone()),
    )
}

impl TowerCore {
    /// `ask_operator`: store the question (new, or an update of an open question with the same
    /// subject) and tell the observer.
    pub(super) fn tool_ask_operator(
        &self,
        who: &Identity,
        args: &Value,
    ) -> std::result::Result<String, String> {
        let (floor, team, _actor) = self.task_actor(who)?;
        let ask = read_question(args)?;
        // One time for the row and for the event, so the two are equal.
        let at = now_ms();
        let asked = {
            let store = locked(&floor.store);
            if let Some(task_id) = ask.task_id
                && store
                    .db()
                    .get_task(task_id)
                    .map_err(|e| e.to_string())?
                    .is_none()
            {
                return Err(format!(
                    "There is no task T-{task_id}. Leave \"task\" out, or give a task of the board."
                ));
            }
            store
                .db()
                .ask_question(&who.slug, &ask, at, OPEN_QUESTIONS_MAX)
                .map_err(|e| e.to_string())?
        };
        let id = match asked {
            Asked::Full => {
                return Err(format!(
                    "You have {OPEN_QUESTIONS_MAX} open questions for the operator. Wait for an answer, or close one that you do not need now with withdraw_question(id). To change an open question, call ask_operator with its subject."
                ));
            }
            Asked::Updated(id) => {
                self.notifier.questions_changed(&floor.path);
                self.notifier.floor_changed(&floor.path);
                return Ok(format!(
                    "Your open question {id} (\"{}\") is updated. The operator sees the new text. End your turn and wait for the answer.",
                    ask.subject
                ));
            }
            Asked::New(id) => id,
        };
        let (name, role) = name_and_role(&team, &who.slug);
        let request = OperatorRequest {
            id: id as u64,
            slug: who.slug.clone(),
            name,
            role,
            text: request_text(&ask.subject, &ask.context),
            at,
        };
        let floor_name = locked(&floor.store).floor().name.clone();
        let event = OperatorAsked {
            request,
            floor_name,
            notifications_on: settings::notify_on_question(&self.logo_env.config_file),
        };
        self.notifier.questions_changed(&floor.path);
        self.notifier.floor_changed(&floor.path);
        self.notifier.operator_asked(&floor.path, &event);
        Ok(format!(
            "The app shows your question {id} to the operator now, and a desktop notification when the window is not in front. The question stays until the operator answers it or closes it, also after a restart. The answer comes to you as a message from the operator. Now end your turn and wait; do not wait in a loop. To change the question, call ask_operator again with the same subject. To close it yourself, call withdraw_question(id={id})."
        ))
    }

    /// `withdraw_question`: the agent closes its own open question.
    pub(super) fn tool_withdraw_question(
        &self,
        who: &Identity,
        args: &Value,
    ) -> std::result::Result<String, String> {
        let (floor, _team, _actor) = self.task_actor(who)?;
        let id = read_question_id(args)?;
        let changed = {
            let store = locked(&floor.store);
            let question = store.db().question(id).map_err(|e| e.to_string())?;
            match question {
                Some(q) if q.slug == who.slug => {
                    if !q.state.is_open() {
                        return Err(format!(
                            "Your question {id} is not open now (its state is {}). Nothing changed.",
                            q.state.as_str()
                        ));
                    }
                    store
                        .db()
                        .set_question_state(id, QuestionState::Withdrawn, None, Some(now_ms()))
                        .map_err(|e| e.to_string())?
                }
                _ => {
                    return Err(format!(
                        "You have no question {id}. The ID is in the result of ask_operator."
                    ));
                }
            }
        };
        if changed {
            self.notifier.questions_changed(&floor.path);
            self.notifier.floor_changed(&floor.path);
        }
        Ok(format!(
            "Your question {id} is closed. The operator does not see it any more."
        ))
    }

    /// The open questions of the floor as the requests of the top strip, oldest first.
    pub(super) fn open_requests(
        &self,
        floor: &FloorHandle,
        team: &[Employee],
    ) -> Vec<OperatorRequest> {
        let open = locked(&floor.store).db().open_questions();
        match open {
            Ok(list) => list
                .into_iter()
                .map(|q| {
                    let (name, role) = name_and_role(team, &q.slug);
                    OperatorRequest {
                        id: q.id as u64,
                        text: request_text(&q.subject, &q.context),
                        slug: q.slug,
                        name,
                        role,
                        at: q.asked_at,
                    }
                })
                .collect(),
            Err(error) => {
                super::live::warn(&format!("cannot read the questions: {error}"));
                Vec::new()
            }
        }
    }

    // ---- the commands of the operator (`docs/ipc-w1.md` section 2) ----

    /// The questions in `open` or `discussing`, oldest first.
    pub fn questions_list(&self, path: &Path) -> Result<Vec<OperatorQuestion>> {
        let floor = self.floor_handle(path)?;
        let team = self.team_of(&floor).map_err(other)?;
        let open = locked(&floor.store).db().open_questions()?;
        Ok(open
            .into_iter()
            .map(|question| {
                let (name, role) = name_and_role(&team, &question.slug);
                OperatorQuestion {
                    question,
                    name,
                    role,
                }
            })
            .collect())
    }

    /// The operator answers a question. `choice` must be one of the choices; with no choice,
    /// `text` must have 1 to 2,000 characters. The agent gets the answer as a message.
    pub fn question_answer(
        &self,
        path: &Path,
        id: i64,
        choice: Option<&str>,
        text: Option<&str>,
    ) -> Result<OperatorQuestion> {
        let choice = choice.map(str::trim).filter(|c| !c.is_empty());
        let text = text.map(|t| clean(t, true)).filter(|t| !t.is_empty());
        let question = self.open_question(path, id)?;
        if let Some(choice) = choice
            && !question.choices.iter().any(|c| c == choice)
        {
            return Err(other(format!(
                "BAD_ARGS: \"{choice}\" is not a choice of question {id}."
            )));
        }
        if choice.is_none() && text.is_none() {
            return Err(other("BAD_ARGS: give a choice or a text."));
        }
        if let Some(text) = &text {
            let count = text.chars().count();
            if count > CONTEXT_MAX_CHARS {
                return Err(other(format!(
                    "BAD_ARGS: {}",
                    too_long("answer", count, CONTEXT_MAX_CHARS)
                )));
            }
        }
        let message = answer_text(&question.subject, choice, text.as_deref());
        self.end_question(path, id, QuestionState::Answered, Some(&message), &message)
    }

    /// The operator closes a question with no answer. The agent gets a message.
    pub fn question_close(&self, path: &Path, id: i64) -> Result<OperatorQuestion> {
        let question = self.open_question(path, id)?;
        let message = closed_text(&question.subject);
        self.end_question(path, id, QuestionState::Closed, None, &message)
    }

    /// "Talk about it": the state becomes `discussing`, and the agent gets the text as a message
    /// from the operator, by the delivery of each message (W spec C.3, Part A): a paste in `idle`
    /// and `done`, and in `working` for Codex; the hook path for a working Claude at its next tool
    /// call; it waits in `question`, `starting` and with a draft. With no live session the app
    /// starts the employee, as for an answer.
    pub fn question_talk(&self, path: &Path, id: i64) -> Result<OperatorQuestion> {
        let question = self.open_question(path, id)?;
        let floor = self.floor_handle(path)?;
        locked(&floor.store)
            .db()
            .set_question_state(id, QuestionState::Discussing, None, None)?;
        self.operator_message(&floor, &question.slug, &talk_text(&question.subject));
        self.notifier.questions_changed(&floor.path);
        self.notifier.floor_changed(&floor.path);
        self.question_view(&floor, id)
    }

    /// The top strip of today: the operator answered in the terminal and clears the request. The
    /// question is `answered` with no stored answer, and no message goes to the agent. An
    /// unknown or ended `id` is not an error.
    pub fn operator_request_clear(&self, path: &Path, id: u64) -> Result<()> {
        let floor = self.floor_handle(path)?;
        let changed = locked(&floor.store).db().set_question_state(
            id as i64,
            QuestionState::Answered,
            None,
            Some(now_ms()),
        )?;
        if changed {
            self.notifier.questions_changed(&floor.path);
            self.notifier.floor_changed(&floor.path);
        }
        Ok(())
    }

    /// The question `id`, when it is open. Errors: `NOT_FOUND:`, `NOT_OPEN:`.
    fn open_question(&self, path: &Path, id: i64) -> Result<QuestionRecord> {
        let floor = self.floor_handle(path)?;
        let question = locked(&floor.store).db().question(id)?;
        let question =
            question.ok_or_else(|| other(format!("NOT_FOUND: there is no question {id}.")))?;
        if !question.state.is_open() {
            return Err(other(format!(
                "NOT_OPEN: question {id} is {}.",
                question.state.as_str()
            )));
        }
        Ok(question)
    }

    /// Move an open question to an end state, then send `message` to the agent.
    fn end_question(
        &self,
        path: &Path,
        id: i64,
        state: QuestionState,
        answer: Option<&str>,
        message: &str,
    ) -> Result<OperatorQuestion> {
        let floor = self.floor_handle(path)?;
        let (changed, slug) = {
            let store = locked(&floor.store);
            let changed = store
                .db()
                .set_question_state(id, state, answer, Some(now_ms()))?;
            let slug = store.db().question(id)?.map(|q| q.slug);
            (changed, slug)
        };
        if !changed {
            // Another call ended it first.
            return Err(other(format!("NOT_OPEN: question {id} is not open now.")));
        }
        if let Some(slug) = slug {
            self.operator_message(&floor, &slug, message);
        }
        self.notifier.questions_changed(&floor.path);
        self.notifier.floor_changed(&floor.path);
        self.question_view(&floor, id)
    }

    /// Store a message from the operator to `to` and send it as the operator's task messages go:
    /// at once when the session can take it, else when it is idle. An employee with no session is
    /// started; the start is not counted (the operator starts it).
    fn operator_message(&self, floor: &Arc<FloorHandle>, to: &str, text: &str) {
        let stored = locked(&floor.store)
            .db()
            .insert_message(OPERATOR, to, text, now_ms(), None);
        let message_id = match stored {
            Ok(id) => id,
            Err(error) => {
                super::live::warn(&format!("cannot store the message for {to}: {error}"));
                return;
            }
        };
        let Ok(team) = self.team_of(floor) else {
            return;
        };
        let sent = Sent {
            by_slug: OPERATOR,
            by_name: "Operator",
            subject: "The answer of the operator",
            answer_tail: false,
            fresh: false,
            slot: Slot::Free,
        };
        // The result text is for nobody: the message is stored in each case.
        let _ = self.send_stored(floor, &team, to, message_id, true, &sent);
    }

    fn question_view(&self, floor: &FloorHandle, id: i64) -> Result<OperatorQuestion> {
        let team = self.team_of(floor).map_err(other)?;
        let question = locked(&floor.store)
            .db()
            .question(id)?
            .ok_or_else(|| other(format!("NOT_FOUND: there is no question {id}.")))?;
        let (name, role) = name_and_role(&team, &question.slug);
        Ok(OperatorQuestion {
            question,
            name,
            role,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_body_is_one_line_and_a_long_text_is_cut() {
        assert_eq!(
            request_body("Maya", "CEO", "Fin Check", "Run this:\nsudo x"),
            "Maya (CEO) needs you in Fin Check: Run this: sudo x"
        );
        let body = request_body("Maya", "CEO", "F", &"a".repeat(121));
        assert!(body.ends_with(&format!("{}...", "a".repeat(120))), "{body}");
    }

    #[test]
    fn the_texts_to_the_agent_follow_the_spec() {
        assert_eq!(
            answer_text("Colour", Some("Teal"), Some("And bigger.")),
            "Answer to your question \"Colour\": Teal. And bigger."
        );
        assert_eq!(
            answer_text("Colour", Some("Teal"), None),
            "Answer to your question \"Colour\": Teal."
        );
        assert_eq!(
            answer_text("Colour", None, Some("Blue")),
            "Answer to your question \"Colour\": Blue"
        );
        assert_eq!(
            closed_text("Colour"),
            "The operator closed your question \"Colour\" with no answer."
        );
        assert_eq!(
            talk_text("Colour"),
            "Let's talk about \"Colour\". Explain it to me."
        );
    }

    #[test]
    fn the_old_form_and_the_limits_of_ask_operator() {
        let old = read_question(&json!({"text": "Run sudo apt install x\nthen tell me"})).unwrap();
        assert_eq!(old.subject, "Run sudo apt install x then tell me");
        assert_eq!(old.context, "Run sudo apt install x\nthen tell me");
        assert!(old.allow_text && old.choices.is_empty());
        let long = read_question(&json!({"text": "a".repeat(300)})).unwrap();
        assert_eq!(long.subject.chars().count(), SUBJECT_MAX_CHARS);

        let new = read_question(&json!({
            "subject": "Which colour?", "choices": ["Teal", "Orange"], "task": "T-3"
        }))
        .unwrap();
        assert_eq!(new.choices, ["Teal", "Orange"]);
        assert!(!new.allow_text, "choices and no allow_text: no free text");
        assert_eq!(new.task_id, Some(3));

        for bad in [
            json!({}),
            json!({"subject": " "}),
            json!({"subject": "a".repeat(81)}),
            json!({"subject": "s", "context": "a".repeat(2_001)}),
            json!({"subject": "s", "choices": ["1", "2", "3", "4", "5", "6", "7"]}),
            json!({"subject": "s", "choices": ["a", "a"]}),
            json!({"subject": "s", "choices": [""]}),
            json!({"subject": "s", "choices": ["a".repeat(81)]}),
        ] {
            assert!(read_question(&bad).is_err(), "{bad}");
        }
    }
}
