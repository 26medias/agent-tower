//! The UI state and the layout commands of `docs/ipc-mods.md` section 9 (milestone M1).
//!
//! The active layout and theme names are in the app config (`[ui]` of `programs.toml`), so an
//! agent cannot change them. The layout files are in `crate::layouts`.

use super::{Result, Tower, io_message, settings};
use crate::layouts::{DEFAULT_LAYOUT, LayoutEntry, LayoutError, ModsChangedItem};
use serde_json::Value;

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
}
