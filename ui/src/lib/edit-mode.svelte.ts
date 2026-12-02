// The edit mode of the layout (design note 5.2 to 5.7; docs/spec.md 11.4 rules 6, 7, 10 and 12).
// - `Ctrl+Shift+L` or `Layout ▾` → `Edit layout` (M1.6) starts it. `Done` keeps the changes, `Cancel` puts back the
//   tree of the start.
// - Each operation of the mode goes through `run`: the tree before it is a step of `Undo`.
// - A keyboard move: `pick` notes the moved node, then the keys choose the target and the zone, `drop` ends it.
// - At the end of the mode the focus goes back to the terminal when it had it at the start (rule 10).
import { EditHistory } from "./edit-history";
import * as ipc from "./ipc";
import { layoutHost } from "./layout-host.svelte";
import { type Drop, type OpResult, type Path, addPanel, moveNode, removeLeaf } from "./layout-tree";
import { panelDrag } from "./panel-drag.svelte";
import type { LayoutNode } from "./types";
import type { ZoneName } from "./drop-zones";
import type { Side } from "./layout-tree";

/** A keyboard move (design note 5.4): the node, then the target unit and its zone, or a window edge. */
export interface Picked {
    from: Path;
    label: string;
    /** The index of the target unit in the list of units of the host. */
    target: number;
    zone: ZoneName;
    /** `Shift` + arrow: a window edge in place of a unit. */
    edge: Side | null;
}

/** How long a panel flashes after a click on its card "in the layout" (design note 5.7). */
export const FLASH_MS = 1500;

class EditMode {
    on = $state(false);
    catalogOpen = $state(false);
    picked = $state<Picked | null>(null);
    /** The panel id that flashes now, or `null`. */
    flash = $state<string | null>(null);
    /** The count of steps, so the buttons see a change of the history. */
    steps = $state(0);
    private history = new EditHistory<LayoutNode>();
    private start: LayoutNode | null = null;
    private focusAtStart = false;
    private flashTimer: ReturnType<typeof setTimeout> | undefined;

    get canUndo(): boolean {
        void this.steps;
        return this.history.canUndo;
    }

    get canRedo(): boolean {
        void this.steps;
        return this.history.canRedo;
    }

    /** `had`: the terminal had the focus before the gesture (the menu `Layout ▾` notes it when it opens). */
    enter(had = layoutHost.focusBefore()): void {
        if (this.on) return;
        this.focusAtStart = had;
        this.start = layoutHost.root;
        this.history.clear();
        this.steps += 1;
        this.picked = null;
        this.catalogOpen = false;
        this.on = true;
    }

    /** `Done`: keep the changes and leave. */
    done(): void {
        this.leave();
    }

    /** `Cancel`: put back the tree of the start and leave. */
    cancel(): void {
        if (!this.on) return;
        if (this.start && this.start !== layoutHost.root) layoutHost.apply({ ok: true, root: this.start });
        this.leave();
    }

    private leave(): void {
        if (!this.on) return;
        panelDrag.cancel();
        this.on = false;
        this.picked = null;
        this.catalogOpen = false;
        this.start = null;
        this.history.clear();
        this.steps += 1;
        // The content is not inert any more after the next paint: then the terminal can take the focus.
        if (this.focusAtStart) layoutHost.giveFocusBack();
        this.focusAtStart = false;
    }

    /** Use the result of an operation of the mode. The tree before it becomes a step of `Undo`. */
    run(result: OpResult): boolean {
        const before = layoutHost.root;
        if (!layoutHost.apply(result)) return false;
        this.history.push(before);
        this.steps += 1;
        return true;
    }

    move(from: Path, drop: Drop): boolean {
        return this.run(moveNode(layoutHost.root, from, drop));
    }

    add(panel: string, drop: Drop): boolean {
        return this.run(addPanel(layoutHost.root, { type: "panel", panel }, drop));
    }

    remove(path: Path): boolean {
        return this.run(removeLeaf(layoutHost.root, path));
    }

    undo(): void {
        const back = this.history.undo(layoutHost.root);
        if (back === undefined) return;
        layoutHost.apply({ ok: true, root: back });
        this.steps += 1;
    }

    redo(): void {
        const next = this.history.redo(layoutHost.root);
        if (next === undefined) return;
        layoutHost.apply({ ok: true, root: next });
        this.steps += 1;
    }

    /** `Reset` in the bar: the tree of the source layout. `Undo` can take it back. */
    async reset(): Promise<void> {
        try {
            const source = await ipc.layoutGet(layoutHost.name, true);
            this.run({ ok: true, root: source.root });
        } catch (e) {
            layoutHost.error = ipc.errorText(e);
        }
    }

    pick(picked: Picked): void {
        this.picked = picked;
    }

    /** Put a picked-up panel back. */
    putBack(): void {
        this.picked = null;
    }

    showFlash(panel: string): void {
        clearTimeout(this.flashTimer);
        this.flash = panel;
        this.flashTimer = setTimeout(() => (this.flash = null), FLASH_MS);
    }
}

export const editMode = new EditMode();
