// A pointer drag of a panel in the edit mode (design note 5.4 and 5.5; docs/spec.md 11.4 rules 6 and 12): a tab
// title or a grip moves a node, a catalog card adds a panel.
// - The drag starts after the pointer moves 4 px. Without that it is a click (`click`, for example a tab change).
// - The dragged element has the pointer capture. The layout host shows the cover layer while `isDragging()` (rule 6).
// - The drop place is computed at the release. A release outside the window, a `pointercancel` or a lost capture
//   cancels the drag: the tree gets no operation (rule 12).
import { outsideWindow, setDragging } from "./drag";
import type { Zone } from "./drop-zones";
import type { Path } from "./layout-tree";

export type DragSource = { kind: "move"; from: Path } | { kind: "add"; panel: string };

/** The distance before a press becomes a drag. */
const START_PX = 4;

interface Pending {
    source: DragSource;
    label: string;
    x0: number;
    y0: number;
    pointerId: number;
    started: boolean;
    click?: () => void;
}

class PanelDrag {
    /** The drag that the screen shows: the ghost at the pointer, and the preview of the zone. */
    current = $state<{ source: DragSource; label: string; x: number; y: number; zone: Zone | null } | null>(null);
    private pending: Pending | null = null;
    /** The layout host sets these two: the zone under a window point, and the drop. */
    zoneFor: (source: DragSource, clientX: number, clientY: number) => Zone | null = () => null;
    drop: (source: DragSource, zone: Zone) => void = () => {};

    /** On `pointerdown` of a tab title, a grip or a card. */
    down(e: PointerEvent, source: DragSource, label: string, click?: () => void): void {
        if (e.button !== 0) return;
        // No focus move and no text selection (rule 12). The focus stays where it was (rule 10).
        e.preventDefault();
        (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
        this.pending = { source, label, x0: e.clientX, y0: e.clientY, pointerId: e.pointerId, started: false, click };
    }

    move(e: PointerEvent): void {
        const p = this.pending;
        if (!p || e.pointerId !== p.pointerId) return;
        // The button was released where the page could not see it.
        if (e.buttons === 0) {
            this.cancel();
            return;
        }
        if (!p.started) {
            if (Math.hypot(e.clientX - p.x0, e.clientY - p.y0) < START_PX) return;
            p.started = true;
            setDragging(true);
        }
        const zone = outsideWindow(e) ? null : this.zoneFor(p.source, e.clientX, e.clientY);
        this.current = { source: p.source, label: p.label, x: e.clientX, y: e.clientY, zone };
    }

    up(e: PointerEvent): void {
        const p = this.pending;
        if (!p || e.pointerId !== p.pointerId) return;
        this.finish();
        if (!p.started) {
            p.click?.();
            return;
        }
        if (outsideWindow(e)) return;
        const zone = this.zoneFor(p.source, e.clientX, e.clientY);
        if (zone) this.drop(p.source, zone);
    }

    /** `pointercancel`, a lost capture, or `Esc`: nothing changes. */
    cancel(): void {
        if (this.pending) this.finish();
    }

    private finish(): void {
        const started = this.pending?.started ?? false;
        this.pending = null;
        this.current = null;
        if (started) setDragging(false);
    }
}

export const panelDrag = new PanelDrag();
