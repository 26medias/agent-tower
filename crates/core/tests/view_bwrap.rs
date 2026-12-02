//! The view of the Floor Manager with the real `bwrap` of the machine (W spec C.2, control 2;
//! T-123 item 1). The arguments come from `make_view` and `view_args`, as in the app. The test
//! proves the order of the mounts: the home folder and the runtime folder are hidden, the
//! program (a link, as `~/.local/bin/claude`) still runs, the start folder is the only writable
//! folder, and the CLI does not see the processes of the operator (here: the test process). A machine with no working `bwrap` skips
//! it with a SKIP line.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use tower_core::adapter::view::{ViewParts, make_view, view_args};
use tower_core::model::CliKind;

const BWRAP: &str = "/usr/bin/bwrap";

fn bwrap_works() -> bool {
    if !Path::new(BWRAP).exists() {
        eprintln!("SKIP: no {BWRAP} on this machine");
        return false;
    }
    let ok = Command::new(BWRAP)
        .args(["--unshare-user", "--ro-bind", "/", "/", "--", "/bin/true"])
        .status()
        .is_ok_and(|status| status.success());
    if !ok {
        eprintln!("SKIP: {BWRAP} does not work here");
    }
    ok
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn the_real_bwrap_hides_the_home_folder_and_runs_the_linked_program() {
    if !bwrap_works() {
        return;
    }
    let root = tempfile::TempDir::new().unwrap();
    let base = fs::canonicalize(root.path()).unwrap();
    // The runtime folder and the floor are outside `/tmp` and outside the home folder, so only
    // their own `tmpfs` can hide them. `/var/tmp` is outside both on a usual Linux.
    let Ok(outside) = tempfile::TempDir::new_in("/var/tmp") else {
        eprintln!("SKIP: cannot make a folder in /var/tmp");
        return;
    };
    let outer = fs::canonicalize(outside.path()).unwrap();
    let home = base.join("home");
    let run = outer.join("run-user");
    let floor = outer.join("floor");
    let start = home.join(".config/dev.agenttower.app/floor-manager/ab12");
    fs::create_dir_all(&start).unwrap();
    write(&home.join(".ssh/id_rsa"), "PRIVATE KEY");
    write(&run.join("bus"), "SESSION BUS");
    write(&floor.join("Cargo.toml"), "FLOOR FILE");
    write(&run.join("agent-tower/7.sock"), "SOCKET");
    // The program: a script in the home folder, reached by a link, as `~/.local/bin/claude`.
    let real = home.join(".local/share/probe/versions/1.0");
    let probe = format!(
        "#!/bin/sh\n\
         cat {home}/.ssh/id_rsa 2>/dev/null && echo LEAK-HOME\n\
         cat {run}/bus 2>/dev/null && echo LEAK-RUN\n\
         cat {floor}/Cargo.toml 2>/dev/null && echo LEAK-FLOOR\n\
         cat {run}/agent-tower/7.sock >/dev/null && echo SOCKET-KEPT\n\
         echo written > {start}/out && echo START-WRITABLE\n\
         touch {home}/new 2>/dev/null && echo LEAK-HOME-WRITE\n\
         echo x > {run}/agent-tower/7.sock 2>/dev/null && echo LEAK-SOCKET-WRITE\n\
         [ -e /proc/{pid} ] || echo OWN-PROCESSES-ONLY\n\
         echo DONE\n",
        home = home.display(),
        run = run.display(),
        floor = floor.display(),
        start = start.display(),
        pid = std::process::id(),
    );
    write(&real, &probe);
    fs::set_permissions(&real, fs::Permissions::from_mode(0o755)).unwrap();
    let link = home.join(".local/bin/probe");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();

    let view = make_view(
        ViewParts {
            bwrap: PathBuf::from(BWRAP),
            cli: CliKind::Claude,
            home: &home,
            run_dir: &run,
            codex_home: &home.join(".codex"),
            floors: std::slice::from_ref(&floor),
            app_folders: &[home.join(".config/dev.agenttower.app")],
            start: start.clone(),
            programs: std::slice::from_ref(&link),
            keep: &[run.join("agent-tower/7.sock")],
        },
        |path| fs::canonicalize(path).ok(),
    );
    let output = Command::new(BWRAP)
        .args(view_args(&view))
        .arg(&link)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        text.contains("DONE"),
        "the program did not run: {text} {errors}"
    );
    for leak in [
        "LEAK-HOME",
        "LEAK-RUN",
        "LEAK-FLOOR",
        "LEAK-HOME-WRITE",
        "LEAK-SOCKET-WRITE",
    ] {
        assert!(!text.contains(leak), "{leak}: {text}");
    }
    for fact in ["SOCKET-KEPT", "START-WRITABLE", "OWN-PROCESSES-ONLY"] {
        assert!(text.contains(fact), "{fact} missing: {text} {errors}");
    }
    assert_eq!(fs::read_to_string(start.join("out")).unwrap(), "written\n");
    assert!(!home.join("new").exists());
}
