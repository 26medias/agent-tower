//! The file system view of the Floor Manager (W spec C.2, control 2; PROBED in P6b, T-61; the
//! home folder and the session folder hidden since T-123).
//!
//! The app starts the CLI of the Floor Manager inside `bwrap`:
//! - new user, PID and IPC namespaces: the CLI sees no other process of the operator and no
//!   shared memory of the login session;
//! - the root read-only (`--ro-bind / /`), with a `tmpfs` over `/tmp`;
//! - a `tmpfs` over the home folder and over the runtime folder of the user (`/run/user/<uid>`,
//!   the sockets of the login session). Then the files that the CLI needs are bound back
//!   read-only: the program of the CLI, `node`, the hook program (the resolved file; for an npm
//!   program, its package folder), with a link at the path of the program when that path is a
//!   link. Each `tmpfs` is read-only at the end;
//! - a `tmpfs` over each other hidden folder (each known floor, the config folders of the app, the
//!   folders of the CLIs), also when the home `tmpfs` already hides it: a program bind cannot show
//!   it again. A folder that does not exist is skipped: a `tmpfs` over a missing folder stops
//!   `bwrap` ("Can't mkdir"), and under the read-only root the Floor Manager cannot make it;
//! - writable only: the start folder (it holds the private home of the CLI);
//! - the login file of the operator bound read-only into the private home;
//! - the hook socket (and the OpenCode plugin file) bound again, read-only, so the hooks reach the
//!   app when the socket is under a hidden folder (connecting to a socket is no write). The file
//!   only, not its folder: a bind of the folder could show a hidden floor again;
//! - `--remount-ro` on each `tmpfs` except `/tmp`, after the binds in it: without it a write seems
//!   to work and goes into the `tmpfs` only (PROBED, T-61). It is not recursive, so the start
//!   folder stays writable.
//!
//! Each path is the resolved path (`resolve`, `std::fs::canonicalize` in the app): a link to a
//! floor is hidden at the place of the floor.
//!
//! The functions here do no I/O. The caller gives `resolve`, so tests compare exact argument
//! vectors.

use crate::model::CliKind;
use crate::pty::SpawnSpec;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What the view of one start holds. Each path is resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileView {
    /// The absolute path of `bwrap`.
    pub bwrap: PathBuf,
    /// The folders under the first `tmpfs`: the home folder and the runtime folder of the user.
    /// Read-only at the end.
    pub covered: Vec<PathBuf>,
    /// The program files and npm package folders, bound read-only on themselves.
    pub programs: Vec<PathBuf>,
    /// The links made in the view: `(target, link)`. The path of a program that is a link.
    pub links: Vec<(PathBuf, PathBuf)>,
    /// The other folders that the view hides (`tmpfs`, then `--remount-ro`).
    pub hidden: Vec<PathBuf>,
    /// The start folder: the only writable folder, and the working folder of the CLI.
    pub start: PathBuf,
    /// The files bound read-only: `(source, target)`. The target is in the start folder.
    pub read_only: Vec<(PathBuf, PathBuf)>,
    /// Files bound again read-only after the `tmpfs` (the hook socket, the OpenCode plugin).
    pub keep: Vec<PathBuf>,
}

/// The folders of a CLI that the view hides: the sessions and the settings of the other agents
/// (W spec C.2). `codex_home` is `$CODEX_HOME` or `~/.codex`.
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
    /// The runtime folder of the user, `/run/user/<uid>`.
    pub run_dir: &'a Path,
    /// `$CODEX_HOME`, or `~/.codex`.
    pub codex_home: &'a Path,
    /// The folder of each known floor.
    pub floors: &'a [PathBuf],
    /// The config folders of the app (`~/.config/dev.agenttower.app`, `~/.config/agent-tower`).
    pub app_folders: &'a [PathBuf],
    pub start: PathBuf,
    /// The programs that the view runs: the program of the CLI, `node`, the hook program. A path
    /// can be a link.
    pub programs: &'a [PathBuf],
    /// The files that the CLI must still reach: the hook socket, the OpenCode plugin file.
    pub keep: &'a [PathBuf],
}

/// The npm package folder of a resolved program: the nearest folder (at most 3 up) with a
/// `package.json`, under a `node_modules` folder. Codex finds its native program in it.
fn package_folder(real: &Path, resolve: &impl Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
    let in_modules = |dir: &Path| {
        dir.components()
            .any(|part| part.as_os_str() == "node_modules")
    };
    real.ancestors()
        .skip(1)
        .take(3)
        .filter(|dir| in_modules(dir) && dir.file_name().is_some_and(|name| name != "node_modules"))
        .find(|dir| resolve(&dir.join("package.json")).is_some())
        .map(Path::to_path_buf)
}

/// The view of one Floor Manager start. `resolve` gives the resolved path of a path that exists,
/// else `None` (the app gives `std::fs::canonicalize`; a test gives a map). A hidden folder, a
/// program or a login file that does not exist is left out. A folder that holds the start folder
/// is hidden too: the start folder is bound again over it. The same folder is never twice in a
/// list.
pub fn make_view(parts: ViewParts<'_>, resolve: impl Fn(&Path) -> Option<PathBuf>) -> FileView {
    let mut covered: Vec<PathBuf> = Vec::new();
    for folder in [parts.home, parts.run_dir].into_iter().filter_map(&resolve) {
        if folder != Path::new("/") && !covered.contains(&folder) {
            covered.push(folder);
        }
    }
    // The paths that the view hides: a program there needs a link at its path.
    let mut masked: Vec<PathBuf> = covered.clone();
    masked.push(PathBuf::from("/tmp"));

    let mut hidden: Vec<PathBuf> = Vec::new();
    let candidates = parts
        .floors
        .iter()
        .chain(parts.app_folders)
        .cloned()
        .chain(cli_folders(parts.home, parts.codex_home));
    for folder in candidates {
        if let Some(real) = resolve(&folder) {
            if real != Path::new("/") && !hidden.contains(&real) && !covered.contains(&real) {
                hidden.push(real);
            }
        }
    }
    masked.extend(hidden.iter().cloned());

    let mut programs: Vec<PathBuf> = Vec::new();
    let mut links: Vec<(PathBuf, PathBuf)> = Vec::new();
    for program in parts.programs {
        let Some(real) = resolve(program) else {
            continue;
        };
        let bound = package_folder(&real, &resolve).unwrap_or_else(|| real.clone());
        if !programs.iter().any(|have| bound.starts_with(have)) {
            programs.retain(|have| !have.starts_with(&bound));
            programs.push(bound);
        }
        let masked_here = masked.iter().any(|folder| program.starts_with(folder));
        if *program != real && masked_here && !links.iter().any(|(_, at)| at == program) {
            links.push((real, program.clone()));
        }
    }

    let start = resolve(&parts.start).unwrap_or(parts.start);
    let (source, target) = login_file(parts.cli, parts.home, parts.codex_home, &start);
    let read_only = resolve(&source)
        .map(|source| vec![(source, target)])
        .unwrap_or_default();
    let mut keep: Vec<PathBuf> = Vec::new();
    for file in parts.keep.iter().filter_map(|file| resolve(file)) {
        if !keep.contains(&file) {
            keep.push(file);
        }
    }
    FileView {
        bwrap: parts.bwrap,
        covered,
        programs,
        links,
        hidden,
        start,
        read_only,
        keep,
    }
}

/// The `bwrap` arguments of the view, up to and with `--`.
///
/// No `--die-with-parent`: Linux sends that signal when the parent THREAD ends, and the app
/// starts a session on a pool thread that ends when it is idle. With the option, the Floor
/// Manager stopped 10 s after its start (T-113). The session ends as each session does: the
/// app stops it, or the end of the app closes its terminal (`SIGHUP`), and `bwrap` ends with
/// its CLI.
///
/// No `--new-session`: it takes the CLI out of the foreground process group of its terminal, so
/// the CLI gets no `SIGWINCH` and its screen does not follow a resize (T-123, checked with the
/// real `bwrap`). It stops `TIOCSTI` input into the terminal; a kernel with
/// `dev.tty.legacy_tiocsti = 0` refuses `TIOCSTI` already.
pub fn view_args(view: &FileView) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--unshare-user",
        "--unshare-pid",
        "--unshare-ipc",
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
    let path = |path: &PathBuf| path.clone().into_os_string();
    for folder in &view.covered {
        args.extend(["--tmpfs".into(), path(folder)]);
    }
    for program in &view.programs {
        args.extend(["--ro-bind".into(), path(program), path(program)]);
    }
    for (target, link) in &view.links {
        args.extend(["--symlink".into(), path(target), path(link)]);
    }
    for folder in &view.hidden {
        args.extend(["--tmpfs".into(), path(folder)]);
    }
    args.extend(["--bind".into(), path(&view.start), path(&view.start)]);
    for (source, target) in &view.read_only {
        args.extend(["--ro-bind".into(), path(source), path(target)]);
    }
    for file in &view.keep {
        args.extend(["--ro-bind".into(), path(file), path(file)]);
    }
    for folder in view.covered.iter().chain(&view.hidden) {
        args.extend(["--remount-ro".into(), path(folder)]);
    }
    args.extend(["--chdir".into(), path(&view.start), "--".into()]);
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
    use std::collections::BTreeMap;

    const HOME: &str = "/home/op";
    const START: &str = "/home/op/.config/dev.agenttower.app/floor-manager/ab12";

    fn p(text: &str) -> PathBuf {
        PathBuf::from(text)
    }

    /// A file system for `make_view`: each path that exists, with its resolved path. A path that
    /// is not a link resolves to itself.
    fn fs_of(present: &[&str], links: &[(&str, &str)]) -> BTreeMap<PathBuf, PathBuf> {
        let mut map: BTreeMap<PathBuf, PathBuf> = present.iter().map(|s| (p(s), p(s))).collect();
        for (link, real) in links {
            map.insert(p(link), p(real));
            map.insert(p(real), p(real));
        }
        map
    }

    fn view_with(cli: CliKind, fs: &BTreeMap<PathBuf, PathBuf>, programs: &[PathBuf]) -> FileView {
        let floors = [p("/home/op/shop"), p("/srv/game")];
        let app = [
            p("/home/op/.config/dev.agenttower.app"),
            p("/home/op/.config/agent-tower"),
        ];
        make_view(
            ViewParts {
                bwrap: p("/usr/bin/bwrap"),
                cli,
                home: Path::new(HOME),
                run_dir: Path::new("/run/user/1000"),
                codex_home: Path::new("/home/op/.codex"),
                floors: &floors,
                app_folders: &app,
                start: p(START),
                programs,
                keep: &[p("/run/user/1000/agent-tower/7.sock")],
            },
            |path| fs.get(path).cloned(),
        )
    }

    fn view_for(cli: CliKind, present: &[&str]) -> FileView {
        view_with(cli, &fs_of(present, &[]), &[])
    }

    fn texts(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    /// The arguments that follow `flag`.
    fn after(args: &[String], flag: &str) -> Vec<String> {
        args.iter()
            .enumerate()
            .filter(|(_, a)| *a == flag)
            .map(|(i, _)| args[i + 1].clone())
            .collect()
    }

    fn position(args: &[String], flag: &str, value: &str) -> usize {
        args.windows(2)
            .position(|w| w[0] == flag && w[1] == value)
            .unwrap_or_else(|| panic!("{flag} {value} in {args:?}"))
    }

    /// R-7: the view hides the home folder, the session folder of the user, each known floor,
    /// the config folders of the app and the CLI folders, with a `tmpfs` that is then
    /// read-only. The only writable bind is the start folder. The login file is read-only. A
    /// missing folder is skipped.
    #[test]
    fn r7_the_view_hides_the_floors_and_the_app_folders_and_only_the_start_folder_is_writable() {
        let view = view_for(
            CliKind::Codex,
            &[
                HOME,
                "/run/user/1000",
                "/home/op/shop",
                "/srv/game",
                "/home/op/.config/dev.agenttower.app",
                START,
                "/home/op/.codex",
                "/home/op/.codex/auth.json",
                "/home/op/.claude/projects",
                "/run/user/1000/agent-tower/7.sock",
            ],
        );
        let args = texts(&view_args(&view));
        assert_eq!(
            &args[..12],
            [
                "--unshare-user",
                "--unshare-pid",
                "--unshare-ipc",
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
        assert!(!args.contains(&"--new-session".to_owned()));
        assert!(!args.contains(&"--die-with-parent".to_owned()));
        let hidden = [
            HOME,
            "/run/user/1000",
            "/home/op/shop",
            "/srv/game",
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
            .rposition(|a| a == "--bind" || a == "--ro-bind" || a == "--symlink")
            .unwrap();
        let first_remount = args.iter().position(|a| a == "--remount-ro").unwrap();
        assert!(last_bind < first_remount, "{args:?}");
        // The home `tmpfs` comes before the start folder in it.
        assert!(position(&args, "--tmpfs", HOME) < position(&args, "--bind", START));
        // The only writable bind: the start folder, on itself.
        assert_eq!(after(&args, "--bind"), [START]);
        let at = position(&args, "--bind", START);
        assert_eq!(args[at + 2], START);
        // Read-only: the root, the login file into the private home, the socket.
        assert_eq!(
            after(&args, "--ro-bind"),
            [
                "/",
                "/home/op/.codex/auth.json",
                "/run/user/1000/agent-tower/7.sock"
            ]
        );
        assert!(args.contains(&format!("{START}/codex/auth.json")));
        assert_eq!(&args[args.len() - 3..], ["--chdir", START, "--"]);
        // The home folder is never writable.
        assert!(!args.windows(2).any(|w| w[0] == "--bind" && w[1] == HOME));
    }

    /// The programs come back read-only after the home `tmpfs`, before the hidden folders: a
    /// program that is a link gets its link; an npm program gets its package folder; a program
    /// outside the hidden folders gets no link.
    #[test]
    fn the_programs_are_bound_back_read_only_with_their_links() {
        let codex_real = "/home/op/.nvm/v24/lib/node_modules/@openai/codex/bin/codex.js";
        let fs = fs_of(
            &[
                HOME,
                "/home/op/shop",
                START,
                "/home/op/.nvm/v24/bin/node",
                "/home/op/.nvm/v24/lib/node_modules/@openai/codex/package.json",
                "/usr/bin/tower-hook",
                "/tmp/target/release/fake-cli",
            ],
            &[
                ("/home/op/.nvm/v24/bin/codex", codex_real),
                (
                    "/home/op/.local/bin/claude",
                    "/home/op/.local/share/claude/versions/2.1",
                ),
            ],
        );
        let programs = [
            p("/home/op/.nvm/v24/bin/codex"),
            p("/home/op/.nvm/v24/bin/node"),
            p("/home/op/.local/bin/claude"),
            p("/usr/bin/tower-hook"),
            p("/tmp/target/release/fake-cli"),
            p("/home/op/.local/bin/missing"),
        ];
        let view = view_with(CliKind::Codex, &fs, &programs);
        assert_eq!(
            view.programs,
            [
                p("/home/op/.nvm/v24/lib/node_modules/@openai/codex"),
                p("/home/op/.nvm/v24/bin/node"),
                p("/home/op/.local/share/claude/versions/2.1"),
                p("/usr/bin/tower-hook"),
                p("/tmp/target/release/fake-cli"),
            ]
        );
        assert_eq!(
            view.links,
            [
                (p(codex_real), p("/home/op/.nvm/v24/bin/codex")),
                (
                    p("/home/op/.local/share/claude/versions/2.1"),
                    p("/home/op/.local/bin/claude")
                ),
            ]
        );
        let args = texts(&view_args(&view));
        let home = position(&args, "--tmpfs", HOME);
        let node = position(&args, "--ro-bind", "/home/op/.nvm/v24/bin/node");
        let link = position(&args, "--symlink", codex_real);
        let shop = position(&args, "--tmpfs", "/home/op/shop");
        assert!(home < node && node < link && link < shop, "{args:?}");
        assert_eq!(args[node + 2], "/home/op/.nvm/v24/bin/node");
    }

    /// Each hidden path is the resolved one: a floor that is a link is hidden at its real place.
    #[test]
    fn a_hidden_folder_is_the_resolved_path() {
        let fs = fs_of(&[HOME, START], &[("/srv/game", "/data/game")]);
        let view = view_with(CliKind::Claude, &fs, &[]);
        assert_eq!(view.hidden, [p("/data/game")]);
        assert_eq!(view.covered, [p(HOME)]);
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
                p(&format!("{START}/claude/.credentials.json"))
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
