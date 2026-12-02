//! The layout files of V1 (`docs/ipc-mods.md` section 7; spec 11.4, 11.7).
//!
//! - A source is a built-in layout (`default`, `focus`, in the app) or a file
//!   `<USER>/layouts/<name>.json`. The app never changes a source, except "Save as a new layout"
//!   (a new file) and "Remove" (`delete`).
//! - The changes of the operator go to the changed copy `<STATE>/layouts/<name>.json`. While it
//!   exists, the app uses it and not the source. A changed copy that is not valid is renamed to
//!   `<name>.json.bad`, and the app uses the source (7.4).
//!
//! The check is contract 7.1 and 7.2: the top fields, the node types and fields, exactly one
//! terminal, the depth, the count of leaves and the size of the file. A tree that passes gets
//! the repairs of rules 2, 3 and 5 (`repair.rs`) before the app uses it. Rules 4, 8 and 9 are
//! rules of the layout host (`ui/src/lib/layout-size.ts`). A file of `<USER>/layouts/` that is
//! not valid has its reason in `<USER>/errors/layout-<name>.error` (`sync_errors`).

mod repair;

pub use repair::{BUILTIN_PANELS, BuiltinPanel, is_normal, normalize, panels_json};

use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The built-in layouts, in the order of `layouts_list`.
pub const BUILTIN: [&str; 2] = ["default", "focus"];

/// The layout that applies when there is no other choice.
pub const DEFAULT_LAYOUT: &str = "default";

/// The largest layout file (contract 7.2, rule 7).
pub const MAX_BYTES: u64 = 256 * 1024;
const MAX_DEPTH: usize = 8;
const MAX_LEAVES: usize = 64;

/// The text of a built-in layout. The files are in the UI folder, so that the mock backend of
/// the UI (`ui/src/lib/mock-layouts.ts`) uses the same trees.
fn builtin_text(name: &str) -> Option<&'static str> {
    match name {
        "default" => Some(include_str!("../../../ui/src/lib/layouts/default.json")),
        "focus" => Some(include_str!("../../../ui/src/lib/layouts/focus.json")),
        _ => None,
    }
}

/// An error of a layout command. The text starts with the code of contract 9.2.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    #[error("NOT_FOUND: {0}")]
    NotFound(String),
    #[error("NOT_VALID: {0}")]
    NotValid(String),
    #[error("BAD_NAME: {0}")]
    BadName(String),
    #[error("EXISTS: {0}")]
    Exists(String),
    #[error("BUILTIN: {0}")]
    Builtin(String),
    #[error("BAD_ARGS: {0}")]
    BadArgs(String),
    #[error("{0}")]
    Io(String),
}

pub type Result<T> = std::result::Result<T, LayoutError>;

fn io_error(what: &str, path: &Path, error: io::Error) -> LayoutError {
    LayoutError::Io(format!("cannot {what} {}: {error}", path.display()))
}

/// Where a layout comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Builtin,
    User,
}

/// One row of `layouts_list` (contract 9.1, `LayoutEntry`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutEntry {
    pub name: String,
    pub title: String,
    pub origin: Origin,
    pub changed: bool,
    pub source_changed: bool,
    pub theme: Option<String>,
    pub requires: Vec<String>,
    pub valid: bool,
    pub error: Option<String>,
    pub warnings: Vec<String>,
    pub path: Option<PathBuf>,
    pub error_file: Option<PathBuf>,
}

/// One item of the event `mods-changed` (contract 9.3). M1 sends only the kind `layout`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModsChangedItem {
    /// `mod`, `layout`, `theme` or `user_css`.
    pub kind: &'static str,
    pub id: String,
    /// `added`, `changed` or `removed`.
    pub change: &'static str,
    pub by_app: bool,
    /// Kind `layout` only: a changed copy exists, so the screen keeps the copy.
    pub source_changed: Option<bool>,
    pub valid: bool,
    pub error: Option<String>,
}

/// Is `name` a layout name of contract 7.1 (`^[a-z0-9][a-z0-9-]{0,39}$`)?
pub fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 40
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Check a layout tree for the file `name` (contract 7.1 and 7.2, the part of M1.1). The first
/// line of the reason when it is not valid.
pub fn check(layout: &Value, name: &str) -> std::result::Result<(), String> {
    let top = layout
        .as_object()
        .ok_or("the layout is not a JSON object.")?;
    if top.get("layout").and_then(Value::as_i64) != Some(1) {
        return Err("the field \"layout\" must be 1.".to_owned());
    }
    match top.get("name").and_then(Value::as_str) {
        Some(have) if have == name => {}
        Some(have) => {
            return Err(format!(
                "the field \"name\" is \"{have}\". It must be \"{name}\", the file name."
            ));
        }
        None => return Err("the field \"name\" is missing.".to_owned()),
    }
    for field in ["title", "theme"] {
        if top.get(field).is_some_and(|v| !v.is_string()) {
            return Err(format!("the field \"{field}\" must be a text."));
        }
    }
    if let Some(requires) = top.get("requires") {
        let ok = requires
            .as_array()
            .is_some_and(|list| list.iter().all(Value::is_string));
        if !ok {
            return Err("the field \"requires\" must be a list of texts.".to_owned());
        }
    }
    let root = top.get("root").ok_or("the field \"root\" is missing.")?;
    let mut count = Count::default();
    node(root, 1, &mut count)?;
    if count.terminals != 1 {
        return Err(format!(
            "the layout has {} terminal leaves. It must have exactly one.",
            count.terminals
        ));
    }
    if count.leaves > MAX_LEAVES {
        return Err(format!(
            "the layout has {} leaves. The limit is {MAX_LEAVES}.",
            count.leaves
        ));
    }
    Ok(())
}

/// Check a tree, then apply the repairs of rules 2, 3 and 5. The tree that the app uses.
pub fn checked(layout: &Value, name: &str) -> std::result::Result<Value, String> {
    check(layout, name)?;
    let (root, _) = repair::repair(&layout["root"]);
    let mut tree = layout.clone();
    tree["root"] = root.ok_or("the layout has no node.")?;
    Ok(tree)
}

/// The repair lines of a valid tree (empty when the file needs no repair). For `check`.
pub fn repairs(layout: &Value) -> Vec<String> {
    repair::repair(&layout["root"]).1
}

#[derive(Default)]
struct Count {
    terminals: usize,
    leaves: usize,
}

fn node(value: &Value, depth: usize, count: &mut Count) -> std::result::Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!("the tree is deeper than {MAX_DEPTH} levels."));
    }
    let object = value.as_object().ok_or("a node is not a JSON object.")?;
    if let Some(size) = object.get("size") {
        let ok = size.as_object().is_some_and(|s| {
            s.len() == 1
                && s.iter().all(|(key, n)| {
                    (key == "px" || key == "weight") && n.as_f64().is_some_and(|n| n > 0.0)
                })
        });
        if !ok {
            return Err(
                "a \"size\" must be {\"px\": n} or {\"weight\": n} with n above 0.".to_owned(),
            );
        }
    }
    for field in ["min", "max"] {
        if object
            .get(field)
            .is_some_and(|v| v.as_f64().is_none_or(|n| n < 0.0))
        {
            return Err(format!("the field \"{field}\" must be a number of pixels."));
        }
    }
    if let Some(core) = object.get("core") {
        if core.as_str() != Some("terminal") {
            return Err(format!("the core leaf {core} is not known."));
        }
        count.terminals += 1;
        count.leaves += 1;
        return Ok(());
    }
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or("a node has no \"type\".")?;
    if kind == "stack" {
        if object.get("active").is_some_and(|v| v.as_u64().is_none()) {
            return Err("the field \"active\" must be an index.".to_owned());
        }
        if object.get("collapsed").is_some_and(|v| !v.is_boolean()) {
            return Err("the field \"collapsed\" must be true or false.".to_owned());
        }
    }
    match kind {
        "row" | "column" | "stack" => {
            let children = object
                .get("children")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("a \"{kind}\" node has no \"children\" list."))?;
            for child in children {
                let leaf = child.get("type").and_then(Value::as_str) == Some("panel")
                    || child.get("core").and_then(Value::as_str) == Some("terminal");
                if kind == "stack" && !leaf {
                    return Err("a child of a \"stack\" must be a leaf.".to_owned());
                }
                node(child, depth + 1, count)?;
            }
            Ok(())
        }
        "panel" => {
            if !object
                .get("panel")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.is_empty())
            {
                return Err("a \"panel\" leaf has no \"panel\" id.".to_owned());
            }
            count.leaves += 1;
            Ok(())
        }
        other => Err(format!("the node type \"{other}\" is not known.")),
    }
}

/// Read and parse a layout file: at most `MAX_BYTES`, JSON.
fn read_file(path: &Path) -> std::result::Result<Value, String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err(format!("the file is larger than {} KB.", MAX_BYTES / 1024));
    }
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("the file is not valid JSON: {e}"))
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The layout files of the app: the sources in `<USER>/layouts/` and the changed copies in
/// `<STATE>/layouts/`.
#[derive(Debug, Clone)]
pub struct LayoutStore {
    /// `<USER>`, `~/.config/agent-tower/`.
    pub user_dir: PathBuf,
    /// `<STATE>`, the config folder of the app.
    pub state_dir: PathBuf,
}

impl LayoutStore {
    pub(crate) fn source_path(&self, name: &str) -> PathBuf {
        self.user_dir.join("layouts").join(format!("{name}.json"))
    }

    fn copy_path(&self, name: &str) -> PathBuf {
        self.state_dir.join("layouts").join(format!("{name}.json"))
    }

    fn error_path(&self, name: &str) -> PathBuf {
        self.user_dir
            .join("errors")
            .join(format!("layout-{name}.error"))
    }

    /// The source tree of a layout, checked. `NOT_FOUND:` with no source, `NOT_VALID:` for a
    /// source that is not valid.
    fn source(&self, name: &str) -> Result<Value> {
        if let Some(text) = builtin_text(name) {
            return serde_json::from_str(text)
                .map_err(|e| LayoutError::NotValid(format!("built-in layout {name}: {e}")));
        }
        if !is_name(name) {
            return Err(LayoutError::NotFound(format!(
                "there is no layout \"{name}\"."
            )));
        }
        let path = self.source_path(name);
        if !path.is_file() {
            return Err(LayoutError::NotFound(format!(
                "there is no layout \"{name}\"."
            )));
        }
        let tree = read_file(&path).map_err(|e| LayoutError::NotValid(format!("{name}: {e}")))?;
        checked(&tree, name).map_err(|e| LayoutError::NotValid(format!("{name}: {e}")))
    }

    /// The changed copy of a layout, when it exists and is valid. A copy that is not valid is
    /// renamed to `<name>.json.bad` (7.4).
    fn copy(&self, name: &str) -> Option<Value> {
        let path = self.copy_path(name);
        if !path.is_file() {
            return None;
        }
        match read_file(&path).and_then(|tree| checked(&tree, name)) {
            Ok(tree) => Some(tree),
            Err(_) => {
                let _ = fs::rename(&path, path.with_extension("json.bad"));
                None
            }
        }
    }

    /// The names of the files of `<USER>/layouts/`, in order. A built-in name is left out.
    fn user_names(&self) -> Vec<String> {
        let Ok(read) = fs::read_dir(self.user_dir.join("layouts")) else {
            return Vec::new();
        };
        let mut names: Vec<String> = read
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_file())
            .filter_map(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .and_then(|file| file.strip_suffix(".json"))
                    .map(str::to_owned)
            })
            .collect();
        names.sort();
        names
    }

    /// The warnings of a valid tree (contract 11): a panel of a mod that is not in
    /// `<USER>/mods/`. The panel stays valid (rule 6); its slot shows the card "missing mod".
    fn warnings(&self, tree: &Value) -> Vec<String> {
        let mut ids = Vec::new();
        repair::panel_ids(&tree["root"], &mut ids);
        let mut out: Vec<String> = Vec::new();
        for id in ids {
            let Some((owner, _)) = id.split_once('/') else {
                continue;
            };
            if owner == "builtin" || self.user_dir.join("mods").join(owner).is_dir() {
                continue;
            }
            let line = format!(
                "The panel \"{id}\" needs the mod \"{owner}\". It is not in {}.",
                self.user_dir.join("mods").display()
            );
            if !out.contains(&line) {
                out.push(line);
            }
        }
        out
    }

    /// Write the app files of `<USER>/builtin/` (contract 1): read-only copies of the built-in
    /// layouts and the table of the built-in panels, at each start. M2 adds the themes.
    pub fn write_builtin(&self) -> Result<()> {
        let folder = self.user_dir.join("builtin");
        let mut files: Vec<(PathBuf, String)> = BUILTIN
            .iter()
            .filter_map(|name| {
                builtin_text(name).map(|text| {
                    (
                        folder.join("layouts").join(format!("{name}.json")),
                        text.to_owned(),
                    )
                })
            })
            .collect();
        let panels = serde_json::to_string_pretty(&panels_json())
            .map_err(|e| LayoutError::Io(format!("cannot write panels.json: {e}")))?;
        files.push((folder.join("panels.json"), panels + "\n"));
        for (path, text) in files {
            let parent = path.parent().unwrap_or(&folder);
            fs::create_dir_all(parent).map_err(|e| io_error("make the folder", parent, e))?;
            // A read-only copy from the last start: remove it, then write the new one.
            remove_if_there(&path)?;
            fs::write(&path, text).map_err(|e| io_error("write", &path, e))?;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o444));
        }
        Ok(())
    }

    /// Make `<USER>/errors/layout-<name>.error` agree with the files of `<USER>/layouts/`: the
    /// full reason for a file that is not valid, no file for a valid one or a file that is gone.
    pub fn sync_errors(&self) -> Result<()> {
        let folder = self.user_dir.join("errors");
        fs::create_dir_all(&folder).map_err(|e| io_error("make the folder", &folder, e))?;
        let names = self.user_names();
        for name in &names {
            let path = self.error_path(name);
            match self.list_reason(name) {
                Some(reason) => {
                    let text = format!("{reason}\n");
                    if fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                        fs::write(&path, text).map_err(|e| io_error("write", &path, e))?;
                    }
                }
                None => remove_if_there(&path)?,
            }
        }
        if let Ok(read) = fs::read_dir(&folder) {
            for entry in read.filter_map(|e| e.ok()) {
                let file = entry.file_name();
                let Some(name) = file
                    .to_str()
                    .and_then(|f| f.strip_prefix("layout-"))
                    .and_then(|f| f.strip_suffix(".error"))
                else {
                    continue;
                };
                if !names.iter().any(|n| n == name) {
                    remove_if_there(&entry.path())?;
                }
            }
        }
        Ok(())
    }

    /// The reason why a file of `<USER>/layouts/` is not valid, as `list` gives it, or `None`.
    fn list_reason(&self, name: &str) -> Option<String> {
        if BUILTIN.contains(&name) {
            return Some(format!(
                "\"{name}\" is the name of a built-in layout. Use another name."
            ));
        }
        if !is_name(name) {
            return Some(format!(
                "\"{name}\" is not a layout name: use a-z, 0-9 and \"-\", at most 40 characters."
            ));
        }
        match self.source(name) {
            Ok(_) => None,
            Err(error) => {
                let text = error.to_string();
                let text = text.strip_prefix("NOT_VALID: ").unwrap_or(&text);
                Some(
                    text.strip_prefix(&format!("{name}: "))
                        .unwrap_or(text)
                        .to_owned(),
                )
            }
        }
    }

    /// The names and content fingerprints of the files of `<USER>/layouts/`, for
    /// `user_folder_rescan`. A file that cannot be read has no fingerprint.
    pub fn fingerprints(&self) -> Vec<(String, Option<u64>)> {
        self.user_names()
            .into_iter()
            .map(|name| {
                let print = self.fingerprint(&name);
                (name, print)
            })
            .collect()
    }

    /// The fingerprint of the bytes of `<USER>/layouts/<name>.json`.
    pub fn fingerprint(&self, name: &str) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let bytes = fs::read(self.user_dir.join("layouts").join(format!("{name}.json"))).ok()?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut hasher);
        Some(hasher.finish())
    }

    /// The `<USER>/layouts/` folder.
    pub fn folder(&self) -> PathBuf {
        self.user_dir.join("layouts")
    }

    /// Is `name` a layout of `list`: a built-in layout or a file of `<USER>/layouts/`?
    pub fn exists(&self, name: &str) -> bool {
        BUILTIN.contains(&name) || (is_name(name) && self.source_path(name).is_file())
    }

    /// The row of one layout.
    pub fn entry(&self, name: &str) -> LayoutEntry {
        let builtin = BUILTIN.contains(&name);
        let path = (!builtin).then(|| self.source_path(name));
        let copy = self.copy_path(name);
        let changed = copy.is_file();
        let source_changed = changed
            && path.as_deref().is_some_and(
                |source| matches!((modified(source), modified(&copy)), (Some(s), Some(c)) if s > c),
            );
        let error_file = Some(self.error_path(name)).filter(|file| file.is_file());
        let (tree, error) = if !builtin && !is_name(name) {
            (None, Some(format!("\"{name}\" is not a layout name.")))
        } else {
            match self.source(name) {
                Ok(tree) => (Some(tree), None),
                Err(LayoutError::NotValid(reason)) | Err(LayoutError::NotFound(reason)) => {
                    let reason = reason
                        .strip_prefix(&format!("{name}: "))
                        .unwrap_or(&reason)
                        .to_owned();
                    (None, Some(reason))
                }
                Err(other) => (None, Some(other.to_string())),
            }
        };
        let field = |key: &str| {
            tree.as_ref()
                .and_then(|t| t.get(key))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let requires = tree
            .as_ref()
            .and_then(|t| t.get("requires"))
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        LayoutEntry {
            name: name.to_owned(),
            title: field("title").unwrap_or_else(|| name.to_owned()),
            origin: if builtin {
                Origin::Builtin
            } else {
                Origin::User
            },
            changed,
            source_changed,
            theme: field("theme"),
            requires,
            valid: error.is_none(),
            error: error.map(|e| e.lines().next().unwrap_or_default().to_owned()),
            warnings: tree.as_ref().map(|t| self.warnings(t)).unwrap_or_default(),
            path,
            error_file,
        }
    }

    /// `layouts_list`: the built-in layouts first, then the files of `<USER>/layouts/` in order
    /// of the name. A file with the name of a built-in layout is not valid (7.1).
    pub fn list(&self) -> Vec<LayoutEntry> {
        let mut rows: Vec<LayoutEntry> = BUILTIN.iter().map(|name| self.entry(name)).collect();
        for name in self.user_names() {
            if BUILTIN.contains(&name.as_str()) || !is_name(&name) {
                let path = self.source_path(&name);
                rows.push(LayoutEntry {
                    title: name.clone(),
                    origin: Origin::User,
                    changed: false,
                    source_changed: false,
                    theme: None,
                    requires: Vec::new(),
                    valid: false,
                    error: Some(if BUILTIN.contains(&name.as_str()) {
                        format!("\"{name}\" is the name of a built-in layout. Use another name.")
                    } else {
                        format!("\"{name}\" is not a layout name: use a-z, 0-9 and \"-\", at most 40 characters.")
                    }),
                    warnings: Vec::new(),
                    error_file: Some(self.error_path(&name)).filter(|f| f.is_file()),
                    path: Some(path),
                    name,
                });
            } else {
                rows.push(self.entry(&name));
            }
        }
        rows
    }

    /// `layout_get`: the changed copy, else the source. With `source`, always the source.
    pub fn get(&self, name: &str, source: bool) -> Result<Value> {
        let tree = self.source(name)?;
        if source {
            return Ok(tree);
        }
        Ok(self.copy(name).unwrap_or(tree))
    }

    /// `layout_save`: write the changed copy. The layout needs a source, and `layout.name` must
    /// be `name`.
    pub fn save(&self, name: &str, layout: &Value) -> Result<LayoutEntry> {
        if !self.exists(name) {
            return Err(LayoutError::NotFound(format!(
                "there is no layout \"{name}\"."
            )));
        }
        check(layout, name).map_err(LayoutError::NotValid)?;
        let path = self.copy_path(name);
        write_json(&path, layout)?;
        Ok(self.entry(name))
    }

    /// `layout_reset`: delete the changed copy. No copy: nothing to do.
    pub fn reset(&self, name: &str) -> Result<LayoutEntry> {
        if !self.exists(name) {
            return Err(LayoutError::NotFound(format!(
                "there is no layout \"{name}\"."
            )));
        }
        remove_if_there(&self.copy_path(name))?;
        Ok(self.entry(name))
    }

    /// `layout_save_as`: write the new source `<USER>/layouts/<new_name>.json` with
    /// `layout.name` set to `new_name`, then delete the changed copy of `active`.
    pub fn save_as(&self, new_name: &str, layout: &Value, active: &str) -> Result<()> {
        if !is_name(new_name) || BUILTIN.contains(&new_name) {
            return Err(LayoutError::BadName(format!(
                "\"{new_name}\" cannot be a layout name: use a-z, 0-9 and \"-\", at most 40 characters, not \"default\" or \"focus\"."
            )));
        }
        let path = self.source_path(new_name);
        if path.exists() {
            return Err(LayoutError::Exists(format!(
                "a layout \"{new_name}\" exists. Use another name."
            )));
        }
        let mut layout = layout.clone();
        if let Some(top) = layout.as_object_mut() {
            top.insert("name".to_owned(), Value::String(new_name.to_owned()));
        }
        check(&layout, new_name).map_err(LayoutError::NotValid)?;
        write_json(&path, &layout)?;
        remove_if_there(&self.copy_path(active))?;
        Ok(())
    }

    /// `layout_delete`: delete `<USER>/layouts/<name>.json` and its changed copy.
    pub fn delete(&self, name: &str) -> Result<()> {
        if BUILTIN.contains(&name) {
            return Err(LayoutError::Builtin(format!(
                "\"{name}\" is a built-in layout. It cannot be removed."
            )));
        }
        if !is_name(name) {
            return Err(LayoutError::BadName(format!(
                "\"{name}\" is not a layout name."
            )));
        }
        let path = self.source_path(name);
        if !path.is_file() {
            return Err(LayoutError::NotFound(format!(
                "there is no layout \"{name}\"."
            )));
        }
        fs::remove_file(&path).map_err(|e| io_error("delete", &path, e))?;
        remove_if_there(&self.copy_path(name))?;
        Ok(())
    }
}

/// Write a layout as JSON with 4 spaces: a new file and a rename, so a reader never sees a part.
fn write_json(path: &Path, layout: &Value) -> Result<()> {
    let folder = path.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(folder).map_err(|e| io_error("make the folder", folder, e))?;
    let mut text = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut writer = serde_json::Serializer::with_formatter(&mut text, formatter);
    layout
        .serialize(&mut writer)
        .map_err(|e| LayoutError::Io(format!("cannot write the layout: {e}")))?;
    text.push(b'\n');
    let part = path.with_extension("json.part");
    fs::write(&part, &text).map_err(|e| io_error("write", &part, e))?;
    fs::rename(&part, path).map_err(|e| io_error("write", path, e))
}

fn remove_if_there(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_error("delete", path, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn store() -> (tempfile::TempDir, LayoutStore) {
        let root = tempfile::TempDir::new().unwrap();
        let store = LayoutStore {
            user_dir: root.path().join("user"),
            state_dir: root.path().join("state"),
        };
        (root, store)
    }

    fn tree(name: &str) -> Value {
        json!({"layout": 1, "name": name, "root": {"type": "row", "children": [
            {"type": "panel", "panel": "builtin/agents"},
            {"core": "terminal"}
        ]}})
    }

    #[test]
    fn the_built_in_layouts_are_valid() {
        for name in BUILTIN {
            let text = builtin_text(name).unwrap();
            let value: Value = serde_json::from_str(text).unwrap();
            assert_eq!(check(&value, name), Ok(()), "{name}");
        }
    }

    #[test]
    fn the_check_refuses_the_broken_rules() {
        assert!(check(&tree("a"), "a").is_ok());
        let mut two = tree("a");
        two["root"]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!({"core": "terminal"}));
        assert!(check(&two, "a").unwrap_err().contains("2 terminal leaves"));
        assert!(
            check(&tree("a"), "b")
                .unwrap_err()
                .contains("must be \"b\"")
        );
        let mut version = tree("a");
        version["layout"] = json!(2);
        assert!(check(&version, "a").is_err());
        let mut kind = tree("a");
        kind["root"]["type"] = json!("grid");
        assert!(check(&kind, "a").unwrap_err().contains("\"grid\""));
        let mut deep = json!({"core": "terminal"});
        for _ in 0..8 {
            deep = json!({"type": "row", "children": [deep]});
        }
        let deep = json!({"layout": 1, "name": "a", "root": deep});
        assert!(check(&deep, "a").unwrap_err().contains("deeper"));
    }

    #[test]
    fn the_names_follow_the_pattern() {
        for good in ["a", "mine-2", "0x", &"a".repeat(40)] {
            assert!(is_name(good), "{good}");
        }
        for bad in ["", "-a", "A", "a_b", "a.b", &"a".repeat(41)] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn the_changed_copy_wins_until_reset_and_a_bad_copy_is_set_aside() {
        let (_root, store) = store();
        let source = store.get("default", false).unwrap();
        let mut changed = source.clone();
        changed["title"] = json!("Mine");
        let entry = store.save("default", &changed).unwrap();
        assert!(entry.changed && !entry.source_changed);
        assert_eq!(store.get("default", false).unwrap(), changed);
        assert_eq!(store.get("default", true).unwrap(), source);
        assert!(!store.reset("default").unwrap().changed);
        assert_eq!(store.get("default", false).unwrap(), source);
        // A copy that is not valid: renamed, and the source applies.
        let copy = store.copy_path("default");
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::write(&copy, "{").unwrap();
        assert_eq!(store.get("default", false).unwrap(), source);
        assert!(copy.with_extension("json.bad").is_file() && !copy.exists());
        assert!(matches!(
            store.save("nope", &tree("nope")),
            Err(LayoutError::NotFound(_))
        ));
    }

    #[test]
    fn save_as_and_delete_handle_the_user_files() {
        let (_root, store) = store();
        store
            .save("default", &store.get("default", true).unwrap())
            .unwrap();
        store.save_as("mine", &tree("other"), "default").unwrap();
        assert!(
            !store.entry("default").changed,
            "the copy of the active layout is gone"
        );
        let mine = store.entry("mine");
        assert!(mine.valid && mine.origin == Origin::User, "{mine:?}");
        assert_eq!(store.get("mine", false).unwrap()["name"], "mine");
        assert!(matches!(
            store.save_as("mine", &tree("x"), "default"),
            Err(LayoutError::Exists(_))
        ));
        assert!(matches!(
            store.save_as("focus", &tree("x"), "default"),
            Err(LayoutError::BadName(_))
        ));
        assert!(matches!(
            store.save_as("Bad Name", &tree("x"), "default"),
            Err(LayoutError::BadName(_))
        ));
        let names: Vec<String> = store.list().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["default", "focus", "mine"]);
        assert!(matches!(
            store.delete("default"),
            Err(LayoutError::Builtin(_))
        ));
        store.delete("mine").unwrap();
        assert!(matches!(
            store.delete("mine"),
            Err(LayoutError::NotFound(_))
        ));
    }

    #[test]
    fn a_user_file_that_is_not_valid_is_listed_with_its_reason() {
        let (_root, store) = store();
        let folder = store.user_dir.join("layouts");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("broken.json"), "{").unwrap();
        fs::write(folder.join("focus.json"), tree("focus").to_string()).unwrap();
        let rows = store.list();
        let broken = rows.iter().find(|e| e.name == "broken").unwrap();
        assert!(!broken.valid && broken.error.as_deref().unwrap().contains("not valid JSON"));
        let shadow = rows.iter().filter(|e| e.name == "focus").nth(1).unwrap();
        assert!(!shadow.valid && shadow.origin == Origin::User);
        assert!(matches!(
            store.get("broken", false),
            Err(LayoutError::NotValid(_))
        ));
    }

    fn file(root: Value) -> Value {
        json!({"layout": 1, "name": "t", "root": root})
    }

    fn p(id: &str) -> Value {
        json!({"type": "panel", "panel": id})
    }

    const T: fn() -> Value = || json!({"core": "terminal"});

    /// L-1 (the Rust part): one case for each rule of contract 7.2.
    #[test]
    fn l1_each_rule_of_contract_7_2() {
        // Rule 1: exactly one terminal leaf.
        let none = file(json!({"type": "row", "children": [p("x/a"), p("x/b")]}));
        assert_eq!(
            checked(&none, "t").unwrap_err(),
            "the layout has 0 terminal leaves. It must have exactly one."
        );
        let two = file(json!({"type": "row", "children": [T(), p("x/a"), T()]}));
        assert!(
            checked(&two, "t")
                .unwrap_err()
                .contains("2 terminal leaves")
        );
        // Rule 2: a row in a row merges (the app repairs).
        let nested = file(json!({"type": "row", "children": [T(),
            {"type": "row", "children": [p("x/a"), p("x/b")]}]}));
        let fixed = checked(&nested, "t").unwrap();
        assert_eq!(fixed["root"]["children"].as_array().unwrap().len(), 3);
        assert!(is_normal(&fixed["root"], None) && !repairs(&nested).is_empty());
        // Rule 3: a column with one child becomes the child; a stack with no child goes away.
        let one = file(json!({"type": "row", "children": [T(),
            {"type": "column", "children": [p("x/a")]}, {"type": "stack", "children": []}]}));
        assert_eq!(
            checked(&one, "t").unwrap()["root"],
            json!({"type": "row", "children": [T(), p("x/a")]})
        );
        // Rule 4: a panel leaf as a direct child of a row is valid and needs no repair.
        let bare = file(json!({"type": "row", "children": [T(), p("builtin/agents")]}));
        assert_eq!(checked(&bare, "t").unwrap(), bare);
        assert!(repairs(&bare).is_empty());
        // Rule 5: a single panel one time at most; the first one stays.
        let double = file(
            json!({"type": "row", "children": [p("builtin/agents"), T(), p("builtin/agents")]}),
        );
        assert_eq!(
            checked(&double, "t").unwrap()["root"],
            json!({"type": "row", "children": [p("builtin/agents"), T()]})
        );
        // Rule 6: a panel id that the app does not know is valid.
        assert!(
            checked(
                &file(json!({"type": "row", "children": [T(), p("weather/main")]})),
                "t"
            )
            .is_ok()
        );
        // Rule 7: the depth, the leaves, the size of the file.
        let mut deep = T();
        for i in 0..8 {
            let kind = if i % 2 == 0 { "row" } else { "column" };
            deep = json!({"type": kind, "children": [deep, p("x/a")]});
        }
        assert_eq!(
            checked(&file(deep), "t").unwrap_err(),
            "the tree is deeper than 8 levels."
        );
        let mut many = vec![T()];
        many.extend((0..64).map(|i| p(&format!("x/{i}"))));
        assert_eq!(
            checked(&file(json!({"type": "row", "children": many})), "t").unwrap_err(),
            "the layout has 65 leaves. The limit is 64."
        );
        let (_root, store) = store();
        let folder = store.user_dir.join("layouts");
        fs::create_dir_all(&folder).unwrap();
        let mut big = tree("big");
        big["title"] = json!("a".repeat(MAX_BYTES as usize));
        fs::write(folder.join("big.json"), big.to_string()).unwrap();
        assert_eq!(
            store.entry("big").error.as_deref(),
            Some("the file is larger than 256 KB.")
        );
        // Rule 8: `collapsed` is a boolean; its effect is a rule of the host (layout-size.ts).
        let collapsed = |v: Value| {
            file(
                json!({"type": "row", "children": [T(), {"type": "stack", "collapsed": v, "children": [p("x/a")]}]}),
            )
        };
        assert!(checked(&collapsed(json!(true)), "t").is_ok());
        assert!(
            checked(&collapsed(json!("yes")), "t")
                .unwrap_err()
                .contains("\"collapsed\"")
        );
        // Rule 9: `min` and `max` are pixels; the effective minimum is a rule of the host.
        let min = |v: Value| {
            file(
                json!({"type": "row", "children": [T(), {"type": "panel", "panel": "x/a", "min": v}]}),
            )
        };
        assert!(checked(&min(json!(300)), "t").is_ok());
        assert!(
            checked(&min(json!(-1)), "t")
                .unwrap_err()
                .contains("\"min\"")
        );
        // Rule 10: a field that the app does not know stays.
        let extra = json!({"layout": 1, "name": "t", "author": "Ada", "root": {"type": "row",
            "note": "x", "children": [T(), {"type": "panel", "panel": "x/a", "extra": {"a": 1}}]}});
        assert_eq!(checked(&extra, "t").unwrap(), extra);
    }

    /// L-4: `layout_save` writes the changed copy in the state folder, the source keeps its
    /// bytes, and `layout_reset` deletes the copy.
    #[test]
    fn l4_save_writes_only_the_copy_and_reset_deletes_it() {
        let (_root, store) = store();
        let folder = store.user_dir.join("layouts");
        fs::create_dir_all(&folder).unwrap();
        let source = folder.join("mine.json");
        let bytes = format!("{}\n", tree("mine"));
        fs::write(&source, &bytes).unwrap();
        let mut changed = tree("mine");
        changed["title"] = json!("Changed");
        assert!(store.save("mine", &changed).unwrap().changed);
        let copy = store.state_dir.join("layouts/mine.json");
        assert_eq!(
            serde_json::from_str::<Value>(&fs::read_to_string(&copy).unwrap()).unwrap(),
            changed
        );
        assert_eq!(
            fs::read(&source).unwrap(),
            bytes.as_bytes(),
            "the source has the same bytes"
        );
        let names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["mine.json"], "nothing new in the user folder");
        assert_eq!(store.get("mine", false).unwrap(), changed);
        assert!(!store.reset("mine").unwrap().changed);
        assert!(!copy.exists());
        assert_eq!(fs::read(&source).unwrap(), bytes.as_bytes());
    }

    #[test]
    fn a_panel_of_a_mod_that_is_not_installed_gives_a_warning() {
        let (_root, store) = store();
        let folder = store.user_dir.join("layouts");
        fs::create_dir_all(&folder).unwrap();
        let mut t = tree("mine");
        t["root"]["children"][0]["panel"] = json!("weather/main");
        fs::write(folder.join("mine.json"), t.to_string()).unwrap();
        let entry = store.entry("mine");
        assert!(entry.valid);
        assert_eq!(entry.warnings.len(), 1);
        assert!(
            entry.warnings[0].starts_with("The panel \"weather/main\" needs the mod \"weather\".")
        );
        fs::create_dir_all(store.user_dir.join("mods/weather")).unwrap();
        assert!(store.entry("mine").warnings.is_empty());
    }
}
