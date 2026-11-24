//! The OpenCode adapter. OpenCode gives access to the providers that have no CLI of their own,
//! for example the Z.AI Coding Plan (`zai-coding-plan/glm-5.4`).
//!
//! PROBED with OpenCode 1.19.6 on 2026-11-24 (a free model, the TUI in a pty):
//!
//! - **Config.** The variable `OPENCODE_CONFIG_CONTENT` holds a config as JSON text. OpenCode
//!   merges it with the config files of the operator, so the app changes no file of OpenCode.
//! - **Hooks.** OpenCode has no command hooks. It loads a plugin (a JavaScript file) and calls
//!   it for each event. The plugin of the app ([`PLUGIN_SOURCE`]) turns the events into the hook
//!   payloads of spec 4.3 and runs the hook program for each one, as the other CLIs do:
//!
//!   | OpenCode | Payload `hook_event_name` |
//!   |---|---|
//!   | 2.5 s after the plugin loads, if no turn started (the prompt takes input) | `SessionStart` |
//!   | `session.status` with `busy`, after an idle time | `UserPromptSubmit` |
//!   | `permission.asked`, `question.asked` | `PermissionRequest` |
//!   | `permission.replied`, `question.replied`, `question.rejected` | `PostToolUse` |
//!   | `session.idle` | `Stop` |
//!   | a blocked `Stop` whose message the plugin cannot send as a prompt | `Interrupt` |
//!
//!   Only the first session of the process counts. A session with a parent is a subagent, and
//!   its events are ignored (but its permission question is a question for the operator).
//! - **A message at the end of a turn.** The hook program answers a `Stop` with
//!   `{"decision":"block","reason":…}` when a message waits. The plugin then sends the reason
//!   as a prompt to the session (`client.session.promptAsync`), and the turn continues.
//! - **Instructions.** The plugin adds the text of `TOWER_INSTRUCTIONS` to the system prompt
//!   (the hook `experimental.chat.system.transform`).
//! - **MCP.** A remote server with the header `Authorization: Bearer {env:TOWER_MCP_TOKEN}`:
//!   OpenCode reads the token from the environment, so it is in no argument.
//! - **First message.** `--prompt=<text>` starts the first turn with no key. With `--session`
//!   OpenCode ignores `--prompt` (PROBED), so on a resume the message goes to the plugin in
//!   `TOWER_RESUME_PROMPT`, and the plugin sends it as a prompt to the session.
//! - **Session ID.** OpenCode makes the ID at the first prompt. It comes in the hook payloads
//!   (`session_id`), as for Codex. Resume: `--session <id>`.
//!
//! # The permission mapping
//!
//! | Policy | `edit` | `bash` |
//! |---|---|---|
//! | `read-only` | ask; allow under `.swarm/reports/` | allow |
//! | `edit-in-worktree` | allow | allow |
//! | `ask-always` | ask | ask |
//!
//! The files that the app reads under `.swarm/` are denied for each policy. OpenCode merges
//! these rules with the rules in the config files of the operator, and a rule of the operator
//! for a more specific pattern wins (for example `"rm *": "deny"` stays; with `ask-always`,
//! a command that the operator allowed by a rule does not ask). OpenCode has no
//! sandbox, so `bash: allow` is as open as Codex with `danger-full-access`. The effort of the
//! employee is not used: OpenCode has no flag for it.

use super::{
    AdapterError, CliAdapter, MCP_SERVER_NAME, MCP_TOKEN_ENV, Result, SpawnPlan, StartContext,
    check_cli_session_id, check_no_nul, make_spec_with, non_empty, path_str, require_absolute,
};
use crate::model::PermissionPolicy;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable with the config of the session, as JSON text.
pub const CONFIG_ENV: &str = "OPENCODE_CONFIG_CONTENT";
/// The variable with the absolute path of the hook program, for the plugin.
pub const HOOK_ENV: &str = "TOWER_HOOK";
/// The variable with the instructions of the session, for the plugin.
pub const INSTRUCTIONS_ENV: &str = "TOWER_INSTRUCTIONS";
/// A resume: the ID of the session, for the plugin.
pub const RESUME_SESSION_ENV: &str = "TOWER_RESUME_SESSION";
/// A resume: the first message, for the plugin.
pub const RESUME_PROMPT_ENV: &str = "TOWER_RESUME_PROMPT";
/// The file name of the plugin, in the folder of the hook socket.
pub const PLUGIN_FILE: &str = "opencode-tower-plugin.js";

/// The plugin that OpenCode loads. The app writes it to [`plugin_path`] before a start.
pub const PLUGIN_SOURCE: &str = include_str!("opencode_plugin.js");

/// Where the plugin file is: next to the hook socket, in the private folder of the app.
pub fn plugin_path(socket: &Path) -> PathBuf {
    socket
        .parent()
        .unwrap_or_else(|| Path::new("/"))
        .join(PLUGIN_FILE)
}

/// The same files as the deny rules of the Claude adapter.
const PROTECTED_SWARM_PATHS: [&str; 5] = [
    ".swarm/floor.toml",
    ".swarm/.gitignore",
    ".swarm/employees/**",
    ".swarm/assets/**",
    ".swarm/state/**",
];

pub struct OpencodeAdapter;

fn permission_json(policy: PermissionPolicy) -> Value {
    let (edit_default, bash) = match policy {
        PermissionPolicy::ReadOnly => ("ask", "allow"),
        PermissionPolicy::EditInWorktree => ("allow", "allow"),
        PermissionPolicy::AskAlways => ("ask", "ask"),
    };
    // OpenCode uses the last rule that matches. `serde_json` sorts the keys, and `*` sorts
    // before each path here (they start with `.`), so the path rules win over the default.
    let mut edit = serde_json::Map::new();
    edit.insert("*".into(), edit_default.into());
    if policy == PermissionPolicy::ReadOnly {
        edit.insert(".swarm/reports/**".into(), "allow".into());
    }
    for path in PROTECTED_SWARM_PATHS {
        edit.insert(path.into(), "deny".into());
    }
    // `bash` is an object and not a plain text: OpenCode merges an object with the rules of
    // the operator, and a plain text replaces them (PROBED with `opencode debug config`).
    json!({ "edit": edit, "bash": { "*": bash } })
}

fn config_json(ctx: &StartContext) -> Result<String> {
    let plugin = plugin_path(&ctx.socket);
    let plugin = path_str("the plugin path", &plugin)?;
    let mut config = json!({
        "plugin": [format!("file://{plugin}")],
        "autoupdate": false,
        "share": "disabled",
        "permission": permission_json(ctx.employee.permission),
    });
    if let Some(mcp) = &ctx.mcp {
        check_no_nul("the MCP url", &mcp.url)?;
        config["mcp"] = json!({
            MCP_SERVER_NAME: {
                "type": "remote",
                "url": mcp.url,
                "oauth": false,
                "headers": { "Authorization": format!("Bearer {{env:{MCP_TOKEN_ENV}}}") },
            }
        });
    }
    Ok(config.to_string())
}

fn plan(ctx: &StartContext, session: Option<&str>) -> Result<SpawnPlan> {
    let program = ctx
        .programs
        .opencode
        .as_deref()
        .ok_or(AdapterError::NoOpencode)?;
    require_absolute("the hook program", &ctx.hook_program)?;
    let mut args: Vec<OsString> = Vec::new();
    if let Some(id) = session {
        args.push("--session".into());
        args.push(id.into());
    }
    if let Some(model) = non_empty(&ctx.employee.model) {
        check_no_nul("the model", model)?;
        args.push("--model".into());
        args.push(model.into());
    }
    let mut env = Vec::new();
    if let Some(id) = session {
        env.push((OsString::from(RESUME_SESSION_ENV), OsString::from(id)));
    }
    if let Some(message) = non_empty(&ctx.first_message) {
        check_no_nul("the first message", message)?;
        if session.is_some() {
            env.push((OsString::from(RESUME_PROMPT_ENV), OsString::from(message)));
        } else {
            // `--prompt=<text>` keeps a message that starts with `-` a message.
            let mut arg = OsString::from("--prompt=");
            arg.push(message);
            args.push(arg);
        }
    }
    env.extend([
        (
            OsString::from(CONFIG_ENV),
            OsString::from(config_json(ctx)?),
        ),
        (
            OsString::from(HOOK_ENV),
            ctx.hook_program.clone().into_os_string(),
        ),
    ]);
    if let Some(instructions) = non_empty(&ctx.instructions) {
        check_no_nul("the instructions", instructions)?;
        env.push((
            OsString::from(INSTRUCTIONS_ENV),
            OsString::from(instructions),
        ));
    }
    Ok(SpawnPlan {
        spec: make_spec_with(ctx, program, args, env)?,
        cli_session_id: session.map(str::to_owned),
    })
}

impl CliAdapter for OpencodeAdapter {
    fn start(&self, ctx: &StartContext) -> Result<SpawnPlan> {
        plan(ctx, None)
    }

    fn resume(&self, ctx: &StartContext, cli_session_id: &str) -> Result<SpawnPlan> {
        check_cli_session_id(cli_session_id)?;
        plan(ctx, Some(cli_session_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deny_rules_come_after_the_default_rule() {
        let value = permission_json(PermissionPolicy::EditInWorktree);
        let text = value["edit"].to_string();
        let star = text.find("\"*\"").expect("the default rule");
        let deny = text.find(".swarm/employees/**").expect("a deny rule");
        assert!(star < deny, "{text}");
        assert_eq!(value["edit"]["*"], "allow");
        assert_eq!(value["edit"][".swarm/employees/**"], "deny");
        assert_eq!(value["bash"]["*"], "allow");
    }

    #[test]
    fn ask_always_asks_for_edits_and_commands() {
        let value = permission_json(PermissionPolicy::AskAlways);
        assert_eq!(value["edit"]["*"], "ask");
        assert_eq!(value["bash"]["*"], "ask");
    }

    #[test]
    fn read_only_lets_reports_pass() {
        let value = permission_json(PermissionPolicy::ReadOnly);
        assert_eq!(value["edit"]["*"], "ask");
        assert_eq!(value["edit"][".swarm/reports/**"], "allow");
    }

    #[test]
    fn the_plugin_is_next_to_the_socket() {
        assert_eq!(
            plugin_path(Path::new("/run/user/1000/agent-tower/hook.sock")),
            Path::new("/run/user/1000/agent-tower/opencode-tower-plugin.js")
        );
    }
}
