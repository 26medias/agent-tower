//! The repairs of contract 7.2 (rules 2, 3 and 5) and the built-in panel table of 7.3. The UI
//! has the same rules in `ui/src/lib/layout-tree.ts` (`normalize`, `checkLayout`).

use serde_json::{Map, Value};
use std::collections::HashSet;

/// One built-in panel of contract 7.3: the full id, `single`, the minimum width and height.
pub struct BuiltinPanel {
    pub id: &'static str,
    pub single: bool,
    pub min_w: u32,
    pub min_h: u32,
}

/// The built-in panels (contract 7.3; design note 2).
pub const BUILTIN_PANELS: [BuiltinPanel; 8] = [
    panel("builtin/office-header", 200, 72),
    panel("builtin/agents", 200, 120),
    panel("builtin/team-activity", 200, 96),
    panel("builtin/building", 200, 200),
    panel("builtin/floors", 200, 120),
    panel("builtin/office-room", 240, 120),
    panel("builtin/hierarchy", 240, 120),
    panel("builtin/task-board", 200, 160),
];

const fn panel(id: &'static str, min_w: u32, min_h: u32) -> BuiltinPanel {
    BuiltinPanel {
        id,
        single: true,
        min_w,
        min_h,
    }
}

fn is_single(panel: &str) -> bool {
    BUILTIN_PANELS.iter().any(|p| p.id == panel && p.single)
}

fn kind(node: &Value) -> Option<&str> {
    node.get("type").and_then(Value::as_str)
}

fn children_mut(node: &mut Value) -> Option<&mut Vec<Value>> {
    node.get_mut("children").and_then(Value::as_array_mut)
}

/// Apply the repairs to a checked tree (`root`). The result is the repaired root and one line
/// for each kind of repair. `None` when nothing is left (a checked tree has a terminal, so this
/// does not happen).
pub fn repair(root: &Value) -> (Option<Value>, Vec<String>) {
    let mut notes = Vec::new();
    let mut root = root.clone();
    // Rule 5: a single panel one time at most. The first one in the order of the tree stays.
    let mut seen = HashSet::new();
    let mut doubled = Vec::new();
    drop_doubles(&mut root, &mut seen, &mut doubled);
    for id in doubled {
        notes.push(format!(
            "the panel \"{id}\" is in the layout more than one time. The first one stays."
        ));
    }
    // Rules 2 and 3.
    if !is_normal(&root, None) {
        notes.push(
            "the tree was put in its normal form (a row in a row, a column in a column, or a node with one child)."
                .to_owned(),
        );
    }
    (normalize(root), notes)
}

fn drop_doubles(node: &mut Value, seen: &mut HashSet<String>, doubled: &mut Vec<String>) {
    let Some(children) = children_mut(node) else {
        return;
    };
    // In the order of the tree: a child and all that is under it, then the next child.
    let mut kept = Vec::with_capacity(children.len());
    for mut child in std::mem::take(children) {
        let single = (kind(&child) == Some("panel"))
            .then(|| child.get("panel").and_then(Value::as_str))
            .flatten()
            .filter(|id| is_single(id))
            .map(str::to_owned);
        if let Some(id) = single {
            if !seen.insert(id.clone()) {
                if !doubled.contains(&id) {
                    doubled.push(id);
                }
                continue;
            }
        } else {
            drop_doubles(&mut child, seen, doubled);
        }
        kept.push(child);
    }
    *children = kept;
    if kind(node) == Some("stack") {
        let len = node
            .get("children")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let active = node.get("active").and_then(Value::as_u64).unwrap_or(0) as usize;
        if len > 0 && active >= len {
            node["active"] = Value::from(len - 1);
        }
    }
}

/// Is the tree in normal form (no empty stack or split, no split with one child, no row in a row,
/// no column in a column)?
pub fn is_normal(node: &Value, parent: Option<&str>) -> bool {
    let Some(kind) = kind(node) else {
        return true;
    };
    let count = node
        .get("children")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    match kind {
        "stack" => count > 0,
        "row" | "column" => {
            count >= 2
                && parent != Some(kind)
                && node["children"]
                    .as_array()
                    .is_some_and(|c| c.iter().all(|child| is_normal(child, Some(kind))))
        }
        _ => true,
    }
}

const COMMON: [&str; 3] = ["size", "min", "max"];

/// The normal form (design note 5.6). The same rules as `normalize` of the UI.
pub fn normalize(node: Value) -> Option<Value> {
    match kind(&node) {
        Some("stack") => {
            let empty = node
                .get("children")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty);
            (!empty).then_some(node)
        }
        Some(split @ ("row" | "column")) => {
            let split = split.to_owned();
            let mut node = node;
            let raw = std::mem::take(children_mut(&mut node)?);
            let mut children = Vec::new();
            for child in raw {
                let Some(child) = normalize(child) else {
                    continue;
                };
                if kind(&child) == Some(&split) {
                    children.extend(merge_children(child));
                } else {
                    children.push(child);
                }
            }
            match children.len() {
                0 => None,
                1 => {
                    let mut only = children.pop()?;
                    take_common(&mut only, &node);
                    Some(only)
                }
                _ => {
                    node["children"] = Value::Array(children);
                    Some(node)
                }
            }
        }
        _ => Some(node),
    }
}

/// The child that takes the place of a split with one child gets the size, min and max of it.
fn take_common(child: &mut Value, from: &Value) {
    let Some(object) = child.as_object_mut() else {
        return;
    };
    for field in COMMON {
        object.remove(field);
        if let Some(value) = from.get(field) {
            object.insert(field.to_owned(), value.clone());
        }
    }
}

fn weight(node: &Value) -> Option<f64> {
    match node.get("size") {
        None => Some(1.0),
        Some(size) => size.get("weight").and_then(Value::as_f64),
    }
}

/// The children of a split that merges into a parent of the same type. They share its size by
/// their weights; a child with pixels keeps its pixels.
fn merge_children(inner: Value) -> Vec<Value> {
    let outer = inner.get("size").cloned();
    let children = inner
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let total: f64 = children.iter().filter_map(weight).sum::<f64>();
    let total = if total > 0.0 { total } else { 1.0 };
    children
        .into_iter()
        .map(|mut child| {
            let Some(own) = weight(&child) else {
                return child;
            };
            let part = own / total;
            let size = match outer
                .as_ref()
                .and_then(|s| s.get("px"))
                .and_then(Value::as_f64)
            {
                Some(px) => {
                    let mut m = Map::new();
                    m.insert(
                        "px".into(),
                        Value::from((px * part).round().max(1.0) as u64),
                    );
                    m
                }
                None => {
                    let outer_weight = outer
                        .as_ref()
                        .and_then(|s| s.get("weight"))
                        .and_then(Value::as_f64)
                        .unwrap_or(1.0);
                    let mut m = Map::new();
                    m.insert("weight".into(), json_number(outer_weight * part));
                    m
                }
            };
            if let Some(object) = child.as_object_mut() {
                object.insert("size".into(), Value::Object(size));
            }
            child
        })
        .collect()
}

/// A number as JSON: an integer when it has no fraction, so `{"weight": 2}` stays `2`.
fn json_number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// The panel ids of a tree, in order.
pub fn panel_ids(node: &Value, out: &mut Vec<String>) {
    if kind(node) == Some("panel")
        && let Some(id) = node.get("panel").and_then(Value::as_str)
    {
        out.push(id.to_owned());
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            panel_ids(child, out);
        }
    }
}

/// The JSON of `<USER>/builtin/panels.json`: the table of contract 7.3.
pub fn panels_json() -> Value {
    Value::Array(
        BUILTIN_PANELS
            .iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id,
                    "single": p.single,
                    "min": { "w": p.min_w, "h": p.min_h },
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const T: fn() -> Value = || json!({"core": "terminal"});

    fn p(id: &str) -> Value {
        json!({"type": "panel", "panel": id})
    }

    #[test]
    fn rule_2_a_row_in_a_row_merges_with_the_sizes() {
        let root = json!({"type": "row", "children": [T(), {"type": "row", "size": {"weight": 2},
            "children": [p("x/a"), {"type": "panel", "panel": "x/b", "size": {"weight": 3}}]}]});
        let (fixed, notes) = repair(&root);
        assert_eq!(notes.len(), 1);
        assert_eq!(
            fixed.unwrap(),
            json!({"type": "row", "children": [T(),
                {"type": "panel", "panel": "x/a", "size": {"weight": 0.5}},
                {"type": "panel", "panel": "x/b", "size": {"weight": 1.5}}]})
        );
        let px = json!({"type": "column", "children": [T(), {"type": "column", "size": {"px": 300},
            "children": [p("x/a"), {"type": "panel", "panel": "x/b", "size": {"px": 50}}]}]});
        assert_eq!(
            repair(&px).0.unwrap(),
            json!({"type": "column", "children": [T(),
                {"type": "panel", "panel": "x/a", "size": {"px": 300}},
                {"type": "panel", "panel": "x/b", "size": {"px": 50}}]})
        );
    }

    #[test]
    fn rule_3_one_child_takes_the_place_and_an_empty_stack_goes() {
        let root = json!({"type": "row", "children": [
            {"type": "column", "size": {"px": 300}, "min": 250, "children": [p("x/a")]},
            {"type": "stack", "children": []}, T()]});
        assert_eq!(
            repair(&root).0.unwrap(),
            json!({"type": "row", "children": [
                {"type": "panel", "panel": "x/a", "size": {"px": 300}, "min": 250}, T()]})
        );
    }

    #[test]
    fn rule_5_a_single_panel_stays_one_time_the_first_one() {
        let root = json!({"type": "row", "children": [
            {"type": "stack", "active": 1, "children": [p("builtin/agents"), p("builtin/agents")]},
            T(), p("builtin/agents"), p("x/a"), p("x/a")]});
        let (fixed, notes) = repair(&root);
        assert!(notes[0].contains("\"builtin/agents\" is in the layout more than one time"));
        let mut ids = Vec::new();
        panel_ids(fixed.as_ref().unwrap(), &mut ids);
        assert_eq!(ids, ["builtin/agents", "x/a", "x/a"]);
        assert_eq!(fixed.unwrap()["children"][0]["active"], 0);
    }

    #[test]
    fn a_normal_tree_is_not_changed_and_keeps_its_unknown_fields() {
        let root = json!({"type": "row", "note": "mine", "children": [T(),
            {"type": "panel", "panel": "x/a", "extra": {"a": 1}}]});
        assert_eq!(repair(&root), (Some(root.clone()), Vec::new()));
    }
}
