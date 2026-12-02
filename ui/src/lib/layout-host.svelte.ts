// The active layout of the layout host (docs/spec.md 11.4; docs/ipc-mods.md 7 and 9).
// It holds the tree of the active layout. Each change of the operator is an operation of
// `layout-tree.ts` on that tree. After it the host saves the changed copy with `layout_save`
// (rule 1, V15). The first paint uses the built-in `default`, so the window does not flash
// while `ui_state_get` and `layout_get` answer.
// The menu `Layout ▾` (M1.6) and the edit mode (M1.5) use `switchTo` and `apply`.
import { mayFocusTerminal } from "./focus";
import * as ipc from "./ipc";
import { modalOpen } from "./modal";
import { focusTerminal } from "./terminal";
import defaultLayout from "./layouts/default.json";
import {
    type Drop,
    type OpResult,
    type Path,
    addPanel,
    isSplit,
    isStack,
    leaves,
    moveNode,
    nodeAt,
    removeLeaf,
    resizeAt,
    setActive,
    setCollapsed,
} from "./layout-tree";
import type { LayoutFile, LayoutNode, LayoutPanel, LayoutSplit } from "./types";

/** The time between the last change and the save of the changed copy. A drag gives one save. */
const SAVE_MS = 400;

/** The terminal of the active tab: its pane in the terminal leaf. */
function activePane(): HTMLElement | null {
    if (typeof document === "undefined") return null;
    return document.querySelector<HTMLElement>('[data-leaf="terminal"] .pane:not(.hidden)');
}

/** True when the keyboard focus is in the terminal of the active tab. */
export function terminalHasFocus(): boolean {
    const active = typeof document === "undefined" ? null : document.activeElement;
    const xterm = activePane()?.querySelector(".xterm");
    return !!active && !!xterm && xterm.contains(active);
}

// The focus at the last pointer-down (spec 11.4 rule 10). A click on a tab, a strip or a handle moves the focus to
// that control BEFORE the operation runs. So the host notes the focus at the pointer-down (capture phase), and the
// operation of that gesture reads it. The note ends after the click of the gesture.
let pointerHadFocus = false;
if (typeof window !== "undefined") {
    window.addEventListener("pointerdown", () => (pointerHadFocus = terminalHasFocus()), true);
    window.addEventListener("pointerup", () => setTimeout(() => (pointerHadFocus = false), 0), true);
}

class LayoutHost {
    name = $state("default");
    file = $state.raw<LayoutFile>(defaultLayout as LayoutFile);
    /** The last error of a load or a save, for a toast. */
    error = $state<string | null>(null);
    private saveTimer: ReturnType<typeof setTimeout> | null = null;

    get root(): LayoutNode {
        return this.file.root;
    }

    /** Read the active layout of the UI state. A failure keeps `default`. */
    async init(): Promise<void> {
        try {
            const state = await ipc.uiStateGet();
            await this.load(state.layout);
        } catch (e) {
            this.error = ipc.errorText(e);
        }
    }

    private async load(name: string): Promise<void> {
        const file = await ipc.layoutGet(name);
        this.flush();
        this.name = name;
        this.file = file;
    }

    /**
     * Spec 11.4 rule 10. True when the terminal of the active tab had the focus before a change: now, or at the
     * pointer-down of the gesture that makes the change.
     */
    focusBefore(): boolean {
        return terminalHasFocus() || pointerHadFocus;
    }

    /**
     * Give the focus back to the terminal of the active tab after a change, when it had it before and the rule
     * `mayFocusTerminal` permits it (a modal or a text field keeps the focus). It waits for the new boxes.
     */
    giveFocusBack(): void {
        requestAnimationFrame(() => {
            if (terminalHasFocus() || !mayFocusTerminal(document.activeElement, modalOpen())) return;
            const id = activePane()?.dataset.session;
            if (id) focusTerminal(id);
        });
    }

    /** Make `name` the active layout. The sessions stay: the terminal leaf is in each layout. */
    async switchTo(name: string): Promise<boolean> {
        const had = this.focusBefore();
        try {
            await ipc.uiStateSet({ layout: name });
            await this.load(name);
            if (had) this.giveFocusBack();
            return true;
        } catch (e) {
            this.error = ipc.errorText(e);
            return false;
        }
    }

    /** Use the result of an operation. A refused operation changes nothing. */
    apply(result: OpResult): boolean {
        if (!result.ok) return false;
        const had = this.focusBefore();
        this.file = { ...this.file, root: result.root };
        this.scheduleSave();
        if (had) this.giveFocusBack();
        return true;
    }

    /** The path of the leaf of a panel id, or `undefined` when the panel is not in the layout. */
    pathOf(panel: string): Path | undefined {
        return leaves(this.root).find((l) => "panel" in l.leaf && (l.leaf as LayoutPanel).panel === panel)?.path;
    }

    /** The stack that holds a panel, and the index of the panel in it. */
    stackOf(panel: string): { path: Path; index: number } | undefined {
        const path = this.pathOf(panel);
        if (!path || path.length === 0) return undefined;
        const parent = path.slice(0, -1);
        const node = nodeAt(this.root, parent);
        return node && isStack(node) ? { path: parent, index: path[path.length - 1] } : undefined;
    }

    /** Show the tab of a panel in its stack. Nothing when it shows already or is not in the layout. */
    reveal(panel: string): void {
        const at = this.stackOf(panel);
        if (!at) return;
        const stack = nodeAt(this.root, at.path);
        if (stack && isStack(stack) && (stack.active ?? 0) === at.index && !stack.collapsed) return;
        if (stack && isStack(stack) && stack.collapsed) this.apply(setCollapsed(this.root, at.path, false));
        this.apply(setActive(this.root, at.path, at.index));
    }

    setActive(path: Path, index: number): boolean {
        return this.apply(setActive(this.root, path, index));
    }

    setCollapsed(path: Path, collapsed: boolean): boolean {
        return this.apply(setCollapsed(this.root, path, collapsed));
    }

    /** Collapse or open the stack of a panel (the button `»` of the task board). */
    collapsePanel(panel: string, collapsed: boolean): boolean {
        const at = this.stackOf(panel);
        return at ? this.setCollapsed(at.path, collapsed) : false;
    }

    resize(path: Path, index: number, delta: number, pixels: number[], mins: number[]): boolean {
        return this.apply(resizeAt(this.root, path, index, delta, pixels, mins));
    }

    /**
     * A double click on a handle: the children of the split get the sizes of the source layout again (the built-in
     * file or the file of the mod). Nothing when the split is not in the source at the same place.
     */
    async resetSizes(path: Path): Promise<boolean> {
        try {
            const source = await ipc.layoutGet(this.name, true);
            const from = nodeAt(source.root, path);
            const to = nodeAt(this.root, path);
            if (!from || !to || !isSplit(from) || !isSplit(to) || from.children.length !== to.children.length) return false;
            const copy = structuredClone($state.snapshot(this.root)) as LayoutNode;
            const children = (nodeAt(copy, path) as LayoutSplit).children;
            from.children.forEach((child, i) => {
                if (child.size) children[i].size = { ...child.size };
                else delete children[i].size;
            });
            return this.apply({ ok: true, root: copy });
        } catch (e) {
            this.error = ipc.errorText(e);
            return false;
        }
    }

    move(from: Path, drop: Drop): boolean {
        return this.apply(moveNode(this.root, from, drop));
    }

    add(panel: LayoutPanel, drop: Drop): boolean {
        return this.apply(addPanel(this.root, panel, drop));
    }

    remove(path: Path): boolean {
        return this.apply(removeLeaf(this.root, path));
    }

    private scheduleSave(): void {
        if (this.saveTimer) clearTimeout(this.saveTimer);
        this.saveTimer = setTimeout(() => void this.save(), SAVE_MS);
    }

    /** Save a change that waits now, for example before a switch. */
    private flush(): void {
        if (!this.saveTimer) return;
        clearTimeout(this.saveTimer);
        this.saveTimer = null;
        void this.save();
    }

    private async save(): Promise<void> {
        this.saveTimer = null;
        const name = this.name;
        const file = this.file;
        try {
            await ipc.layoutSave(name, file);
        } catch (e) {
            this.error = ipc.errorText(e);
        }
    }
}

export const layoutHost = new LayoutHost();
