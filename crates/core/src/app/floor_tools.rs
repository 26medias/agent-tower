//! The tools of the scope "floor" (W spec C.2, plan W1.13), and the raises that wait for the
//! operator (test R-6).
//!
//! - The Floor Manager has a token of the scope "floor" (`bus::Scope`). With it, the app accepts
//!   only `floor_get`, `floor_configure`, `project_list`, `employee_list`, `employee_define`,
//!   `employee_remove` and the three look tools. The scope check is in `call_tool`.
//! - The tools take a `project`. Before the projects of Part B, a floor has one project,
//!   [`MAIN_PROJECT`] (`docs/plan-v1.md` section 1a: "the argument has one value").
//! - A raise is a policy with fewer prompts, or `account_tools` from false to true. A change of
//!   the manager or of the role text of an employee that exists is also a proposal (T-123): the
//!   role text is the instructions of the employee, and the manager decides who gives it work.
//!   The Floor Manager cannot apply a proposal. The app keeps the old value in the employee file
//!   and stores a [`Proposal`]. The operator accepts or refuses it in the employee form. A lower
//!   value applies at once. A new employee gets its manager and its role text at once (it starts
//!   with the policy `read_only`).
//! - The Floor Manager cannot change or remove `ceo` and `pm` (T-123): the operator changes these
//!   two in the employee form.
//! - The proposals are in memory only. A restart of the app drops them, and the employee keeps
//!   its old values (the safe side).

use super::bus::{FLOOR_ONLY_TOOLS, Identity, Scope};
use super::{
    FLOOR_MANAGER_SLUG, FloorHandle, FloorView, Result, TowerCore, TowerError, locked, now_ms,
    other, reload,
};
use crate::model::{CliKind, Employee, FloorDefaults, PermissionPolicy};
use serde_json::{Value, json};
use std::sync::Arc;

/// The slug of the one project of a floor before Part B (W spec B.4: the first project of each
/// floor has the slug `main`).
pub const MAIN_PROJECT: &str = "main";

/// The policy that a new employee of the Floor Manager has until the operator accepts a raise.
/// Each CLI accepts it (`ask_always` is refused for Codex, spec 4.7).
const NEW_EMPLOYEE_POLICY: PermissionPolicy = PermissionPolicy::ReadOnly;

/// A policy raise: the policy in the employee file now, and the proposed policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyRaise {
    pub from: PermissionPolicy,
    pub to: PermissionPolicy,
}

/// A change of the manager of an employee: the manager in the employee file now, and the
/// proposed one. `None`: no manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagerChange {
    pub from: Option<String>,
    pub to: Option<String>,
}

/// The changes that the Floor Manager proposed for one employee. They wait for the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub slug: String,
    /// A policy with fewer prompts. `None`: no policy raise.
    pub permission: Option<PolicyRaise>,
    /// `account_tools` from false to true.
    pub account_tools: bool,
    /// A new manager. `None`: no change.
    pub manager: Option<ManagerChange>,
    /// A new role text. `None`: no change.
    pub role_text: Option<String>,
    /// The time of the last change, in Unix milliseconds.
    pub at: i64,
}

impl Proposal {
    fn is_empty(&self) -> bool {
        self.permission.is_none()
            && !self.account_tools
            && self.manager.is_none()
            && self.role_text.is_none()
    }
}

/// The employees that only the operator changes (in the employee form).
const OPERATOR_ONLY: [&str; 2] = ["ceo", "pm"];

fn check_not_operator_only(slug: &str) -> std::result::Result<(), String> {
    if OPERATOR_ONLY.contains(&slug) {
        return Err(format!(
            "Refused: the Floor Manager cannot change or remove \"ceo\" and \"pm\". The operator changes these two in the employee form."
        ));
    }
    Ok(())
}

/// The order of the policies, from the most prompts to the fewest. A higher rank is a raise.
fn rank(policy: PermissionPolicy) -> u8 {
    match policy {
        PermissionPolicy::AskAlways => 0,
        PermissionPolicy::ReadOnly => 1,
        PermissionPolicy::EditInWorktree => 2,
    }
}

/// The name of a policy in the tools (the names of spec 4.7).
fn policy_name(policy: PermissionPolicy) -> &'static str {
    match policy {
        PermissionPolicy::AskAlways => "ask_always",
        PermissionPolicy::ReadOnly => "read_only",
        PermissionPolicy::EditInWorktree => "edit_in_worktree",
    }
}

fn parse_policy(text: &str) -> std::result::Result<PermissionPolicy, String> {
    match text.trim().replace('-', "_").as_str() {
        "ask_always" => Ok(PermissionPolicy::AskAlways),
        "read_only" => Ok(PermissionPolicy::ReadOnly),
        "edit_in_worktree" => Ok(PermissionPolicy::EditInWorktree),
        _ => Err(format!(
            "The policy \"{text}\" is not known. Use \"ask_always\", \"read_only\" or \"edit_in_worktree\"."
        )),
    }
}

fn parse_cli(text: &str) -> std::result::Result<CliKind, String> {
    CliKind::parse(text.trim()).ok_or_else(|| {
        format!("The CLI \"{text}\" is not known. Use \"claude\", \"codex\" or \"opencode\".")
    })
}

/// A text argument: `None` when it is missing or null, an error when it is not a text.
fn text(args: &Value, key: &str) -> std::result::Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(format!("The argument \"{key}\" must be a text.")),
    }
}

/// A text argument where an empty text means "none".
fn optional(args: &Value, key: &str) -> std::result::Result<Option<Option<String>>, String> {
    Ok(text(args, key)?.map(|value| {
        let value = value.trim().to_owned();
        (!value.is_empty()).then_some(value)
    }))
}

fn boolean(args: &Value, key: &str) -> std::result::Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(format!("The argument \"{key}\" must be true or false.")),
    }
}

/// Check the argument `project`: missing, or the one project of the floor.
fn check_project(args: &Value) -> std::result::Result<(), String> {
    match text(args, "project")? {
        None => Ok(()),
        Some(project) if project.trim() == MAIN_PROJECT => Ok(()),
        Some(project) => Err(format!(
            "There is no project \"{project}\". This floor has one project, \"{MAIN_PROJECT}\"."
        )),
    }
}

fn proposal_json(proposal: &Proposal) -> Value {
    json!({
        "permission": proposal.permission.map(|raise| json!({
            "from": policy_name(raise.from),
            "to": policy_name(raise.to),
        })),
        "account_tools": proposal.account_tools,
        "manager": proposal.manager.as_ref().map(|change| json!({
            "from": change.from,
            "to": change.to,
        })),
        "role_text": proposal.role_text,
    })
}

impl TowerCore {
    /// The scope of the token of a new session of `slug`.
    pub(super) fn scope_of(&self, slug: &str) -> Scope {
        let test_slug = locked(&self.test_hooks.floor_scope_slug).clone();
        if slug == FLOOR_MANAGER_SLUG || test_slug.as_deref() == Some(slug) {
            Scope::Floor
        } else {
            Scope::Employee
        }
    }

    /// The floor of the caller of a look tool. An employee must still be in the team; the Floor
    /// Manager is not in the team.
    pub(super) fn caller_floor(
        &self,
        who: &Identity,
    ) -> std::result::Result<Arc<FloorHandle>, String> {
        match who.scope {
            Scope::Employee => self.task_actor(who).map(|(floor, _team, _actor)| floor),
            Scope::Floor => self.floor_handle(&who.path).map_err(|e| e.to_string()),
        }
    }

    /// The floor of a tool of [`FLOOR_ONLY_TOOLS`], read again from the disk.
    fn floor_for_tool(&self, who: &Identity) -> std::result::Result<Arc<FloorHandle>, String> {
        debug_assert_eq!(who.scope, Scope::Floor, "{FLOOR_ONLY_TOOLS:?}");
        let floor = self.floor_handle(&who.path).map_err(|e| e.to_string())?;
        reload(&floor).map_err(|e| e.to_string())?;
        Ok(floor)
    }

    /// `floor_get`.
    pub(super) fn tool_floor_get(&self, who: &Identity) -> std::result::Result<String, String> {
        let floor = self.floor_for_tool(who)?;
        let (name, brand, defaults) = {
            let store = locked(&floor.store);
            let file = store.floor();
            (file.name.clone(), file.brand.clone(), file.defaults.clone())
        };
        let team = self.team_of(&floor)?;
        serde_json::to_string_pretty(&json!({
            "name": name,
            "description": brand.description,
            "defaults": {
                "cli": defaults.cli.map(CliKind::as_str),
                "model": defaults.model,
                "effort": defaults.effort,
                "permission": defaults.permission.map(policy_name),
            },
            "projects": [{"slug": MAIN_PROJECT, "name": name, "state": "active"}],
            "employees": team.len(),
        }))
        .map_err(|e| e.to_string())
    }

    /// `floor_configure`: the defaults CLI, model and effort. Not the default policy.
    pub(super) fn tool_floor_configure(
        &self,
        who: &Identity,
        args: &Value,
    ) -> std::result::Result<String, String> {
        if args.get("permission").is_some_and(|value| !value.is_null()) {
            return Err(
                "This tool does not change the default policy. The operator sets it in the floor settings."
                    .to_owned(),
            );
        }
        let cli = optional(args, "cli")?;
        let model = optional(args, "model")?;
        let effort = optional(args, "effort")?;
        if cli.is_none() && model.is_none() && effort.is_none() {
            return Err("Give the argument \"cli\", \"model\" or \"effort\".".to_owned());
        }
        let floor = self.floor_for_tool(who)?;
        let mut defaults: FloorDefaults = locked(&floor.store).floor().defaults.clone();
        if let Some(cli) = cli {
            defaults.cli = cli.as_deref().map(parse_cli).transpose()?;
        }
        if let Some(model) = model {
            defaults.model = model;
        }
        if let Some(effort) = effort {
            defaults.effort = effort;
        }
        let view = self
            .floor_defaults_set(&floor.path, defaults)
            .map_err(|e| e.to_string())?;
        Ok(format!(
            "The defaults of the floor for new employees are now: CLI {}, model {}, effort {}.",
            view.defaults.cli.map_or("(none)", CliKind::as_str),
            view.defaults.model.as_deref().unwrap_or("(none)"),
            view.defaults.effort.as_deref().unwrap_or("(none)"),
        ))
    }

    /// `project_list`.
    pub(super) fn tool_project_list(&self, who: &Identity) -> std::result::Result<String, String> {
        let floor = self.floor_for_tool(who)?;
        let name = locked(&floor.store).floor().name.clone();
        serde_json::to_string_pretty(
            &json!([{"slug": MAIN_PROJECT, "name": name, "state": "active"}]),
        )
        .map_err(|e| e.to_string())
    }

    /// `employee_list(project)`.
    pub(super) fn tool_employee_list(
        &self,
        who: &Identity,
        args: &Value,
    ) -> std::result::Result<String, String> {
        check_project(args)?;
        let floor = self.floor_for_tool(who)?;
        let team = self.team_of(&floor)?;
        let proposals = locked(&floor.proposals).clone();
        let rows: Vec<Value> = team
            .iter()
            .map(|e| {
                json!({
                    "slug": e.slug,
                    "name": e.name,
                    "role": e.role,
                    "manager": e.manager,
                    "cli": e.cli.as_str(),
                    "model": e.model,
                    "effort": e.effort,
                    "permission": policy_name(e.permission),
                    "account_tools": e.account_tools,
                    "live": self.live_of(&floor.path, &e.slug).is_some(),
                    "proposal": proposals.get(&e.slug).map(proposal_json),
                    "role_text": e.role_text,
                })
            })
            .collect();
        serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())
    }

    /// `employee_define(project, ...)`: add or change an employee. A raise becomes a proposal.
    pub(super) fn tool_employee_define(
        &self,
        who: &Identity,
        args: &Value,
    ) -> std::result::Result<String, String> {
        check_project(args)?;
        let slug = text(args, "slug")?
            .map(|slug| slug.trim().to_owned())
            .filter(|slug| !slug.is_empty())
            .ok_or("The argument \"slug\" is missing. It must be a text.")?;
        check_not_operator_only(&slug)?;
        let name = optional(args, "name")?;
        let role = optional(args, "role")?;
        let manager = optional(args, "manager")?;
        let cli = optional(args, "cli")?
            .flatten()
            .map(|cli| parse_cli(&cli))
            .transpose()?;
        let model = optional(args, "model")?;
        let effort = optional(args, "effort")?;
        let permission = optional(args, "permission")?
            .flatten()
            .map(|policy| parse_policy(&policy))
            .transpose()?;
        let account_tools = boolean(args, "account_tools")?;
        let role_text = text(args, "role_text")?;

        let floor = self.floor_for_tool(who)?;
        let team = self.team_of(&floor)?;
        let existing = team.iter().find(|e| e.slug == slug).cloned();
        let mut employee = match &existing {
            Some(employee) => employee.clone(),
            None => {
                let defaults = locked(&floor.store).floor().defaults.clone();
                Employee {
                    name: name.clone().flatten().ok_or(
                        "A new employee needs the argument \"name\". It must not be empty.",
                    )?,
                    slug: slug.clone(),
                    role: role.clone().flatten().ok_or(
                        "A new employee needs the argument \"role\". It must not be empty.",
                    )?,
                    manager: None,
                    cli: defaults.cli.unwrap_or(CliKind::Claude),
                    model: None,
                    effort: None,
                    code_mode: false,
                    account_tools: false,
                    staff: false,
                    permission: NEW_EMPLOYEE_POLICY,
                    role_text: String::new(),
                }
            }
        };
        if let Some(name) = name {
            employee.name = name.ok_or("The name must not be empty.")?;
        }
        if let Some(role) = role {
            employee.role = role.ok_or("The role must not be empty.")?;
        }
        // A change of the manager or of the role text of an employee that exists is a proposal.
        let manager_given = manager.is_some();
        let mut manager_change = None;
        if let Some(manager) = manager {
            if let Some(boss) = &manager {
                if *boss == slug {
                    return Err("An employee cannot be its own manager.".to_owned());
                }
                if !team.iter().any(|e| e.slug == *boss) {
                    return Err(format!(
                        "There is no employee \"{boss}\" in this project. Call employee_list."
                    ));
                }
            }
            if existing.is_none() {
                employee.manager = manager;
            } else if manager != employee.manager {
                manager_change = Some(ManagerChange {
                    from: employee.manager.clone(),
                    to: manager,
                });
            }
        }
        if let Some(cli) = cli {
            employee.cli = cli;
        }
        if let Some(model) = model {
            employee.model = model;
        }
        if let Some(effort) = effort {
            employee.effort = effort;
        }
        let role_text_given = role_text.is_some();
        let mut role_text_change = None;
        if let Some(role_text) = role_text {
            if existing.is_none() {
                employee.role_text = role_text;
            } else if role_text != employee.role_text {
                role_text_change = Some(role_text);
            }
        }

        // The raises (W spec C.2, C.6; test R-6). The file keeps the old value.
        let old_policy = employee.permission;
        let mut policy_raise = None;
        if let Some(wanted) = permission {
            if rank(wanted) > rank(old_policy) {
                policy_raise = Some(PolicyRaise {
                    from: old_policy,
                    to: wanted,
                });
            } else {
                employee.permission = wanted;
            }
        }
        let mut tools_note = None;
        let mut tools_raise = None;
        if let Some(wanted) = account_tools {
            if !wanted {
                employee.account_tools = false;
                tools_raise = Some(false);
            } else if employee.cli == CliKind::Opencode {
                tools_note = Some(
                    "account_tools stays false: it is not checked yet for OpenCode.".to_owned(),
                );
            } else if !employee.account_tools {
                tools_raise = Some(true);
            }
        }

        let display = employee.name.clone();
        self.employee_save(&floor.path, employee)
            .map_err(|e| e.to_string())?;

        // The proposal of this employee. An argument that is not given keeps its part.
        let proposal = {
            let mut proposals = locked(&floor.proposals);
            let mut proposal = proposals.remove(&slug).unwrap_or(Proposal {
                slug: slug.clone(),
                permission: None,
                account_tools: false,
                manager: None,
                role_text: None,
                at: 0,
            });
            if permission.is_some() {
                proposal.permission = policy_raise;
            }
            if manager_given {
                proposal.manager = manager_change;
            }
            if role_text_given {
                proposal.role_text = role_text_change;
            }
            if let Some(raise) = tools_raise {
                proposal.account_tools = raise;
            }
            if account_tools == Some(true) && tools_note.is_some() {
                proposal.account_tools = false;
            }
            proposal.at = now_ms();
            if proposal.is_empty() {
                None
            } else {
                proposals.insert(slug.clone(), proposal.clone());
                Some(proposal)
            }
        };
        self.notifier.floor_changed(&floor.path);

        let verb = if existing.is_some() {
            "Changed"
        } else {
            "Added"
        };
        let mut answer = vec![format!(
            "{verb} {display} ({slug}). It applies at the next start of a session of {display}."
        )];
        if let Some(note) = tools_note {
            answer.push(note);
        }
        if let Some(proposal) = &proposal {
            let mut parts = Vec::new();
            if let Some(raise) = proposal.permission {
                parts.push(format!(
                    "the policy {} (now {})",
                    policy_name(raise.to),
                    policy_name(raise.from)
                ));
            }
            if proposal.account_tools {
                parts.push("account_tools true (now false)".to_owned());
            }
            if let Some(change) = &proposal.manager {
                let name =
                    |slug: &Option<String>| slug.clone().unwrap_or_else(|| "none".to_owned());
                parts.push(format!(
                    "the manager {} (now {})",
                    name(&change.to),
                    name(&change.from)
                ));
            }
            if proposal.role_text.is_some() {
                parts.push("the new role text".to_owned());
            }
            answer.push(format!(
                "Not applied yet: {}. The operator accepts or refuses this proposal in the employee form.",
                parts.join(" and ")
            ));
        }
        Ok(answer.join(" "))
    }

    /// `employee_remove(project, slug)`. Refused with a live session (test R-4) and with waiting
    /// messages (`employee_remove`).
    pub(super) fn tool_employee_remove(
        &self,
        who: &Identity,
        args: &Value,
    ) -> std::result::Result<String, String> {
        check_project(args)?;
        let slug = text(args, "slug")?
            .map(|slug| slug.trim().to_owned())
            .filter(|slug| !slug.is_empty())
            .ok_or("The argument \"slug\" is missing. It must be a text.")?;
        check_not_operator_only(&slug)?;
        let floor = self.floor_for_tool(who)?;
        let team = self.team_of(&floor)?;
        if !team.iter().any(|e| e.slug == slug) {
            return Err(format!(
                "There is no employee \"{slug}\" in this project. Call employee_list."
            ));
        }
        self.employee_remove(&floor.path, &slug)
            .map_err(|e| e.to_string())?;
        Ok(format!("Removed the employee {slug}."))
    }

    // ---- the operator ----

    /// Accept the proposal of an employee: the proposed values go into its employee file.
    pub fn proposal_accept(&self, path: &std::path::Path, slug: &str) -> Result<FloorView> {
        let floor = self.floor_handle(path)?;
        reload(&floor)?;
        let proposal = locked(&floor.proposals)
            .get(slug)
            .cloned()
            .ok_or_else(|| no_proposal(slug))?;
        let team = self.team_of(&floor).map_err(other)?;
        let mut employee = team
            .iter()
            .find(|e| e.slug == slug)
            .cloned()
            .ok_or_else(|| no_proposal(slug))?;
        if let Some(raise) = proposal.permission {
            employee.permission = raise.to;
        }
        if proposal.account_tools {
            employee.account_tools = true;
        }
        if let Some(change) = &proposal.manager {
            if let Some(boss) = &change.to {
                if !team.iter().any(|e| e.slug == *boss) {
                    return Err(TowerError::Refused(format!(
                        "the proposed manager \"{boss}\" is not in the team any more. Refuse the proposal."
                    )));
                }
            }
            employee.manager = change.to.clone();
        }
        if let Some(text) = &proposal.role_text {
            employee.role_text = text.clone();
        }
        self.employee_save(&floor.path, employee)?;
        locked(&floor.proposals).remove(slug);
        self.notifier.floor_changed(&floor.path);
        self.floor_view(&floor)
    }

    /// Refuse the proposal of an employee. The employee file does not change.
    pub fn proposal_refuse(&self, path: &std::path::Path, slug: &str) -> Result<FloorView> {
        let floor = self.floor_handle(path)?;
        if locked(&floor.proposals).remove(slug).is_none() {
            return Err(no_proposal(slug));
        }
        self.notifier.floor_changed(&floor.path);
        self.floor_view(&floor)
    }
}

fn no_proposal(slug: &str) -> TowerError {
    TowerError::Refused(format!("there is no proposal for the employee \"{slug}\"."))
}
