//! The commands and the event of `docs/ipc-mods.md` section 9 that milestone M1 needs: the UI
//! state and the layouts. Each command is thin; the work is in `tower_core::layouts` and
//! `Tower::layout_*`.

use crate::commands::{Shared, blocking};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use tower_core::layouts::{self, ModsChangedItem};

/// `UiState` of contract 9.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub layout: String,
    pub theme: String,
    pub safe: bool,
    pub mod_network: String,
}

impl From<tower_core::app::UiState> for UiState {
    fn from(state: tower_core::app::UiState) -> UiState {
        UiState {
            layout: state.layout,
            theme: state.theme,
            safe: state.safe,
            mod_network: state.mod_network.to_owned(),
        }
    }
}

/// `LayoutEntry` of contract 9.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutEntry {
    pub name: String,
    pub title: String,
    pub origin: String,
    pub changed: bool,
    pub source_changed: bool,
    pub theme: Option<String>,
    pub requires: Vec<String>,
    pub valid: bool,
    pub error: Option<String>,
    pub warnings: Vec<String>,
    pub path: Option<String>,
    pub error_file: Option<String>,
}

impl From<layouts::LayoutEntry> for LayoutEntry {
    fn from(entry: layouts::LayoutEntry) -> LayoutEntry {
        let text =
            |path: Option<std::path::PathBuf>| path.map(|path| path.to_string_lossy().into_owned());
        LayoutEntry {
            name: entry.name,
            title: entry.title,
            origin: match entry.origin {
                layouts::Origin::Builtin => "builtin",
                layouts::Origin::User => "user",
            }
            .to_owned(),
            changed: entry.changed,
            source_changed: entry.source_changed,
            theme: entry.theme,
            requires: entry.requires,
            valid: entry.valid,
            error: entry.error,
            warnings: entry.warnings,
            path: text(entry.path),
            error_file: text(entry.error_file),
        }
    }
}

/// Payload of the event `mods-changed` (contract 9.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModsChanged {
    pub items: Vec<ModsChangedEntry>,
}

/// One item of `mods-changed`. The optional fields are not in the payload when they do not
/// apply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsChangedEntry {
    pub kind: String,
    pub id: String,
    pub change: String,
    pub by_app: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities_changed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_changed: Option<bool>,
    pub valid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ModsChanged {
    pub fn new(items: &[ModsChangedItem]) -> ModsChanged {
        ModsChanged {
            items: items
                .iter()
                .map(|item| ModsChangedEntry {
                    kind: item.kind.to_owned(),
                    id: item.id.clone(),
                    change: item.change.to_owned(),
                    by_app: item.by_app,
                    capabilities_changed: None,
                    source_changed: item.source_changed,
                    valid: item.valid,
                    error: item.error.clone(),
                })
                .collect(),
        }
    }
}

#[tauri::command]
pub async fn ui_state_get(tower: State<'_, Shared>) -> Result<UiState, String> {
    blocking(&tower, |t| Ok(t.ui_state_get().into())).await
}

#[tauri::command]
pub async fn ui_state_set(
    tower: State<'_, Shared>,
    layout: Option<String>,
    theme: Option<String>,
) -> Result<UiState, String> {
    blocking(&tower, move |t| {
        t.ui_state_set(layout.as_deref(), theme.as_deref())
            .map(UiState::from)
    })
    .await
}

#[tauri::command]
pub async fn layouts_list(tower: State<'_, Shared>) -> Result<Vec<LayoutEntry>, String> {
    blocking(&tower, |t| {
        Ok(t.layouts_list()
            .into_iter()
            .map(LayoutEntry::from)
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn layout_get(
    tower: State<'_, Shared>,
    name: String,
    source: Option<bool>,
) -> Result<Value, String> {
    blocking(&tower, move |t| {
        t.layout_get(&name, source.unwrap_or(false))
    })
    .await
}

#[tauri::command]
pub async fn layout_save(
    tower: State<'_, Shared>,
    name: String,
    layout: Value,
) -> Result<LayoutEntry, String> {
    blocking(&tower, move |t| {
        t.layout_save(&name, &layout).map(LayoutEntry::from)
    })
    .await
}

#[tauri::command]
pub async fn layout_reset(tower: State<'_, Shared>, name: String) -> Result<LayoutEntry, String> {
    blocking(&tower, move |t| {
        t.layout_reset(&name).map(LayoutEntry::from)
    })
    .await
}

#[tauri::command]
pub async fn layout_save_as(
    tower: State<'_, Shared>,
    new_name: String,
    layout: Value,
) -> Result<UiState, String> {
    blocking(&tower, move |t| {
        t.layout_save_as(&new_name, &layout).map(UiState::from)
    })
    .await
}

#[tauri::command]
pub async fn layout_delete(tower: State<'_, Shared>, name: String) -> Result<UiState, String> {
    blocking(&tower, move |t| t.layout_delete(&name).map(UiState::from)).await
}

#[tauri::command]
pub async fn item_open(tower: State<'_, Shared>, kind: String, id: String) -> Result<(), String> {
    blocking(&tower, move |t| t.item_open(&kind, &id)).await
}

#[tauri::command]
pub async fn user_folder_rescan(tower: State<'_, Shared>) -> Result<(), String> {
    blocking(&tower, |t| {
        t.user_folder_rescan();
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_event_payload_has_the_contract_names_and_no_empty_options() {
        let payload = ModsChanged::new(&[ModsChangedItem {
            kind: "layout",
            id: "mine".to_owned(),
            change: "added",
            by_app: true,
            source_changed: None,
            valid: true,
            error: None,
        }]);
        assert_eq!(
            serde_json::to_value(payload).unwrap(),
            json!({"items": [{"kind": "layout", "id": "mine", "change": "added",
                "byApp": true, "valid": true}]})
        );
    }
}
