//! The Floor Manager (W spec C.2, W note 3, plan W1.15).
//!
//! - One session for the floor, slug `FLOOR_MANAGER_SLUG`. It is not an employee file and not in a
//!   hierarchy. Only the operator talks to it. It can resume.
//! - The operator picks its CLI. The choice is in the app config (`programs.toml`, the table
//!   `floor_manager_cli`, one key for each floor path), so an agent cannot change it.
//! - Its token has the scope "floor" (`floor_tools.rs`, control 1).
//! - It starts in its start folder `<config>/floor-manager/<floor id>/` (mode 0700), which holds
//!   the private home of its CLI, inside the `bwrap` view of `adapter/view.rs` (control 2) when
//!   `bwrap` works. With no working `bwrap`, Claude starts with no view (it still has no tool,
//!   control 3), and a start of Codex or OpenCode is refused: they have a shell (DECISION, Maya
//!   for the operator, 2026-12-02, T-123).
//! - Claude gets `--tools=` and `--strict-mcp-config`; Codex gets `features.plugins=false` and
//!   `features.apps=false` and no Codex sandbox (the view is the control). See `adapter/`.

use super::{
    FLOOR_MANAGER_SLUG, FloorHandle, Result, ResumeCheck, SessionView, Target, TowerCore,
    TowerError, locked, other, resume_check, sandbox_probe, settings,
};
use crate::adapter::view::{FileView, ViewParts, make_view};
use crate::env::build_env;
use crate::model::{CliKind, Employee, PermissionPolicy};

use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The role text of the Floor Manager.
const ROLE_TEXT: &str = include_str!("floor_manager.md");

/// The first message of a fresh Floor Manager session.
pub const FLOOR_MANAGER_FIRST_MESSAGE: &str =
    "Say in one short line what you can change on this floor, then wait for the operator.";

/// The name of the folder of the start folders, in the config folder of the app.
const START_FOLDERS: &str = "floor-manager";

/// The employee record of the Floor Manager. No file has it.
pub(super) fn floor_manager_employee(cli: CliKind) -> Employee {
    Employee {
        name: "Floor Manager".to_owned(),
        slug: FLOOR_MANAGER_SLUG.to_owned(),
        role: "Floor Manager".to_owned(),
        manager: None,
        cli,
        model: None,
        effort: None,
        code_mode: false,
        account_tools: false,
        staff: false,
        permission: PermissionPolicy::ReadOnly,
        role_text: ROLE_TEXT.to_owned(),
    }
}

/// A short ID of a floor path for the name of its start folder: FNV-1a, 64 bits, in hex.
fn floor_id(path: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.as_os_str().as_encoded_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

impl TowerCore {
    /// The config folder of the app (the folder of `programs.toml`).
    fn config_dir(&self) -> PathBuf {
        self.logo_env
            .config_file
            .parent()
            .map_or_else(|| PathBuf::from("/"), Path::to_path_buf)
    }

    /// The CLI that the operator picked for the Floor Manager of this floor. `None`: not picked.
    pub fn floor_manager_cli_get(&self, path: &Path) -> Result<Option<CliKind>> {
        let floor = self.floor_handle(path)?;
        Ok(settings::floor_manager_cli(
            &self.logo_env.config_file,
            &floor.path,
        ))
    }

    /// Store the CLI of the Floor Manager of this floor. It applies at the next start.
    pub fn floor_manager_cli_set(&self, path: &Path, cli: CliKind) -> Result<CliKind> {
        let floor = self.floor_handle(path)?;
        let mut stored = true;
        settings::update(&self.logo_env.config_file, |table| {
            stored = settings::set_floor_manager_cli(table, &floor.path, cli);
        })
        .map_err(|e| other(format!("cannot write the app config: {e}")))?;
        if !stored {
            return Err(other("the floor path is not valid text"));
        }
        Ok(cli)
    }

    /// Start the Floor Manager of this floor with the CLI of `floor_manager_cli_get`. It resumes
    /// its last session when that session had a turn and has the same CLI; else it starts fresh.
    /// `REFUSED:` when the operator did not pick a CLI yet.
    pub fn floor_manager_start(&self, path: &Path, rows: u16, cols: u16) -> Result<SessionView> {
        let floor = self.floor_handle(path)?;
        let Some(cli) = settings::floor_manager_cli(&self.logo_env.config_file, &floor.path) else {
            return Err(TowerError::Refused(
                "pick the CLI of the Floor Manager first".to_owned(),
            ));
        };
        let resume = {
            let store = locked(&floor.store);
            match store.db().last_session(FLOOR_MANAGER_SLUG)? {
                Some(record) => {
                    matches!(resume_check(store.db(), &record, cli)?, ResumeCheck::Yes(_))
                }
                None => false,
            }
        };
        let message = (!resume).then(|| FLOOR_MANAGER_FIRST_MESSAGE.to_owned());
        self.launch(path, Target::FloorManager(cli), resume, message, rows, cols)
    }

    /// The start folder of the Floor Manager of a floor: `<config>/floor-manager/<floor id>`.
    #[doc(hidden)]
    pub fn floor_manager_folder(&self, floor: &Path) -> PathBuf {
        self.config_dir().join(START_FOLDERS).join(floor_id(floor))
    }

    /// Make the start folder (mode 0700) and the folders of the private home of `cli` in it.
    pub(super) fn make_floor_manager_folder(
        &self,
        floor: &FloorHandle,
        cli: CliKind,
    ) -> Result<PathBuf> {
        let start = self.floor_manager_folder(&floor.path);
        let io = |error: std::io::Error| {
            other(format!(
                "cannot make the folder of the Floor Manager {}: {error}",
                start.display()
            ))
        };
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&start)
            .map_err(io)?;
        // The private home of Claude gets a copy of data of the operator's config (W spec C.2).
        fs::set_permissions(&start, fs::Permissions::from_mode(0o700)).map_err(io)?;
        let homes: Vec<PathBuf> = match cli {
            CliKind::Claude => vec![start.join("claude")],
            CliKind::Codex => vec![start.join("codex")],
            CliKind::Opencode => vec![
                start.join("opencode").join("config"),
                start.join("opencode").join("data").join("opencode"),
            ],
        };
        for home in homes {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&home)
                .map_err(io)?;
        }
        Ok(start)
    }

    /// The view of a Floor Manager start, or `None` when `bwrap` does not work on this machine
    /// (the probe of the Codex sandbox, spec 4.7) or the home folder is not known. `programs`:
    /// the program of the CLI, `node` and the hook program, bound back into the view.
    pub(super) fn floor_manager_view(
        &self,
        cli: CliKind,
        start: &Path,
        programs: &[PathBuf],
    ) -> Option<FileView> {
        if self.check_sandbox().is_err() {
            return None;
        }
        let home = self.home.clone()?;
        // The PATH of a session, as the probe has it (`codex_sandbox_probe_within`).
        let dirs: Vec<PathBuf> = {
            let mut book = locked(&self.programs);
            super::tools::PROGRAM_NAMES
                .iter()
                .filter_map(|each| book.resolve(each).ok())
                .filter_map(|path| path.parent().map(Path::to_path_buf))
                .collect()
        };
        let env = build_env(&self.session_env.get(), &[], &dirs).ok()?;
        let bwrap = sandbox_probe::find_bwrap(&env)?;
        let mut floors: Vec<PathBuf> = self
            .floor_list
            .list()
            .map(|list| list.into_iter().map(|entry| entry.path).collect())
            .unwrap_or_default();
        for path in locked(&self.floors).keys() {
            if !floors.contains(path) {
                floors.push(path.clone());
            }
        }
        let app_folders = [self.config_dir(), home.join(".config").join("agent-tower")];
        let codex_home = self
            .codex_home
            .clone()
            .unwrap_or_else(|| home.join(".codex"));
        // SAFETY: `getuid` has no failure and reads no memory.
        let uid = unsafe { libc::getuid() };
        let run_dir = PathBuf::from(format!("/run/user/{uid}"));
        Some(make_view(
            ViewParts {
                bwrap,
                cli,
                home: &home,
                run_dir: &run_dir,
                codex_home: &codex_home,
                floors: &floors,
                app_folders: &app_folders,
                start: start.to_path_buf(),
                programs,
                keep: &[
                    self.socket.clone(),
                    crate::adapter::opencode_plugin_path(&self.socket),
                ],
            },
            |path| fs::canonicalize(path).ok(),
        ))
    }
}

/// The refusal of a Codex or OpenCode Floor Manager with no working view (W spec C.2).
pub(super) fn no_view_refusal(cli: CliKind) -> TowerError {
    let name = match cli {
        CliKind::Claude => "Claude",
        CliKind::Codex => "Codex",
        CliKind::Opencode => "OpenCode",
    };
    TowerError::Refused(format!(
        "{name} cannot be the Floor Manager on this computer: the file system view needs a \
         working bwrap, and without it {name} could read and change each file with its shell. \
         Pick Claude."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_id_is_fixed_and_differs_for_two_paths() {
        assert_eq!(
            floor_id(Path::new("/home/op/shop")),
            floor_id(Path::new("/home/op/shop"))
        );
        assert_ne!(
            floor_id(Path::new("/home/op/shop")),
            floor_id(Path::new("/home/op/game"))
        );
        assert_eq!(floor_id(Path::new("/x")).len(), 16);
    }
}
