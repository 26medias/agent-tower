//! The start flags of the Floor Manager (W spec C.2, test R-7, the CLI part): Claude has no
//! built-in tool and only the MCP server of the app; Codex has no plugin and no app of the
//! ChatGPT account and no Codex sandbox; each CLI has its private home in the start folder.

mod adapter_support;

use adapter_support::{args_text, fixed_ctx};
use std::ffi::OsStr;
use std::path::PathBuf;
use tower_core::adapter::{
    ClaudeAdapter, CliAdapter, CodexAdapter, McpAccess, OpencodeAdapter, StartContext,
};
use tower_core::model::{CliKind, PermissionPolicy};

const START: &str = "/home/op/.config/dev.agenttower.app/floor-manager/ab12";

fn fm_ctx(cli: CliKind) -> StartContext {
    let mut ctx = fixed_ctx(cli, PermissionPolicy::ReadOnly);
    ctx.mcp = Some(McpAccess {
        url: "http://127.0.0.1:41234/mcp".into(),
        token: "secret".into(),
    });
    ctx.cwd = PathBuf::from(START);
    ctx.floor_manager = Some(PathBuf::from(START));
    if cli == CliKind::Opencode {
        ctx.programs.opencode = Some(PathBuf::from("/opt/opencode/bin/opencode"));
    }
    ctx
}

fn env_of(spec: &tower_core::pty::SpawnSpec, name: &str) -> Option<String> {
    spec.env
        .get(OsStr::new(name))
        .map(|v| v.to_string_lossy().into_owned())
}

#[test]
fn r7_a_claude_floor_manager_has_no_tool_and_only_the_mcp_server_of_the_app() {
    let plan = ClaudeAdapter.start(&fm_ctx(CliKind::Claude)).unwrap();
    let args = args_text(&plan.spec.args);
    assert!(args.contains(&"--tools=".to_owned()), "{args:?}");
    assert!(args.contains(&"--strict-mcp-config".to_owned()), "{args:?}");
    assert!(args.contains(&"--mcp-config".to_owned()));
    assert_eq!(
        env_of(&plan.spec, "CLAUDE_CONFIG_DIR").as_deref(),
        Some(format!("{START}/claude").as_str())
    );
    // An employee does not get them.
    let plan = ClaudeAdapter
        .start(&fixed_ctx(CliKind::Claude, PermissionPolicy::ReadOnly))
        .unwrap();
    let args = args_text(&plan.spec.args);
    assert!(!args.iter().any(|a| a.starts_with("--tools")));
    assert!(!args.contains(&"--strict-mcp-config".to_owned()));
    assert_eq!(env_of(&plan.spec, "CLAUDE_CONFIG_DIR"), None);
}

#[test]
fn r7_a_codex_floor_manager_has_no_plugin_no_app_and_no_codex_sandbox() {
    let plan = CodexAdapter.start(&fm_ctx(CliKind::Codex)).unwrap();
    let args = args_text(&plan.spec.args);
    let configs: Vec<&str> = args
        .windows(2)
        .filter(|w| w[0] == "-c")
        .map(|w| w[1].as_str())
        .collect();
    assert!(configs.contains(&"features.plugins=false"), "{configs:?}");
    assert!(configs.contains(&"features.apps=false"), "{configs:?}");
    assert!(
        args.windows(2)
            .any(|w| w[0] == "-s" && w[1] == "danger-full-access"),
        "{args:?}"
    );
    assert_eq!(
        env_of(&plan.spec, "CODEX_HOME").as_deref(),
        Some(format!("{START}/codex").as_str())
    );
    // The start folder is the trusted project of Codex.
    assert!(
        configs
            .iter()
            .any(|c| c.contains(START) && c.contains("trusted"))
    );
}

#[test]
fn an_opencode_floor_manager_has_its_xdg_folders_in_the_start_folder() {
    let plan = OpencodeAdapter.start(&fm_ctx(CliKind::Opencode)).unwrap();
    assert_eq!(
        env_of(&plan.spec, "XDG_CONFIG_HOME").as_deref(),
        Some(format!("{START}/opencode/config").as_str())
    );
    assert_eq!(
        env_of(&plan.spec, "XDG_DATA_HOME").as_deref(),
        Some(format!("{START}/opencode/data").as_str())
    );
}

/// The Floor Manager gets an allow-list of the parent environment: no agent socket, no session
/// bus, no runtime folder, no token. The values of the app still come. An employee keeps the
/// full parent environment.
#[test]
fn a_floor_manager_gets_only_the_allowed_parent_variables() {
    let parent: Vec<(&str, &str)> = vec![
        ("HOME", "/home/op"),
        ("LANG", "C.UTF-8"),
        ("LC_TIME", "en_GB.UTF-8"),
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("TZ", "UTC"),
        ("USER", "op"),
        ("LOGNAME", "op"),
        ("SHELL", "/bin/bash"),
        ("SSH_AUTH_SOCK", "/run/user/1000/ssh-agent"),
        ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
        ("XDG_RUNTIME_DIR", "/run/user/1000"),
        ("GITHUB_TOKEN", "ghp_secret"),
        ("GH_TOKEN", "ghp_secret"),
        ("AWS_SECRET_ACCESS_KEY", "secret"),
        ("DISPLAY", ":0"),
    ];
    for cli in [CliKind::Claude, CliKind::Codex, CliKind::Opencode] {
        let mut ctx = fm_ctx(cli);
        ctx.parent_env = parent
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect();
        let plan = match cli {
            CliKind::Claude => ClaudeAdapter.start(&ctx),
            CliKind::Codex => CodexAdapter.start(&ctx),
            CliKind::Opencode => OpencodeAdapter.start(&ctx),
        }
        .unwrap();
        for name in [
            "SSH_AUTH_SOCK",
            "DBUS_SESSION_BUS_ADDRESS",
            "XDG_RUNTIME_DIR",
            "GITHUB_TOKEN",
            "GH_TOKEN",
            "AWS_SECRET_ACCESS_KEY",
            "DISPLAY",
        ] {
            assert_eq!(env_of(&plan.spec, name), None, "{cli:?} {name}");
        }
        for name in [
            "HOME",
            "LANG",
            "LC_TIME",
            "TERM",
            "COLORTERM",
            "TZ",
            "USER",
            "LOGNAME",
            "SHELL",
            "PATH",
            "TOWER_SESSION",
            "TOWER_SOCKET",
        ] {
            assert!(env_of(&plan.spec, name).is_some(), "{cli:?} {name}");
        }
    }
    // An employee keeps them.
    let mut ctx = fixed_ctx(CliKind::Claude, PermissionPolicy::ReadOnly);
    ctx.parent_env = parent
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    let plan = ClaudeAdapter.start(&ctx).unwrap();
    assert!(env_of(&plan.spec, "SSH_AUTH_SOCK").is_some());
}
