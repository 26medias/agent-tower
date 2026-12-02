//! The Codex adapter.
//!
//! Hooks come with `-c 'hooks.<Event>=[...]'`; the trust of the working folder comes with
//! `-c 'projects={"<cwd>"={trust_level="trusted"}}'` (the inline-table form; the dotted form
//! does not work). Codex has no flag for the session ID: it comes in the first hook event.
//!
//! Permission mapping (decision O7). Two cases, chosen by `StartContext::codex_sandbox` (the
//! EFFECTIVE state of this start: the setting "Codex sandbox" in Settings is "Automatic" by
//! default, and then the app tests the sandbox at each start; see `docs/spec.md` 4.7):
//!
//! - Off (option B): each policy that exists gets `-a on-request -s danger-full-access`. The CLI
//!   does not enforce `read-only` or `edit-in-worktree`; only the instructions limit the agent.
//! - On (option A, needs the AppArmor profile for `bwrap`; NOT run live, see `docs/spec.md` 4.7):
//!   `-a on-request` and a sandbox that the CLI enforces. An action outside the sandbox asks the
//!   operator (`PermissionRequest`).
//!
//!   | Policy | Sandbox flags |
//!   |---|---|
//!   | `read-only` | a permission profile that extends `:read-only`, and `write` only for `.swarm/reports` |
//!   | `edit-in-worktree`, git floor with worktrees | the same profile, with `read` for the floor folder, and `write` for `.swarm/worktrees`, `.swarm/reports`, `:slash_tmp` and `:tmpdir` |
//!   | `edit-in-worktree`, no git repository | a profile that extends `:workspace` (the floor folder is writable), with `read` for `.swarm/floor.toml`, `.swarm/employees`, `.swarm/assets` and `.swarm/state` |
//!
//!   The mode `-s workspace-write` always makes the working folder writable, and the session runs
//!   in the main checkout, so a git floor needs the profile: it is the only way to keep the main
//!   checkout read-only (PROBED with `codex debug prompt-input`, which renders the sandbox that
//!   Codex would use and starts no model). The profile is a beta feature of Codex. In a git
//!   floor the entry `read` for the floor folder is needed: `:slash_tmp` and `:tmpdir` are
//!   `write`, so a floor folder inside `/tmp` or `$TMPDIR` would be writable without it (the
//!   more specific entry wins; PROBED live on 2026-11-21 with `codex sandbox`). Without a git
//!   repository, `-s workspace-write` would leave the protected `.swarm` files writable (PROBED
//!   in the same way), so that case is a profile too.
//!
//! `ask-always` does not exist for Codex in either case: the adapter returns an error. `-a`
//! has `on-request` and `never` only. `approval_policy = "untrusted"` ends with "no longer
//! supported". `granular` only chooses which prompts may show; it does not ask before each action.
//!
//! Each `-c` value is TOML. The CLI uses the raw text when TOML parsing fails, so a wrong
//! escape does not always give an error. Text values use `toml_string`.

use super::{
    AdapterError, CliAdapter, MCP_SERVER_NAME, MCP_TOKEN_ENV, Result, SpawnPlan, StartContext,
    check_cli_session_id, check_no_nul, hook_command_text, make_spec, non_empty, path_str,
    toml_string,
};
use crate::model::PermissionPolicy;
use serde_json::Value;
use std::ffi::OsString;

/// The events that Codex has. `SessionEnd` and `Interrupt` fired in the step 0 probes.
///
/// Each event has the same hook definition: the command text only, with no `timeout` key (W spec
/// A.5, G-10). Codex stores the trust of a hook by its definition, so a change here gives each
/// Codex employee "Hooks need review" again. `tower-hook` decides inside which event asks the
/// app for an answer. The default time-out of Codex is more than 90 s (PROBED in P8, T-60), and
/// the longest wait of `tower-hook` is 20 s (a gate event), so no `timeout` key is needed.
const HOOK_EVENTS: [&str; 8] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PermissionRequest",
    "Stop",
    "Interrupt",
    "SessionEnd",
];

pub struct CodexAdapter;

/// The session ID of a Codex hook payload (`session_id`). Each Codex hook event has it; the
/// first one (`SessionStart`, at the first prompt) gives the ID that resume needs.
pub fn cli_session_id_from_event(event: &Value) -> Option<String> {
    event
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

/// One `-c` value for the hooks of one event.
fn hook_config(event: &str, hook_command: &str) -> String {
    format!(
        "hooks.{event}=[{{hooks=[{{type=\"command\",command={}}}]}}]",
        toml_string(hook_command)
    )
}

impl CliAdapter for CodexAdapter {
    fn start(&self, ctx: &StartContext) -> Result<SpawnPlan> {
        let mut args = build_args(ctx)?;
        push_message(&mut args, ctx)?;
        Ok(SpawnPlan {
            spec: make_spec(ctx, &ctx.programs.codex, args)?,
            cli_session_id: None,
        })
    }

    fn resume(&self, ctx: &StartContext, cli_session_id: &str) -> Result<SpawnPlan> {
        check_cli_session_id(cli_session_id)?;
        let mut args = build_args(ctx)?;
        args.push("resume".into());
        args.push(cli_session_id.into());
        push_message(&mut args, ctx)?;
        Ok(SpawnPlan {
            spec: make_spec(ctx, &ctx.programs.codex, args)?,
            cli_session_id: Some(cli_session_id.to_owned()),
        })
    }
}

/// The arguments before the subcommand and the prompt.
fn build_args(ctx: &StartContext) -> Result<Vec<OsString>> {
    if ctx.employee.permission == PermissionPolicy::AskAlways {
        return Err(AdapterError::AskAlwaysUnsupported);
    }
    let hook_command = hook_command_text(&ctx.hook_program)?;
    let cwd = path_str("the working folder", &ctx.cwd)?;
    check_no_nul("the working folder", cwd)?;

    let mut args: Vec<OsString> = vec!["--no-daemon".into()];
    for event in HOOK_EVENTS {
        push_config(&mut args, hook_config(event, &hook_command));
    }
    push_config(
        &mut args,
        format!(
            "projects={{{}={{trust_level=\"trusted\"}}}}",
            toml_string(cwd)
        ),
    );
    push_config(&mut args, "check_for_update_on_startup=false".to_owned());
    if let Some(mcp) = &ctx.mcp {
        check_no_nul("the MCP url", &mcp.url)?;
        // The token is not in the arguments: Codex reads it from the environment variable.
        // `default_tools_approval_mode="approve"` stops the question before each tool call.
        push_config(
            &mut args,
            format!(
                "mcp_servers.{MCP_SERVER_NAME}.url={}",
                toml_string(&mcp.url)
            ),
        );
        push_config(
            &mut args,
            format!(
                "mcp_servers.{MCP_SERVER_NAME}.bearer_token_env_var={}",
                toml_string(MCP_TOKEN_ENV)
            ),
        );
        push_config(
            &mut args,
            format!("mcp_servers.{MCP_SERVER_NAME}.default_tools_approval_mode=\"approve\""),
        );
    }
    if let Some(instructions) = non_empty(&ctx.instructions) {
        check_no_nul("the instructions", instructions)?;
        push_config(
            &mut args,
            format!("developer_instructions={}", toml_string(instructions)),
        );
    }
    if let Some(model) = non_empty(&ctx.employee.model) {
        check_no_nul("the model", model)?;
        args.push("-m".into());
        args.push(model.into());
    }
    if let Some(effort) = non_empty(&ctx.employee.effort) {
        check_no_nul("the effort", effort)?;
        push_config(
            &mut args,
            format!("model_reasoning_effort={}", toml_string(effort)),
        );
    }
    // The online tools of the account (W spec C.6, PROBED in P6d, T-85). Off: no app of the
    // ChatGPT account and no plugin of the account. Not `features.plugins=false`: that also turns
    // off the operator's own plugins.
    if ctx.floor_manager.is_some() {
        // The Floor Manager (W spec C.2, PROBED in P6c, T-77): no plugin and no app of the
        // ChatGPT account, so `/mcp` lists only `codex_tui` and the server of the app.
        push_config(&mut args, "features.plugins=false".to_owned());
        push_config(&mut args, "features.apps=false".to_owned());
    } else if !ctx.employee.account_tools {
        push_config(&mut args, "features.apps=false".to_owned());
        push_config(&mut args, "plugins._default.enabled=false".to_owned());
    }
    push_permissions(&mut args, ctx, cwd);
    Ok(args)
}

/// The name of the permission profile that the adapter defines with `-c`. A profile of the
/// operator in `~/.codex/config.toml` with the same name would be replaced for the session.
pub const PROFILE_NAME: &str = "agent_tower";

/// The approval flags and the sandbox flags of the policy (see the module text). `cwd` is the
/// working folder, which is the floor folder.
fn push_permissions(args: &mut Vec<OsString>, ctx: &StartContext, cwd: &str) {
    args.push("-a".into());
    args.push("on-request".into());
    if !ctx.codex_sandbox {
        args.push("-s".into());
        args.push("danger-full-access".into());
        return;
    }
    let cwd = cwd.trim_end_matches('/');
    let reports = format!("{cwd}/.swarm/reports");
    let worktrees = format!("{cwd}/.swarm/worktrees");
    match ctx.employee.permission {
        PermissionPolicy::ReadOnly => push_profile(args, ":read-only", &[(&reports, "write")]),
        PermissionPolicy::EditInWorktree if ctx.worktrees => push_profile(
            args,
            ":read-only",
            &[
                // The main checkout stays read-only also when it is inside `/tmp` or `$TMPDIR`.
                (cwd, "read"),
                (&reports, "write"),
                (&worktrees, "write"),
                (":slash_tmp", "write"),
                (":tmpdir", "write"),
            ],
        ),
        PermissionPolicy::EditInWorktree => {
            // No git repository: the floor folder is the workspace. The files that the app
            // owns stay read-only, as the Claude settings deny them (a folder that does not
            // exist is no problem for the CLI).
            let protected: Vec<String> = PROTECTED_SWARM_PATHS
                .iter()
                .map(|each| format!("{cwd}/.swarm/{each}"))
                .collect();
            let entries: Vec<(&str, &str)> = protected
                .iter()
                .map(|each| (each.as_str(), "read"))
                .collect();
            push_profile(args, ":workspace", &entries);
        }
        // `build_args` refuses `ask-always` before it gets here.
        PermissionPolicy::AskAlways => {}
    }
}

/// The files and folders under `.swarm/` that the app owns. A Codex employee must not write
/// them (the Claude settings deny the file tools for the same names).
const PROTECTED_SWARM_PATHS: [&str; 4] = ["floor.toml", "employees", "assets", "state"];

/// A permission profile that starts from `extends` (`:read-only`: the file system is readable;
/// `:workspace`: the working folder is writable too) and sets the access of the listed paths. A
/// path or a special token is a key of the `filesystem` table. Without `extends`, Codex does not
/// read the project files through the sandbox.
fn push_profile(args: &mut Vec<OsString>, extends: &str, writes: &[(&str, &str)]) {
    push_config(
        args,
        format!("default_permissions={}", toml_string(PROFILE_NAME)),
    );
    push_config(
        args,
        format!(
            "permissions.{PROFILE_NAME}.extends={}",
            toml_string(extends)
        ),
    );
    let entries: Vec<String> = writes
        .iter()
        .map(|(path, access)| format!("{}={}", toml_string(path), toml_string(access)))
        .collect();
    push_config(
        args,
        format!(
            "permissions.{PROFILE_NAME}.filesystem={{{}}}",
            entries.join(",")
        ),
    );
}

fn push_config(args: &mut Vec<OsString>, value: String) {
    args.push("-c".into());
    args.push(value.into());
}

fn push_message(args: &mut Vec<OsString>, ctx: &StartContext) -> Result<()> {
    if let Some(message) = non_empty(&ctx.first_message) {
        check_no_nul("the first message", message)?;
        // `--` stops flag parsing, so a message that starts with `-` stays a message.
        if message.starts_with('-') {
            args.push("--".into());
        }
        args.push(message.into());
    }
    Ok(())
}
