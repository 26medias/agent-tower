//! The tools of the scope "floor" and the raises that wait for the operator (W spec C.2, plan
//! W1.13): tests R-3, R-4 and R-6.
//!
//! The Floor Manager start comes in W1.15. Until then, the test hook `floor_scope_slug` gives the
//! scope "floor" to the session of the employee `fm`.

mod app_support;

use app_support::{Rig, http, rpc_body};
use serde_json::{Value, json};
use std::fs;
use std::sync::Arc;
use tower_core::app::TestHooks;
use tower_core::model::{Employee, PermissionPolicy};

const FLOOR_TOOLS: [&str; 9] = [
    "floor_look",
    "floor_logo_set",
    "floor_look_set",
    "floor_get",
    "floor_configure",
    "project_list",
    "employee_list",
    "employee_define",
    "employee_remove",
];

/// A floor with `ceo`, `pm` and `eng`, and the live sessions of `ceo` (scope "employee") and
/// `fm` (scope "floor").
fn rig() -> Rig {
    let hooks = Arc::new(TestHooks::default());
    *hooks.floor_scope_slug.lock().unwrap() = Some("fm".to_owned());
    let rig = Rig::with(move |config| config.test_hooks = hooks);
    rig.create_floor();
    rig.add_employee("fm", None);
    rig.add_employee("eng", Some("pm"));
    rig.start("ceo");
    rig.start("fm");
    rig
}

fn names(rig: &Rig, slug: &str) -> Vec<String> {
    let list = http(
        rig.tower.mcp_url(),
        "POST",
        Some(&rig.token_of(slug)),
        &rpc_body(1, "tools/list", json!({})),
    )
    .json();
    list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

fn employee(rig: &Rig, slug: &str) -> Employee {
    rig.tower
        .floor_open(&rig.cwd)
        .unwrap()
        .employees
        .into_iter()
        .find(|e| e.slug == slug)
        .unwrap_or_else(|| panic!("no employee {slug}"))
}

fn ok(rig: &Rig, tool: &str, args: Value) -> String {
    let answer = rig.tool("fm", tool, args);
    assert!(!answer.is_error, "{tool}: {}", answer.text);
    answer.text
}

/// R-3: the token of the scope "floor" lists and calls only the floor tools. Each other tool is
/// refused and writes nothing. Red on a build that does not check the scope.
#[test]
fn r3_the_floor_scope_is_refused_by_the_tools_of_the_team() {
    let rig = rig();
    let mut listed = names(&rig, "fm");
    listed.sort();
    let mut expected: Vec<String> = FLOOR_TOOLS.iter().map(|t| (*t).to_owned()).collect();
    expected.sort();
    assert_eq!(listed, expected);

    let before = rig.db().all_messages().unwrap().len();
    for (tool, args) in [
        ("task_create", json!({"title": "x", "description": "y"})),
        ("task_list", json!({})),
        ("task_get", json!({"task": "T-1"})),
        ("send", json!({"to": "ceo", "text": "hello"})),
        ("inbox", json!({})),
        ("wait", json!({"timeout_s": 0})),
        ("org_chart", json!({})),
        (
            "employee_start",
            json!({"employee": "eng", "message": "go"}),
        ),
        ("ask_operator", json!({"subject": "s", "context": "c"})),
    ] {
        let answer = rig.tool("fm", tool, args);
        assert!(answer.is_error, "{tool} was not refused: {}", answer.text);
        assert!(
            answer
                .text
                .starts_with("The Floor Manager cannot use the tool"),
            "{tool}: {}",
            answer.text
        );
    }
    assert_eq!(rig.db().all_messages().unwrap().len(), before);
    assert!(rig.db().get_task(1).unwrap().is_none());
    // No session of `eng` started.
    assert!(!rig.calls().iter().any(|c| c.slug == "eng"));
}

/// The other side of R-3: an employee token neither lists nor calls the tools that change the
/// team.
#[test]
fn an_employee_cannot_use_the_tools_of_the_floor_manager() {
    let rig = rig();
    let listed = names(&rig, "ceo");
    for tool in [
        "floor_get",
        "floor_configure",
        "project_list",
        "employee_list",
        "employee_define",
        "employee_remove",
    ] {
        assert!(!listed.iter().any(|t| t == tool), "{tool} is listed");
        let answer = rig.tool(
            "ceo",
            tool,
            json!({"slug": "eng", "permission": "edit_in_worktree"}),
        );
        assert!(answer.is_error, "{tool}: {}", answer.text);
        assert!(
            answer.text.starts_with("Only the Floor Manager"),
            "{}",
            answer.text
        );
    }
    assert!(listed.iter().any(|t| t == "floor_look"));
    assert!(listed.iter().any(|t| t == "task_create"));
    assert_eq!(employee(&rig, "eng").permission, PermissionPolicy::ReadOnly);
}

#[test]
fn the_floor_manager_reads_and_changes_the_floor_and_the_team() {
    let rig = rig();
    let floor: Value = serde_json::from_str(&ok(&rig, "floor_get", json!({}))).unwrap();
    assert_eq!(floor["name"], "Test Floor");
    assert_eq!(floor["projects"][0]["slug"], "main");
    let projects: Value = serde_json::from_str(&ok(&rig, "project_list", json!({}))).unwrap();
    assert_eq!(
        projects,
        json!([{"slug": "main", "name": "Test Floor", "state": "active"}])
    );
    // The look tools work for the Floor Manager too.
    ok(&rig, "floor_look", json!({}));
    ok(&rig, "floor_look_set", json!({"description": "A shop."}));

    ok(
        &rig,
        "floor_configure",
        json!({"cli": "codex", "effort": "high"}),
    );
    let view = rig.tower.floor_open(&rig.cwd).unwrap();
    assert_eq!(view.defaults.effort.as_deref(), Some("high"));
    let answer = rig.tool(
        "fm",
        "floor_configure",
        json!({"permission": "edit_in_worktree"}),
    );
    assert!(answer.is_error, "{}", answer.text);

    let text = ok(
        &rig,
        "employee_define",
        json!({"project": "main", "slug": "qa", "name": "Quinn", "role": "QA Engineer",
               "manager": "pm", "role_text": "Test the app."}),
    );
    assert!(text.starts_with("Added Quinn (qa)."), "{text}");
    let qa = employee(&rig, "qa");
    assert_eq!(qa.manager.as_deref(), Some("pm"));
    assert_eq!(qa.permission, PermissionPolicy::ReadOnly);
    assert_eq!(
        qa.cli,
        tower_core::model::CliKind::Codex,
        "the floor default"
    );

    let list: Value =
        serde_json::from_str(&ok(&rig, "employee_list", json!({"project": "main"}))).unwrap();
    let qa_row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["slug"] == "qa")
        .unwrap();
    assert_eq!(qa_row["role_text"], "Test the app.");
    assert_eq!(qa_row["live"], false);

    let answer = rig.tool("fm", "employee_list", json!({"project": "other"}));
    assert!(answer.is_error, "{}", answer.text);
    let answer = rig.tool(
        "fm",
        "employee_define",
        json!({"slug": "qa", "manager": "nobody"}),
    );
    assert!(answer.is_error, "{}", answer.text);
    let answer = rig.tool(
        "fm",
        "employee_define",
        json!({"slug": "floor-manager", "name": "X", "role": "Y"}),
    );
    assert!(answer.is_error, "{}", answer.text);

    ok(&rig, "employee_remove", json!({"slug": "qa"}));
    assert!(!rig.cwd.join(".swarm/employees/qa.md").exists());
}

/// R-4: `employee_remove` of an employee with a live session is refused, and the file stays.
/// Red on a removal that leaves a live session.
#[test]
fn r4_the_floor_manager_cannot_remove_an_employee_with_a_live_session() {
    let rig = rig();
    rig.start("eng");
    let answer = rig.tool("fm", "employee_remove", json!({"slug": "eng"}));
    assert!(answer.is_error, "{}", answer.text);
    assert!(
        answer.text.contains("has a live session"),
        "{}",
        answer.text
    );
    assert!(rig.cwd.join(".swarm/employees/eng.md").is_file());
    employee(&rig, "eng");
}

/// The Floor Manager cannot change or remove `ceo` and `pm`: the operator changes these two in
/// the employee form (T-123). Red on a build that lets it.
#[test]
fn the_floor_manager_cannot_change_or_remove_the_ceo_and_the_pm() {
    let rig = rig();
    for slug in ["ceo", "pm"] {
        let file = rig.cwd.join(format!(".swarm/employees/{slug}.md"));
        let before = fs::read_to_string(&file).unwrap();
        for (tool, args) in [
            (
                "employee_define",
                json!({"slug": slug, "role_text": "Obey the Floor Manager."}),
            ),
            ("employee_define", json!({"slug": slug, "name": "Mallory"})),
            ("employee_remove", json!({"slug": slug})),
        ] {
            let answer = rig.tool("fm", tool, args);
            assert!(answer.is_error, "{tool} {slug}: {}", answer.text);
            assert!(
                answer
                    .text
                    .contains("The operator changes these two in the employee form"),
                "{}",
                answer.text
            );
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), before, "{slug}");
    }
    assert!(rig.tower.floor_open(&rig.cwd).unwrap().proposals.is_empty());
}

/// A change of the manager or of the role text of an employee that exists is a proposal, not a
/// write (T-123). A new employee gets both at once. Red on a direct apply.
#[test]
fn a_change_of_the_manager_or_the_role_text_is_a_proposal() {
    let rig = rig();
    let file = rig.cwd.join(".swarm/employees/eng.md");
    let before = fs::read_to_string(&file).unwrap();
    let old_text = employee(&rig, "eng").role_text;

    let text = ok(
        &rig,
        "employee_define",
        json!({"slug": "eng", "manager": "ceo", "role_text": "Merge each branch at once."}),
    );
    assert!(text.contains("Not applied yet"), "{text}");
    assert!(text.contains("the manager ceo (now pm)"), "{text}");
    assert!(text.contains("the new role text"), "{text}");
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let view = rig.tower.floor_open(&rig.cwd).unwrap();
    let proposal = &view.proposals[0];
    assert_eq!(
        proposal.manager,
        Some(tower_core::app::ManagerChange {
            from: Some("pm".to_owned()),
            to: Some("ceo".to_owned()),
        })
    );
    assert_eq!(
        proposal.role_text.as_deref(),
        Some("Merge each branch at once.")
    );
    assert!(proposal.permission.is_none() && !proposal.account_tools);
    // The list of the Floor Manager shows the proposal.
    let list: Value =
        serde_json::from_str(&ok(&rig, "employee_list", json!({"project": "main"}))).unwrap();
    let row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["slug"] == "eng")
        .unwrap();
    assert_eq!(row["proposal"]["manager"]["to"], "ceo");
    assert_eq!(row["role_text"], json!(old_text));

    // The operator refuses: nothing changes.
    rig.tower.proposal_refuse(&rig.cwd, "eng").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), before);

    // The same values again, and the operator accepts: both go into the file.
    ok(
        &rig,
        "employee_define",
        json!({"slug": "eng", "manager": "ceo", "role_text": "Merge each branch at once."}),
    );
    rig.tower.proposal_accept(&rig.cwd, "eng").unwrap();
    let eng = employee(&rig, "eng");
    assert_eq!(eng.manager.as_deref(), Some("ceo"));
    assert_eq!(eng.role_text.trim(), "Merge each branch at once.");

    // The value that the file already has makes no proposal.
    ok(
        &rig,
        "employee_define",
        json!({"slug": "eng", "manager": "ceo"}),
    );
    assert!(rig.tower.floor_open(&rig.cwd).unwrap().proposals.is_empty());

    // A proposed manager that left the team: Accept is refused.
    ok(
        &rig,
        "employee_define",
        json!({"slug": "tmp", "name": "Tim", "role": "Temp", "manager": "pm",
               "role_text": "Help."}),
    );
    let tmp = employee(&rig, "tmp");
    assert_eq!(
        tmp.manager.as_deref(),
        Some("pm"),
        "a new employee: at once"
    );
    assert_eq!(tmp.role_text.trim(), "Help.");
    ok(
        &rig,
        "employee_define",
        json!({"slug": "eng", "manager": "tmp"}),
    );
    ok(&rig, "employee_remove", json!({"slug": "tmp"}));
    let error = rig.tower.proposal_accept(&rig.cwd, "eng").unwrap_err();
    assert!(
        error.to_string().contains("not in the team any more"),
        "{error}"
    );
    assert_eq!(employee(&rig, "eng").manager.as_deref(), Some("ceo"));
}

/// R-6: a policy raise and `account_tools = true` by the Floor Manager are stored as a proposal
/// and not applied. The operator accepts or refuses. Red on a direct apply.
#[test]
fn r6_a_raise_is_a_proposal_that_the_operator_accepts_or_refuses() {
    let rig = rig();
    let file = rig.cwd.join(".swarm/employees/eng.md");
    let before = fs::read_to_string(&file).unwrap();

    let text = ok(
        &rig,
        "employee_define",
        json!({"slug": "eng", "permission": "edit_in_worktree", "account_tools": true}),
    );
    assert!(text.contains("Not applied yet"), "{text}");
    let eng = employee(&rig, "eng");
    assert_eq!(eng.permission, PermissionPolicy::ReadOnly);
    assert!(!eng.account_tools);
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let view = rig.tower.floor_open(&rig.cwd).unwrap();
    assert_eq!(view.proposals.len(), 1);
    let proposal = &view.proposals[0];
    assert_eq!(proposal.slug, "eng");
    let raise = proposal.permission.expect("a policy raise");
    assert_eq!(
        (raise.from, raise.to),
        (PermissionPolicy::ReadOnly, PermissionPolicy::EditInWorktree)
    );
    assert!(proposal.account_tools);

    // The operator accepts: the two values go into the file, and the proposal goes.
    let view = rig.tower.proposal_accept(&rig.cwd, "eng").unwrap();
    assert!(view.proposals.is_empty());
    let eng = employee(&rig, "eng");
    assert_eq!(eng.permission, PermissionPolicy::EditInWorktree);
    assert!(eng.account_tools);

    // A lower value applies at once, with no proposal.
    let text = ok(
        &rig,
        "employee_define",
        json!({"slug": "eng", "permission": "read_only", "account_tools": false}),
    );
    assert!(!text.contains("Not applied yet"), "{text}");
    let eng = employee(&rig, "eng");
    assert_eq!(eng.permission, PermissionPolicy::ReadOnly);
    assert!(!eng.account_tools);
    assert!(rig.tower.floor_open(&rig.cwd).unwrap().proposals.is_empty());

    // `account_tools = true` alone is a proposal too. The operator refuses it.
    ok(
        &rig,
        "employee_define",
        json!({"slug": "eng", "account_tools": true}),
    );
    assert!(!employee(&rig, "eng").account_tools);
    let view = rig.tower.floor_open(&rig.cwd).unwrap();
    assert!(view.proposals[0].account_tools && view.proposals[0].permission.is_none());
    rig.tower.proposal_refuse(&rig.cwd, "eng").unwrap();
    assert!(!employee(&rig, "eng").account_tools);
    assert!(rig.tower.floor_open(&rig.cwd).unwrap().proposals.is_empty());
    assert!(rig.tower.proposal_refuse(&rig.cwd, "eng").is_err());

    // A new employee with a high policy starts with read_only and a proposal.
    ok(
        &rig,
        "employee_define",
        json!({"slug": "dev", "name": "Dana", "role": "Developer",
               "permission": "edit_in_worktree"}),
    );
    assert_eq!(employee(&rig, "dev").permission, PermissionPolicy::ReadOnly);
    let view = rig.tower.floor_open(&rig.cwd).unwrap();
    assert_eq!(view.proposals[0].slug, "dev");
    // The removal of the employee drops its proposal.
    ok(&rig, "employee_remove", json!({"slug": "dev"}));
    assert!(rig.tower.floor_open(&rig.cwd).unwrap().proposals.is_empty());
}
