// The mock of the M1 commands of docs/ipc-mods.md section 9: the UI state and the layouts. The
// built-in trees are the files that the Rust side includes (crates/core/src/layouts.rs), so the
// mock and the app start from the same layouts. The check here is the part of contract 7 that
// the Rust side has in M1.1: the top fields, the node types, exactly one terminal, the depth.
import type { LayoutEntry, LayoutFile, LayoutNode, ModsChangedItem, UiState } from "./types";
import defaultLayout from "./layouts/default.json";
import focusLayout from "./layouts/focus.json";

const BUILTIN: Record<string, LayoutFile> = {
    default: defaultLayout as LayoutFile,
    focus: focusLayout as LayoutFile,
};
const BUILTIN_THEMES = ["night", "pixel"];
const NAME = /^[a-z0-9][a-z0-9-]{0,39}$/;
const MAX_DEPTH = 8;
const MAX_LEAVES = 64;
/** The user folder of the mock (the place in a path, for `LayoutEntry.path`). */
export const MOCK_USER_DIR = "/home/demo/.config/agent-tower";

const copyOf = <T>(value: T): T => structuredClone(value);

/** The first line of the reason when the tree is not valid, else null. */
export function layoutProblem(layout: unknown, name: string): string | null {
    if (typeof layout !== "object" || layout === null || Array.isArray(layout)) return "the layout is not a JSON object.";
    const top = layout as Record<string, unknown>;
    if (top.layout !== 1) return 'the field "layout" must be 1.';
    if (typeof top.name !== "string") return 'the field "name" is missing.';
    if (top.name !== name) return `the field "name" is "${top.name}". It must be "${name}", the file name.`;
    if (!("root" in top)) return 'the field "root" is missing.';
    const count = { terminals: 0, leaves: 0 };
    const problem = nodeProblem(top.root, 1, count);
    if (problem) return problem;
    if (count.terminals !== 1) return `the layout has ${count.terminals} terminal leaves. It must have exactly one.`;
    if (count.leaves > MAX_LEAVES) return `the layout has ${count.leaves} leaves. The limit is ${MAX_LEAVES}.`;
    return null;
}

function nodeProblem(value: unknown, depth: number, count: { terminals: number; leaves: number }): string | null {
    if (depth > MAX_DEPTH) return `the tree is deeper than ${MAX_DEPTH} levels.`;
    if (typeof value !== "object" || value === null) return "a node is not a JSON object.";
    const node = value as Record<string, unknown>;
    if (node.core === "terminal") {
        count.terminals += 1;
        count.leaves += 1;
        return null;
    }
    const kind = node.type;
    if (kind === "panel") {
        if (typeof node.panel !== "string") return 'a "panel" leaf has no "panel" id.';
        count.leaves += 1;
        return null;
    }
    if (kind === "row" || kind === "column" || kind === "stack") {
        if (!Array.isArray(node.children)) return `a "${kind}" node has no "children" list.`;
        for (const child of node.children as Record<string, unknown>[]) {
            const leaf = child?.type === "panel" || child?.core === "terminal";
            if (kind === "stack" && !leaf) return 'a child of a "stack" must be a leaf.';
            const problem = nodeProblem(child, depth + 1, count);
            if (problem) return problem;
        }
        return null;
    }
    if (typeof kind !== "string") return 'a node has no "type".';
    return `the node type "${kind}" is not known.`;
}

/** The state of the layout mock. `sources` are the files of `<USER>/layouts/`. */
export interface LayoutMockState {
    ui: { layout: string; theme: string };
    sources: Map<string, LayoutFile>;
    copies: Map<string, LayoutFile>;
}

export function createLayoutMock(emit: (event: string, payload: unknown) => void) {
    const state: LayoutMockState = {
        ui: { layout: "default", theme: "night" },
        sources: new Map(),
        copies: new Map(),
    };

    const exists = (name: string) => name in BUILTIN || state.sources.has(name);
    const source = (name: string): LayoutFile => {
        const tree = BUILTIN[name] ?? state.sources.get(name);
        if (!tree) throw `NOT_FOUND: there is no layout "${name}".`;
        const problem = layoutProblem(tree, name);
        if (problem) throw `NOT_VALID: ${name}: ${problem}`;
        return copyOf(tree);
    };

    function entry(name: string): LayoutEntry {
        const builtin = name in BUILTIN;
        const tree = BUILTIN[name] ?? state.sources.get(name);
        const problem = tree ? layoutProblem(tree, name) : `there is no layout "${name}".`;
        return {
            name,
            title: (problem === null && typeof tree?.title === "string" ? tree.title : null) ?? name,
            origin: builtin ? "builtin" : "user",
            changed: state.copies.has(name),
            sourceChanged: false,
            theme: problem === null ? (tree?.theme ?? null) : null,
            requires: problem === null ? (tree?.requires ?? []) : [],
            valid: problem === null,
            error: problem,
            warnings: [],
            path: builtin ? null : `${MOCK_USER_DIR}/layouts/${name}.json`,
            errorFile: null,
        };
    }

    function uiState(): UiState {
        const layout = exists(state.ui.layout) && entry(state.ui.layout).valid ? state.ui.layout : "default";
        return { layout, theme: state.ui.theme, safe: false, modNetwork: "open" };
    }

    function changed(item: ModsChangedItem): void {
        emit("mods-changed", { items: [item] });
    }

    function only(raw: Record<string, unknown> | undefined, names: string[], optional: string[] = []) {
        const a = raw ?? {};
        for (const name of names) if (!(name in a)) throw `missing argument ${name}`;
        for (const name of Object.keys(a)) {
            if (!names.includes(name) && !optional.includes(name)) throw `unexpected argument ${name}`;
        }
        return a;
    }

    /** The result of the command, or `undefined` when the command is not a layout command. */
    function handle(command: string, raw?: Record<string, unknown>): { value: unknown } | undefined {
        switch (command) {
            case "ui_state_get":
                only(raw, []);
                return { value: uiState() };
            case "ui_state_set": {
                const a = only(raw, [], ["layout", "theme"]) as { layout?: string | null; theme?: string | null };
                if (a.layout != null) {
                    if (!exists(a.layout)) throw `NOT_FOUND: there is no layout "${a.layout}".`;
                    const row = entry(a.layout);
                    if (!row.valid) throw `NOT_VALID: ${a.layout}: ${row.error}`;
                }
                if (a.theme != null && !BUILTIN_THEMES.includes(a.theme)) throw `NOT_FOUND: there is no theme "${a.theme}".`;
                if (a.layout != null) state.ui.layout = a.layout;
                if (a.theme != null) state.ui.theme = a.theme;
                return { value: uiState() };
            }
            case "layouts_list": {
                only(raw, []);
                const users = [...state.sources.keys()].sort();
                return { value: [...Object.keys(BUILTIN), ...users].map(entry) };
            }
            case "layout_get": {
                const a = only(raw, ["name"], ["source"]) as { name: string; source?: boolean };
                const tree = source(a.name);
                const copy = state.copies.get(a.name);
                return { value: a.source || !copy ? tree : copyOf(copy) };
            }
            case "layout_save": {
                const a = only(raw, ["name", "layout"]) as { name: string; layout: LayoutFile };
                if (!exists(a.name)) throw `NOT_FOUND: there is no layout "${a.name}".`;
                const problem = layoutProblem(a.layout, a.name);
                if (problem) throw `NOT_VALID: ${problem}`;
                state.copies.set(a.name, copyOf(a.layout));
                return { value: entry(a.name) };
            }
            case "layout_reset": {
                const a = only(raw, ["name"]) as { name: string };
                if (!exists(a.name)) throw `NOT_FOUND: there is no layout "${a.name}".`;
                state.copies.delete(a.name);
                return { value: entry(a.name) };
            }
            case "layout_save_as": {
                const a = only(raw, ["newName", "layout"]) as { newName: string; layout: LayoutFile };
                if (!NAME.test(a.newName) || a.newName in BUILTIN) {
                    throw `BAD_NAME: "${a.newName}" cannot be a layout name: use a-z, 0-9 and "-", at most 40 characters, not "default" or "focus".`;
                }
                if (state.sources.has(a.newName)) throw `EXISTS: a layout "${a.newName}" exists. Use another name.`;
                const tree = { ...copyOf(a.layout), name: a.newName };
                const problem = layoutProblem(tree, a.newName);
                if (problem) throw `NOT_VALID: ${problem}`;
                state.sources.set(a.newName, tree);
                state.copies.delete(uiState().layout);
                state.ui.layout = a.newName;
                changed({ kind: "layout", id: a.newName, change: "added", byApp: true, valid: true });
                return { value: uiState() };
            }
            case "layout_delete": {
                const a = only(raw, ["name"]) as { name: string };
                if (a.name in BUILTIN) throw `BUILTIN: "${a.name}" is a built-in layout. It cannot be removed.`;
                if (!NAME.test(a.name)) throw `BAD_NAME: "${a.name}" is not a layout name.`;
                if (!state.sources.has(a.name)) throw `NOT_FOUND: there is no layout "${a.name}".`;
                state.sources.delete(a.name);
                state.copies.delete(a.name);
                if (state.ui.layout === a.name) state.ui.layout = "default";
                changed({ kind: "layout", id: a.name, change: "removed", byApp: true, valid: false });
                return { value: uiState() };
            }
            case "item_open": {
                const a = only(raw, ["kind", "id"]) as { kind: string; id: string };
                if (!["mod", "layout", "theme", "user_folder"].includes(a.kind)) {
                    throw `BAD_ARGS: "${a.kind}" is not a kind. Use mod, layout, theme or user_folder.`;
                }
                if (a.kind !== "user_folder" && !NAME.test(a.id)) throw `BAD_NAME: "${a.id}" is not a ${a.kind} name.`;
                if (a.kind === "layout" && !exists(a.id)) throw `NOT_FOUND: ${MOCK_USER_DIR}/layouts/${a.id}.json is not there.`;
                if (a.kind === "mod") throw `NOT_FOUND: ${MOCK_USER_DIR}/mods/${a.id} is not there.`;
                return { value: null };
            }
            case "user_folder_rescan":
                only(raw, []);
                return { value: null };
            default:
                return undefined;
        }
    }

    /** For a test or the mock page: a layout file that an agent put in the user folder. */
    function addSource(layout: LayoutFile): void {
        const added = !state.sources.has(layout.name);
        state.sources.set(layout.name, copyOf(layout));
        const problem = layoutProblem(layout, layout.name);
        changed({
            kind: "layout",
            id: layout.name,
            change: added ? "added" : "changed",
            byApp: false,
            ...(state.copies.has(layout.name) ? { sourceChanged: true } : {}),
            valid: problem === null,
            ...(problem === null ? {} : { error: problem }),
        });
    }

    return { handle, addSource, state };
}
