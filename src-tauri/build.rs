use std::process::Command;

fn main() {
    // The short commit of the build, for the version text in the window. "+" = files that are
    // not committed. An empty text when there is no git (a source archive).
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let mut commit = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_default();
    // `.swarm` holds the files of the floor, not the code of the app.
    let dirty = git(&[
        "status",
        "--porcelain",
        "--untracked-files=no",
        "--",
        ".",
        ":!.swarm",
    ]);
    if !commit.is_empty() && dirty.is_some_and(|d| !d.is_empty()) {
        commit.push('+');
    }
    println!("cargo:rustc-env=AGENT_TOWER_COMMIT={commit}");
    println!("cargo:rerun-if-changed=../.git/HEAD");
    println!("cargo:rerun-if-changed=../.git/index");
    tauri_build::build()
}
