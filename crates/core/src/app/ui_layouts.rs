//! The UI state and the layout commands of `docs/ipc-mods.md` section 9 (milestone M1).
//!
//! The active layout and theme names are in the app config (`[ui]` of `programs.toml`), so an
//! agent cannot change them. The layout files are in `crate::layouts`.

use super::{Result, Tower, TowerError, io_message, settings, user_watch};
use crate::layouts::is_name;
use crate::layouts::{DEFAULT_LAYOUT, LayoutEntry, LayoutError, ModsChangedItem};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The built-in themes. M2 adds the files of `<USER>/themes/`.
const BUILTIN_THEMES: [&str; 2] = ["night", "pixel"];
const DEFAULT_THEME: &str = "night";
const UI: &str = "ui";

/// `UiState` of contract 9.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiState {
    pub layout: String,
    pub theme: String,
    /// Safe mode comes with M2. Always false in M1.
    pub safe: bool,
    /// `sealed` or `open`. The check N5 comes with M3, so M1 gives `open` (the fallback set B).
    pub mod_network: &'static str,
}

impl Tower {
    fn ui_text(&self, name: &str) -> Option<String> {
        settings::read_table(&self.logo_env.config_file)
            .get(UI)?
            .as_table()?
            .get(name)?
            .as_str()
            .map(str::to_owned)
    }

    fn ui_store(&self, layout: Option<&str>, theme: Option<&str>) -> Result<()> {
        settings::update(&self.logo_env.config_file, |table| {
            let section = table
                .entry(UI)
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            if !section.is_table() {
                *section = toml::Value::Table(toml::Table::new());
            }
            if let Some(section) = section.as_table_mut() {
                for (key, value) in [("layout", layout), ("theme", theme)] {
                    if let Some(value) = value {
                        section.insert(key.to_owned(), toml::Value::String(value.to_owned()));
                    }
                }
            }
        })
        .map_err(|e| io_message("cannot write the app config", e))
    }

    /// `ui_state_get`. A stored layout that is gone or not valid gives `default` (contract 7.4);
    /// a stored theme that is not known gives `night`.
    pub fn ui_state_get(&self) -> UiState {
        let layout = self
            .ui_text("layout")
            .filter(|name| self.layouts.exists(name) && self.layouts.entry(name).valid)
            .unwrap_or_else(|| DEFAULT_LAYOUT.to_owned());
        let theme = self
            .ui_text("theme")
            .filter(|name| BUILTIN_THEMES.contains(&name.as_str()))
            .unwrap_or_else(|| DEFAULT_THEME.to_owned());
        UiState {
            layout,
            theme,
            safe: false,
            mod_network: "open",
        }
    }

    /// `ui_state_set`: store the active names. A name that is not in the list, or an item that
    /// is not valid, stores nothing.
    pub fn ui_state_set(&self, layout: Option<&str>, theme: Option<&str>) -> Result<UiState> {
        if let Some(name) = layout {
            if !self.layouts.exists(name) {
                return Err(
                    LayoutError::NotFound(format!("there is no layout \"{name}\".")).into(),
                );
            }
            let entry = self.layouts.entry(name);
            if !entry.valid {
                let reason = entry.error.unwrap_or_default();
                return Err(LayoutError::NotValid(format!("{name}: {reason}")).into());
            }
        }
        if let Some(name) = theme
            && !BUILTIN_THEMES.contains(&name)
        {
            return Err(LayoutError::NotFound(format!("there is no theme \"{name}\".")).into());
        }
        if layout.is_some() || theme.is_some() {
            self.ui_store(layout, theme)?;
        }
        Ok(self.ui_state_get())
    }

    /// `layouts_list`.
    pub fn layouts_list(&self) -> Vec<LayoutEntry> {
        self.layouts.list()
    }

    /// `layout_get`.
    pub fn layout_get(&self, name: &str, source: bool) -> Result<Value> {
        Ok(self.layouts.get(name, source)?)
    }

    /// `layout_save`: write the changed copy. No event: a change in the app state folder
    /// sends none (contract 9.3).
    pub fn layout_save(&self, name: &str, layout: &Value) -> Result<LayoutEntry> {
        Ok(self.layouts.save(name, layout)?)
    }

    /// `layout_reset`.
    pub fn layout_reset(&self, name: &str) -> Result<LayoutEntry> {
        Ok(self.layouts.reset(name)?)
    }

    /// `layout_save_as`: the new source, the copy of the active layout deleted, the new layout
    /// active, and one `mods-changed` item with `byApp: true`.
    pub fn layout_save_as(&self, new_name: &str, layout: &Value) -> Result<UiState> {
        let active = self.ui_state_get().layout;
        self.layouts.save_as(new_name, layout, &active)?;
        self.layout_changed_by_app(new_name);
        self.ui_store(Some(new_name), None)?;
        self.notifier.mods_changed(&[ModsChangedItem {
            kind: "layout",
            id: new_name.to_owned(),
            change: "added",
            by_app: true,
            source_changed: None,
            valid: true,
            error: None,
        }]);
        Ok(self.ui_state_get())
    }

    /// `layout_delete`: the file and its changed copy. The active layout becomes `default` when
    /// it was this one. One `mods-changed` item with `byApp: true`.
    pub fn layout_delete(&self, name: &str) -> Result<UiState> {
        let was_active = self.ui_text("layout").as_deref() == Some(name);
        self.layouts.delete(name)?;
        self.layout_changed_by_app(name);
        if was_active {
            self.ui_store(Some(DEFAULT_LAYOUT), None)?;
        }
        self.notifier.mods_changed(&[ModsChangedItem {
            kind: "layout",
            id: name.to_owned(),
            change: "removed",
            by_app: true,
            source_changed: None,
            valid: false,
            error: None,
        }]);
        Ok(self.ui_state_get())
    }

    /// Prepare the user folder at the start of the app (spec 11.7): make `layouts/` and
    /// `errors/`, write `builtin/`, make the error files agree with the layout files, and start
    /// the watcher of `layouts/`. The shell calls it one time. A test calls it when it needs it.
    pub fn user_folder_start(&self) -> Result<()> {
        let folder = self.layouts.folder();
        fs::create_dir_all(&folder).map_err(|e| io_message("cannot make the user folder", e))?;
        self.layouts.write_builtin()?;
        self.layouts.sync_errors()?;
        {
            let mut state = super::live::locked(&self.user_state);
            state.known = self.layouts.fingerprints().into_iter().collect();
        }
        let mut watcher = super::live::locked(&self.user_watcher);
        if watcher.is_none() {
            let handle = user_watch::spawn(
                self.me.clone(),
                &folder,
                self.user_debounce,
                self.user_group,
            )
            .map_err(|e| io_message("cannot watch the user folder", e))?;
            *watcher = Some(handle);
        }
        Ok(())
    }

    /// The path that `item_open` opens. It is built from `kind` and `id` only (spec 11.6, row
    /// N2; test S-18): a mod gives its folder, never a file in it; a layout or a theme gives its
    /// file; `user_folder` gives `<USER>`. An id that is not a name is refused, so `..` and `/`
    /// cannot reach another place.
    pub fn item_path(&self, kind: &str, id: &str) -> Result<PathBuf> {
        let user = &self.layouts.user_dir;
        let named = |what: &str| -> Result<()> {
            if is_name(id) {
                Ok(())
            } else {
                Err(LayoutError::BadName(format!("\"{id}\" is not a {what} name.")).into())
            }
        };
        let path = match kind {
            "user_folder" => user.clone(),
            "mod" => {
                // The mod id pattern of contract 2: `^[a-z][a-z0-9-]{1,39}$`.
                if !(id.len() >= 2 && id.as_bytes()[0].is_ascii_lowercase() && is_name(id)) {
                    return Err(LayoutError::BadName(format!("\"{id}\" is not a mod id.")).into());
                }
                user.join("mods").join(id)
            }
            "layout" => {
                named("layout")?;
                if crate::layouts::BUILTIN.contains(&id) {
                    user.join("builtin")
                        .join("layouts")
                        .join(format!("{id}.json"))
                } else {
                    user.join("layouts").join(format!("{id}.json"))
                }
            }
            "theme" => {
                named("theme")?;
                if BUILTIN_THEMES.contains(&id) {
                    user.join("builtin")
                        .join("themes")
                        .join(format!("{id}.css"))
                } else {
                    user.join("themes").join(format!("{id}.css"))
                }
            }
            other => {
                return Err(LayoutError::BadArgs(format!(
                    "\"{other}\" is not a kind. Use mod, layout, theme or user_folder."
                ))
                .into());
            }
        };
        let there = if kind == "mod" || kind == "user_folder" {
            path.is_dir()
        } else {
            path.is_file()
        };
        if !there {
            return Err(LayoutError::NotFound(format!("{} is not there.", path.display())).into());
        }
        Ok(path)
    }

    /// `item_open`: open the folder of a mod, the file of a layout or a theme, or `<USER>`, in
    /// the program of the system.
    pub fn item_open(&self, kind: &str, id: &str) -> Result<()> {
        let path = self.item_path(kind, id)?;
        let result = match &self.opener {
            Some(opener) => opener(&path),
            None => open_with_system(&path),
        };
        result.map_err(|e| TowerError::Other(format!("cannot open {}: {e}", path.display())))
    }
}

/// `xdg-open <path>`, with no input and no output. A thread waits for it, so it leaves no zombie.
fn open_with_system(path: &Path) -> std::io::Result<()> {
    let mut child = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::Builder::new()
        .name("item-open-wait".into())
        .spawn(move || {
            let _ = child.wait();
        })?;
    Ok(())
}
