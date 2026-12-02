//! The file system view of the Floor Manager (W spec C.2, control 2; PROBED in P6b, T-61).
//!
//! The app starts the CLI of the Floor Manager inside `bwrap`:
//! - the root read-only (`--ro-bind / /`), so the rest of the home folder is read-only;
//! - a `tmpfs` over each hidden folder (each known floor, the config folder of the app, the user
//!   folder, the folders of the CLIs). A folder that does not exist is skipped: a `tmpfs` over a
//!   missing folder stops `bwrap` ("Can't mkdir"), and under the read-only root the Floor Manager
//!   cannot make it;
//! - writable only: the start folder (it holds the private home of the CLI);
//! - the login file of the operator bound read-only into the private home;
//! - the hook socket (and the OpenCode plugin file) bound again, read-only, so the hooks reach the
//!   app when the socket is under `/tmp` or under a hidden folder (connecting to a socket is no
//!   write). The file only, not its folder: a bind of the folder could show a hidden floor again;
//! - `--remount-ro` on each hidden folder, after the binds in it: without it a write seems to work
//!   and goes into the `tmpfs` only (PROBED, T-61).
//!
//! The functions here do no I/O. The caller gives the folders that exist, so tests compare exact
//! argument vectors.

use crate::model::CliKind;
use crate::pty::SpawnSpec;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What the view of one start holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileView {
    /// The absolute path of `bwrap`.
    pub bwrap: PathBuf,
    /// The folders that the view hides (`tmpfs`, then `--remount-ro`). Only folders that exist.
    pub hidden: Vec<PathBuf>,
    /// The start folder: the only writable folder, and the working folder of the CLI.
    pub start: PathBuf,
    /// The files bound read-only: `(source, target)`. The target is in the start folder.
    pub read_only: Vec<(PathBuf, PathBuf)>,
    /// Files bound again read-only after the `tmpfs` (the hook socket, the OpenCode plugin).
    pub keep: Vec<PathBuf>,
}

/// The folders of a CLI that the view hides: the sessions and the settings of the other agents
/// (W spec C.2). `codex_home` is `$CODEX_HOME` or `~/.codex`. Claude keeps `~/.claude`
/// read-only, with no saved session (`projects`).
pub fn cli_folders(home: &Path, codex_home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".claude").join("projects"),
        codex_home.to_path_buf(),
        home.join(".local").join("share").join("opencode"),
    ]
}

/// The login file of the operator for `cli`, and where it goes in the private home in `start`.
pub fn login_file(
    cli: CliKind,
    home: &Path,
    codex_home: &Path,
    start: &Path,
) -> (PathBuf, PathBuf) {
    match cli {
        CliKind::Claude => (
            home.join(".claude").join(".credentials.json"),
            start.join("claude").join(".credentials.json"),
        ),
        CliKind::Codex => (
            codex_home.join("auth.json"),
            start.join("codex").join("auth.json"),
        ),
        CliKind::Opencode => (
            home.join(".local")
                .join("share")
                .join("opencode")
                .join("auth.json"),
            start
                .join("opencode")
                .join("data")
                .join("opencode")
                .join("auth.json"),
        ),
    }
}

/// The inputs of `make_view`.
pub struct ViewParts<'a> {
    pub bwrap: PathBuf,
    pub cli: CliKind,
    pub home: &'a Path,
    /// `$CODEX_HOME`, or `~/.codex`.
    pub codex_home: &'a Path,
    /// The folder of each known floor.
    pub floors: &'a [PathBuf],
    /// The config folders of the app (`~/.config/dev.agenttower.app`, `~/.config/agent-tower`).
    pub app_folders: &'a [PathBuf],
    pub start: PathBuf,
    /// The files that the CLI must still reach: the hook socket, the OpenCode plugin file.
    pub keep: &'a [PathBuf],
}

/// The view of one Floor Manager start. `exists` tells if a path exists (the caller gives
/// `Path::exists`; a test gives a list). A hidden folder or a login file that does not exist is
/// left out. A folder that holds the start folder is hidden too: the start folder is bound again
/// over it. The same folder is never twice in the list.
pub fn make_view(parts: ViewParts<'_>, exists: impl Fn(&Path) -> bool) -> FileView {
    let mut hidden: Vec<PathBuf> = Vec::new();
    let candidates = parts
        .floors
        .iter()
        .chain(parts.app_folders)
        .cloned()
        .chain(cli_folders(parts.home, parts.codex_home));
    for folder in candidates {
        if exists(&folder) && !hidden.contains(&folder) {
            hidden.push(folder);
        }
    }
    let (source, target) = login_file(parts.cli, parts.home, parts.codex_home, &parts.start);
    let read_only = if exists(&source) {
        vec![(source, target)]
    } else {
        Vec::new()
    };
    let keep = parts
        .keep
        .iter()
        .filter(|file| exists(file))
        .cloned()
        .collect();
    FileView {
        bwrap: parts.bwrap,
        hidden,
        start: parts.start,
        read_only,
        keep,
    }
}

/// The `bwrap` arguments of the view, up to and with `--`.
pub fn view_args(view: &FileView) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--die-with-parent",
        "--unshare-user",
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/tmp",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    for folder in &view.hidden {
        args.push("--tmpfs".into());
        args.push(folder.clone().into_os_string());
    }
    args.push("--bind".into());
    args.push(view.start.clone().into_os_string());
    args.push(view.start.clone().into_os_string());
    for (source, target) in &view.read_only {
        args.push("--ro-bind".into());
        args.push(source.clone().into_os_string());
        args.push(target.clone().into_os_string());
    }
    for file in &view.keep {
        args.push("--ro-bind".into());
        args.push(file.clone().into_os_string());
        args.push(file.clone().into_os_string());
    }
    for folder in &view.hidden {
        args.push("--remount-ro".into());
        args.push(folder.clone().into_os_string());
    }
    args.push("--chdir".into());
    args.push(view.start.clone().into_os_string());
    args.push("--".into());
    args
}

/// The spec of the CLI, started inside the view: the program becomes `bwrap`, and the program of
/// the CLI and its arguments come after `--`. The environment and the working folder stay
/// (`bwrap` gives its environment to the child).
pub fn wrap(spec: SpawnSpec, view: &FileView) -> SpawnSpec {
    let mut args = view_args(view);
    args.push(spec.program.clone().into_os_string());
    args.extend(spec.args);
    SpawnSpec {
        program: view.bwrap.clone(),
        args,
        ..spec
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::EnvMap;

    const HOME: &str = "/home/op";

    fn p(text: &str) -> PathBuf {
        PathBuf::from(text)
    }

    fn view_for(cli: CliKind, present: &[&str]) -> FileView {
        let floors = [p("/home/op/shop"), p("/home/op/game")];
        let app = [
            p("/home/op/.config/dev.agenttower.app"),
            p("/home/op/.config/agent-tower"),
        ];
        let present: Vec<PathBuf> = present.iter().map(|s| p(s)).collect();
        make_view(
            ViewParts {
                bwrap: p("/usr/bin/bwrap"),
                cli,
                home: Path::new(HOME),
                codex_home: Path::new("/home/op/.codex"),
                floors: &floors,
                app_folders: &app,
                start: p("/home/op/.config/dev.agenttower.app/floor-manager/ab12"),
                keep: &[p("/run/user/1000/agent-tower/7.sock")],
            },
            |path| present.contains(&path.to_path_buf()),
        )
    }

    fn texts(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    /// The indexes of the arguments that follow `flag`.
    fn after(args: &[String], flag: &str) -> Vec<String> {
        args.iter()
            .enumerate()
            .filter(|(_, a)| *a == flag)
            .map(|(i, _)| args[i + 1].clone())
            .collect()
    }

    /// R-7: the view hides each known floor, the config folders of the app and the CLI folders,
    /// with a `tmpfs` that is then read-only. The only writable bind is the start folder. The
    /// login file is read-only. A missing folder is skipped.
    #[test]
    fn r7_the_view_hides_the_floors_and_the_app_folders_and_only_the_start_folder_is_writable() {
        let view = view_for(
            CliKind::Codex,
            &[
                "/home/op/shop",
                "/home/op/game",
                "/home/op/.config/dev.agenttower.app",
                "/home/op/.codex",
                "/home/op/.codex/auth.json",
                "/home/op/.claude/projects",
                "/run/user/1000/agent-tower/7.sock",
            ],
        );
        let args = texts(&view_args(&view));
        assert_eq!(
            &args[..11],
            [
                "--die-with-parent",
                "--unshare-user",
                "--ro-bind",
                "/",
                "/",
                "--dev",
                "/dev",
                "--proc",
                "/proc",
                "--tmpfs",
                "/tmp"
            ]
        );
        let hidden = [
            "/home/op/shop",
            "/home/op/game",
            "/home/op/.config/dev.agenttower.app",
            "/home/op/.claude/projects",
            "/home/op/.codex",
        ];
        // `/tmp` and each hidden folder; the missing `~/.config/agent-tower` and the OpenCode
        // folder are skipped.
        let mut tmpfs = vec!["/tmp".to_owned()];
        tmpfs.extend(hidden.iter().map(|s| s.to_string()));
        assert_eq!(after(&args, "--tmpfs"), tmpfs);
        assert_eq!(after(&args, "--remount-ro"), hidden);
        // Each `--remount-ro` comes after every bind.
        let last_bind = args
            .iter()
            .rposition(|a| a == "--bind" || a == "--ro-bind")
            .unwrap();
        let first_remount = args.iter().position(|a| a == "--remount-ro").unwrap();
        assert!(last_bind < first_remount, "{args:?}");
        // The only writable bind: the start folder, on itself.
        let start = "/home/op/.config/dev.agenttower.app/floor-manager/ab12";
        assert_eq!(after(&args, "--bind"), [start]);
        let at = args.iter().position(|a| a == "--bind").unwrap();
        assert_eq!(args[at + 2], start);
        // Read-only: the root, the login file into the private home, the socket folder.
        assert_eq!(
            after(&args, "--ro-bind"),
            [
                "/",
                "/home/op/.codex/auth.json",
                "/run/user/1000/agent-tower/7.sock"
            ]
        );
        assert!(args.contains(&format!("{start}/codex/auth.json")));
        assert_eq!(&args[args.len() - 3..], ["--chdir", start, "--"]);
        // The home folder is never writable.
        assert!(!args.windows(2).any(|w| w[0] == "--bind" && w[1] == HOME));
    }

    #[test]
    fn a_login_file_that_does_not_exist_is_not_bound() {
        let view = view_for(CliKind::Claude, &["/home/op/shop"]);
        assert!(view.read_only.is_empty());
        let view = view_for(CliKind::Claude, &["/home/op/.claude/.credentials.json"]);
        assert_eq!(
            view.read_only,
            [(
                p("/home/op/.claude/.credentials.json"),
                p(
                    "/home/op/.config/dev.agenttower.app/floor-manager/ab12/claude/.credentials.json"
                )
            )]
        );
    }

    #[test]
    fn wrap_starts_the_cli_after_the_view() {
        let view = view_for(CliKind::Claude, &[]);
        let spec = SpawnSpec {
            program: p("/opt/claude"),
            args: vec!["--model".into(), "haiku".into()],
            env: EnvMap::new(),
            cwd: view.start.clone(),
            rows: 24,
            cols: 80,
            log: None,
        };
        let wrapped = wrap(spec, &view);
        assert_eq!(wrapped.program, p("/usr/bin/bwrap"));
        let args = texts(&wrapped.args);
        assert_eq!(
            &args[args.len() - 4..],
            ["--", "/opt/claude", "--model", "haiku"]
        );
        assert_eq!(wrapped.cwd, view.start);
    }
}
