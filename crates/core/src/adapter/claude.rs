//! The Claude Code adapter.
//!
//! Hooks come with `--settings <json>` (PROBED at gate 1 and step 0). Each hook command is the
//! text of the hook program, the same for all sessions and events. The event name is inside the
//! payload as `hook_event_name`.
//!
//! # The permission mapping (item N12, closed in M3 on 2026-11-21)
//!
//! | Policy | `--permission-mode` | Extra allow rules (the settings JSON) |
//! |---|---|---|
//! | `read-only` | `manual` | edits under `.swarm/reports/` |
//! | `ask-always` | `manual` | none |
//! | `edit-in-worktree`, floor is a git repository | `manual` | edits under `.swarm/worktrees/` and `.swarm/reports/` |
//! | `edit-in-worktree`, no repository | `acceptEdits` (as in M1) | none |
//!
//! Each employee also gets the rule `mcp__tower` and the rules of the floor from the app config
//! (not for `ask-always`). The deny rules for the files that the app reads stay for all.
//!
//! PROBED with `claude -p --model haiku` (Claude 2.1.330, evidence in
//! `/tmp/agent-tower-review/m3/probe/`): in `manual` mode, the rule `Edit(//abs/.swarm/worktrees/**)`
//! and the rule `Edit(./.swarm/worktrees/**)` each let the tools Write and Edit change a file
//! under that folder with no question. A file in the main checkout is not allowed (it asks). With
//! no allow rule, every edit is refused. A rule for `.swarm/worktrees/**` does not open
//! `.swarm/employees/` of the main floor. The deny rule for `.swarm/employees/**` still holds.
//!
//! `plan` is not used for `read-only`. In `plan` mode the agent writes a plan and then asks the
//! operator to leave the mode, so each CEO or Project Manager turn would end in a prompt. So
//! `read-only` is only as strong as the operator who answers each prompt in `manual` mode.
//! `acceptEdits` accepts file edits in any folder that the session can reach, not only in a
//! worktree; other actions still prompt.

use super::{
    AdapterError, CliAdapter, MCP_SERVER_NAME, MCP_TOKEN_ENV, McpAccess, Result, SpawnPlan,
    StartContext, check_cli_session_id, check_no_nul, hook_command_text, make_spec_with, non_empty,
};
use crate::env::CODE_MODE_ENV;
use crate::model::PermissionPolicy;
use std::ffi::OsString;
use std::path::Path;
use uuid::Uuid;

/// The events that the app listens to. `SubagentStop` is not here: spec 4.3 ignores it.
/// The tool events get the matcher `*`, as in the probes.
const HOOK_EVENTS: [(&str, bool); 8] = [
    ("SessionStart", false),
    ("UserPromptSubmit", false),
    ("PreToolUse", true),
    ("PostToolUse", true),
    ("PermissionRequest", true),
    ("Notification", false),
    ("Stop", false),
    ("SessionEnd", false),
];

pub struct ClaudeAdapter;

/// The `--permission-mode` value of a policy. `worktrees` is true when the floor is a git
/// repository (`StartContext::worktrees`). See the module text for the limits.
pub fn permission_mode(policy: PermissionPolicy, worktrees: bool) -> &'static str {
    match policy {
        PermissionPolicy::ReadOnly | PermissionPolicy::AskAlways => "manual",
        PermissionPolicy::EditInWorktree if worktrees => "manual",
        PermissionPolicy::EditInWorktree => "acceptEdits",
    }
}

/// The `--permission-mode` value of a start. With `claude_auto` (the setting "Claude auto mode")
/// the mode is `auto` for each policy but `ask-always`: the classifier of Claude decides each
/// action, and the operator gets a question only when it refuses to decide. PROBED on 2026-11-23
/// (Claude 2.1.330, `--model haiku --permission-mode auto`): the session starts with the line
/// `auto mode on` and with no extra dialog. In `auto` the policy `read-only` is not enforced by
/// questions: the role text and the deny rules are what holds the employee back.
pub fn session_permission_mode(ctx: &StartContext) -> &'static str {
    if ctx.claude_auto && ctx.employee.permission != PermissionPolicy::AskAlways {
        "auto"
    } else {
        permission_mode(ctx.employee.permission, ctx.worktrees)
    }
}

/// The JSON text for `--mcp-config`. The token is NOT in the text: Claude expands
/// `${TOWER_MCP_TOKEN}` in a header from the environment of the session (PROBED, Claude 2.1.330).
/// So the token is not in the argument list, which any process of the same user can read.
fn mcp_config_json(mcp: &McpAccess) -> String {
    let url = serde_json::Value::String(mcp.url.clone());
    format!(
        r#"{{"mcpServers":{{"{MCP_SERVER_NAME}":{{"type":"http","url":{url},"headers":{{"Authorization":"Bearer ${{{MCP_TOKEN_ENV}}}"}}}}}}}}"#
    )
}

/// The files that the app reads under `.swarm/` of the floor, as the path part of a rule. An
/// employee must not edit them: the start rule reads `employees/*.md` (the `manager` field
/// gives authority), and `floor.toml` holds the defaults. `reports/` and `worktrees/` are not
/// here: the employees write there (spec 4.9, 4.10).
const PROTECTED_SWARM_PATHS: [&str; 5] = [
    "floor.toml",
    ".gitignore",
    "employees/**",
    "assets/**",
    "state/**",
];

/// The deny rules for an employee session: the file tools of Claude (`Edit` is the rule for
/// every tool that edits a file: Edit, Write, MultiEdit, NotebookEdit; PROBED with `claude -p`,
/// 2.1.330) cannot change the protected files. Each file has two rules: the absolute path
/// (`//` is the root of the file system in a rule), and the path relative to the working
/// folder. The relative rule still holds when the absolute path has a character that a rule
/// reads as a pattern (`[`, `*`, `?`). `cwd` is the floor folder: a session starts in it.
///
/// Limits (NOT closed here): a shell command can still write these files. In the modes `manual`
/// and `acceptEdits` a shell command asks the operator first.
fn deny_rules(cwd: &Path) -> Vec<String> {
    let cwd = cwd.to_string_lossy();
    let root = cwd.trim_start_matches('/').trim_end_matches('/');
    PROTECTED_SWARM_PATHS
        .iter()
        .flat_map(|path| {
            [
                format!("Edit(//{root}/.swarm/{path})"),
                format!("Edit(./.swarm/{path})"),
            ]
        })
        .collect()
}

/// The allow rules for the edits that a policy may do with no question. `folder` is a folder
/// under `.swarm/` (`worktrees` or `reports`). Each folder has two rules, like the deny rules.
fn edit_allow_rules(cwd: &Path, folder: &str) -> Vec<String> {
    let cwd = cwd.to_string_lossy();
    let root = cwd.trim_start_matches('/').trim_end_matches('/');
    vec![
        format!("Edit(//{root}/.swarm/{folder}/**)"),
        format!("Edit(./.swarm/{folder}/**)"),
    ]
}

/// The allow list of a session with the MCP server: the server of the app, the edits of the
/// policy, and the rules of the floor (see the module text).
fn allow_rules(ctx: &StartContext) -> Vec<String> {
    let mut allow = vec![format!("mcp__{MCP_SERVER_NAME}")];
    match ctx.employee.permission {
        PermissionPolicy::ReadOnly => allow.extend(edit_allow_rules(&ctx.cwd, "reports")),
        PermissionPolicy::EditInWorktree if ctx.worktrees => {
            allow.extend(edit_allow_rules(&ctx.cwd, "worktrees"));
            allow.extend(edit_allow_rules(&ctx.cwd, "reports"));
        }
        PermissionPolicy::EditInWorktree | PermissionPolicy::AskAlways => {}
    }
    if ctx.employee.permission != PermissionPolicy::AskAlways {
        for rule in &ctx.floor_allow {
            if !allow.contains(rule) {
                allow.push(rule.clone());
            }
        }
    }
    allow
}

/// The JSON text for `--settings`: the hooks, and, with an MCP server, the allow rules
/// (`allow_rules`: the tools of the server `mcp__tower` with no prompt, the edits of the policy,
/// the rules of the floor) and the deny rules for the files under `.swarm/` (`deny_rules`). Key
/// order is fixed, so snapshots are exact.
fn settings_json(hook_command: &str, ctx: &StartContext) -> String {
    let with_mcp = ctx.mcp.is_some();
    let cwd = ctx.cwd.as_path();
    let command = serde_json::Value::String(hook_command.to_owned()).to_string();
    let entries: Vec<String> = HOOK_EVENTS
        .iter()
        .map(|(event, matcher)| {
            let matcher = if *matcher { r#""matcher":"*","# } else { "" };
            format!(
                r#""{event}":[{{{matcher}"hooks":[{{"type":"command","command":{command}}}]}}]"#
            )
        })
        .collect();
    let permissions = if with_mcp {
        let allow = serde_json::Value::from(allow_rules(ctx)).to_string();
        let deny = serde_json::Value::from(deny_rules(cwd)).to_string();
        format!(r#","permissions":{{"allow":{allow},"deny":{deny}}}"#)
    } else {
        String::new()
    };
    format!(r#"{{"hooks":{{{}}}{permissions}}}"#, entries.join(","))
}

/// The variable that turns the claude.ai connectors off (W spec C.6, PROBED in P6d, T-85).
pub const ACCOUNT_TOOLS_OFF_ENV: &str = "ENABLE_CLAUDEAI_MCP_SERVERS";

/// The variable that makes `tower-hook` ask the app for an answer on `PostToolUse` (W spec A.4,
/// DECISION A4: the hook path of a working Claude; D-7). Only Claude gets it: Codex acts on the
/// text of `additionalContext` 1 of 4 times (P5), so a Codex message goes by the paste. It is a
/// variable and not a part of the hook command, so the command text stays the same (G-10). The
/// same name is in `crates/hook/src/main.rs`.
pub const POST_TOOL_REPLY_ENV: &str = "TOWER_POST_TOOL_REPLY";

/// The variables that the options of the employee add to the environment of the child, never as
/// a shell string. "Code Mode" (task T-90): `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE=1` when on; off
/// gives no variable (`build_env` never copies it from the parent). The online tools of the
/// account (W1.4): off gives `ENABLE_CLAUDEAI_MCP_SERVERS=false`, so only the claude.ai
/// connectors go; the MCP servers of the operator and of the project stay. Each Claude session
/// also gets `POST_TOOL_REPLY_ENV`.
fn option_env(ctx: &StartContext) -> Vec<(OsString, OsString)> {
    let mut env = vec![(OsString::from(POST_TOOL_REPLY_ENV), OsString::from("1"))];
    if ctx.employee.code_mode {
        env.push((OsString::from(CODE_MODE_ENV), OsString::from("1")));
    }
    if !ctx.employee.account_tools {
        env.push((
            OsString::from(ACCOUNT_TOOLS_OFF_ENV),
            OsString::from("false"),
        ));
    }
    env
}

impl ClaudeAdapter {
    /// Start with a session ID that the caller chose. `start` uses a new random UUID.
    pub fn start_with_id(&self, ctx: &StartContext, session_id: &str) -> Result<SpawnPlan> {
        let uuid = Uuid::parse_str(session_id)
            .map_err(|_| AdapterError::BadCliSessionId(session_id.to_owned()))?;
        let id = uuid.hyphenated().to_string();
        let args = build_args(ctx, &["--session-id", &id])?;
        Ok(SpawnPlan {
            spec: make_spec_with(ctx, &ctx.programs.claude, args, option_env(ctx))?,
            cli_session_id: Some(id),
        })
    }
}

impl CliAdapter for ClaudeAdapter {
    fn start(&self, ctx: &StartContext) -> Result<SpawnPlan> {
        self.start_with_id(ctx, &Uuid::new_v4().to_string())
    }

    fn resume(&self, ctx: &StartContext, cli_session_id: &str) -> Result<SpawnPlan> {
        check_cli_session_id(cli_session_id)?;
        let args = build_args(ctx, &["--resume", cli_session_id])?;
        Ok(SpawnPlan {
            spec: make_spec_with(ctx, &ctx.programs.claude, args, option_env(ctx))?,
            cli_session_id: Some(cli_session_id.to_owned()),
        })
    }
}

fn build_args(ctx: &StartContext, session_args: &[&str]) -> Result<Vec<OsString>> {
    let hook_command = hook_command_text(&ctx.hook_program)?;
    let mut args: Vec<OsString> = session_args.iter().map(OsString::from).collect();
    if let Some(mcp) = &ctx.mcp {
        check_no_nul("the MCP url", &mcp.url)?;
        // `--mcp-config` takes a list of values. A flag must follow it, or the next positional
        // argument (the first message) would become a config. `--settings` always follows.
        args.push("--mcp-config".into());
        args.push(mcp_config_json(mcp).into());
    }
    args.push("--settings".into());
    args.push(settings_json(&hook_command, ctx).into());
    if ctx.floor_manager.is_some() {
        // The Floor Manager (W spec C.2, control 3, PROBED): no built-in tool, and no MCP server
        // but the server of the app (no claude.ai connector, no server of the operator).
        args.push("--strict-mcp-config".into());
        args.push("--tools=".into());
    }
    args.push("--permission-mode".into());
    args.push(session_permission_mode(ctx).into());
    if let Some(model) = non_empty(&ctx.employee.model) {
        check_no_nul("the model", model)?;
        args.push("--model".into());
        args.push(model.into());
    }
    if let Some(effort) = non_empty(&ctx.employee.effort) {
        check_no_nul("the effort", effort)?;
        args.push("--effort".into());
        args.push(effort.into());
    }
    if let Some(instructions) = non_empty(&ctx.instructions) {
        check_no_nul("the instructions", instructions)?;
        args.push("--append-system-prompt".into());
        args.push(instructions.into());
    }
    if let Some(message) = non_empty(&ctx.first_message) {
        check_no_nul("the first message", message)?;
        // `--` stops flag parsing, so a message that starts with `-` stays a message.
        if message.starts_with('-') {
            args.push("--".into());
        }
        args.push(message.into());
    }
    Ok(args)
}
