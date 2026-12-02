// The size resolver of the layout host (docs/spec.md 11.4 item 8; docs/ipc-mods.md 7.2 rules 8
// and 9; design note 4.5). It gives a box to each node of a layout tree for a window size:
// - a size is pixels or a weight. A child with pixels gets its pixels, clamped to its `min` and
//   `max`. The children with a weight share the rest by their weights, each one at its minimum
//   at least;
// - the minimum of a leaf is the larger of the `min` of the file and the `min` of the panel;
// - when the minimum widths do not fit, a stack that touches the right window edge collapses to
//   a strip of 36 px, then a stack at the left edge. The terminal never collapses;
// - when the minimum heights of a column do not fit, the column scrolls.
// Pure functions. No Svelte, no DOM.
import type { LayoutLeaf, LayoutNode, LayoutStack } from "./types";
import { type PanelLookup, type Path, builtinLookup, childrenOf, isLeaf, isSplit, isStack, isTerminal, leafMin } from "./layout-tree";

/** The width of a collapsed stack (design note 4.5; `BOARD_STRIP`, `sizes.ts`). */
export const STRIP = 36;
/** The height of the header of a stack (design note 5.3). */
export const HEADER = 24;

export interface Rect {
    x: number;
    y: number;
    w: number;
    h: number;
}

export interface Resolved {
    path: Path;
    node: LayoutNode;
    /** The box of the node. For a column that scrolls: the visible box. */
    rect: Rect;
    /** A stack that shows only its strip. */
    collapsed: boolean;
    /** The height of the header of a stack or of a leaf in a split (0: no header). */
    header: number;
    /** A column whose minimum heights do not fit: the height of its content. 0: no scroll. */
    scroll: number;
    /** The minimum size of the node on the axis of its parent split (0 for the root and in a stack). The resize handles use it. */
    min: number;
    children: Resolved[];
}

export interface ResolveOptions {
    lookup?: PanelLookup;
    /**
     * The edit mode (design note 5.3): each stack, and each leaf that is a direct child of a row
     * or a column, has a header. Out of the mode, only a stack with 2 or more tabs has one.
     */
    editMode?: boolean;
}

export interface Resolution {
    root: Resolved;
    /** The stacks that the resolver collapsed for the window size (not by the operator). */
    autoCollapsed: Path[];
    /** The minimum widths do not fit, also after each possible collapse. */
    overflow: boolean;
}

type Axis = "row" | "column";
type Size = { w: number; h: number };
const key = (path: Path) => path.join("/");

function headerOf(node: LayoutNode, parent: LayoutNode | undefined, editMode: boolean): number {
    if (isStack(node)) return editMode || node.children.length > 1 ? HEADER : 0;
    if (isLeaf(node) && editMode && (!parent || isSplit(parent))) return HEADER;
    return 0;
}

/** The edge stacks that may collapse, rightmost first, then leftmost first (design note 4.5). */
function edgeStacks(root: LayoutNode): { right: Path[]; left: Path[] } {
    const right: Path[] = [];
    const left: Path[] = [];
    const walk = (node: LayoutNode, path: Path, atLeft: boolean, atRight: boolean, parent?: LayoutNode) => {
        if (isStack(node)) {
            const inRow = parent !== undefined && isSplit(parent) && parent.type === "row";
            const terminal = node.children.some(isTerminal);
            if (inRow && !terminal) {
                if (atRight) right.push(path);
                else if (atLeft) left.push(path);
            }
            return;
        }
        if (!isSplit(node)) return;
        const last = node.children.length - 1;
        node.children.forEach((child, i) => {
            const row = node.type === "row";
            walk(child, [...path, i], atLeft && (!row || i === 0), atRight && (!row || i === last), node);
        });
    };
    walk(root, [], true, true);
    return { right: right.reverse(), left };
}

/** Resolve the boxes of a tree for a host box of `width` x `height`. */
export function resolveLayout(root: LayoutNode, width: number, height: number, options: ResolveOptions = {}): Resolution {
    const lookup = options.lookup ?? builtinLookup;
    const editMode = options.editMode ?? false;
    const edges = edgeStacks(root);
    const allowed = new Set([...edges.right, ...edges.left].map(key));
    // The operator's collapse applies only to an edge stack with no terminal (rule 8).
    const collapsed = new Set<string>();
    const visit = (node: LayoutNode, path: Path) => {
        if (isStack(node) && node.collapsed && allowed.has(key(path))) collapsed.add(key(path));
        childrenOf(node).forEach((c, i) => visit(c, [...path, i]));
    };
    visit(root, []);

    const minOf = (node: LayoutNode, path: Path, parent?: LayoutNode): Size => {
        const axis: Axis | undefined = parent && isSplit(parent) ? parent.type : undefined;
        let size: Size;
        if (isLeaf(node)) {
            const base = leafMin(node, lookup);
            size = { w: base.w, h: base.h + headerOf(node, parent, editMode) };
        } else if (isStack(node)) {
            const inner = node.children.map((c) => leafMin(c, lookup));
            size = { w: Math.max(...inner.map((m) => m.w)), h: Math.max(...inner.map((m) => m.h)) + headerOf(node, parent, editMode) };
            if (collapsed.has(key(path)) && axis === "row") return { w: STRIP, h: size.h };
        } else {
            const inner = childrenOf(node).map((c, i) => minOf(c, [...path, i], node));
            const row = isSplit(node) && node.type === "row";
            const sum = (pick: (s: Size) => number) => inner.reduce((a, s) => a + pick(s), 0);
            const max = (pick: (s: Size) => number) => Math.max(0, ...inner.map(pick));
            size = row ? { w: sum((s) => s.w), h: max((s) => s.h) } : { w: max((s) => s.w), h: sum((s) => s.h) };
        }
        if (node.min !== undefined && axis === "row") size.w = Math.max(size.w, node.min);
        if (node.min !== undefined && axis === "column") size.h = Math.max(size.h, node.min);
        return size;
    };

    const auto: Path[] = [];
    for (const path of [...edges.right, ...edges.left]) {
        if (minOf(root, []).w <= width) break;
        if (collapsed.has(key(path))) continue;
        collapsed.add(key(path));
        auto.push(path);
    }
    const overflow = minOf(root, []).w > width;

    const place = (node: LayoutNode, path: Path, rect: Rect, parent?: LayoutNode): Resolved => {
        const header = headerOf(node, parent, editMode);
        const out: Resolved = { path, node, rect, collapsed: collapsed.has(key(path)), header, scroll: 0, min: 0, children: [] };
        if (isStack(node)) {
            const body = out.collapsed ? { ...rect, w: 0, h: 0 } : { x: rect.x, y: rect.y + header, w: rect.w, h: Math.max(0, rect.h - header) };
            out.children = node.children.map((c, i) => ({ path: [...path, i], node: c, rect: body, collapsed: false, header: 0, scroll: 0, min: 0, children: [] }));
            return out;
        }
        if (!isSplit(node)) return out;
        const row = node.type === "row";
        const length = row ? rect.w : rect.h;
        const parts = node.children.map((child, i) => {
            const m = minOf(child, [...path, i], node);
            const fixed = collapsed.has(key([...path, i])) && row;
            return { child, min: fixed ? STRIP : row ? m.w : m.h, fixed };
        });
        const sizes = distribute(parts, length);
        const total = sizes.reduce((a, b) => a + b, 0);
        if (!row && total > length + 0.5) out.scroll = total;
        let at = row ? rect.x : rect.y;
        out.children = node.children.map((child, i) => {
            const box = row ? { x: at, y: rect.y, w: sizes[i], h: rect.h } : { x: rect.x, y: at, w: rect.w, h: sizes[i] };
            at += sizes[i];
            const resolved = place(child, [...path, i], box, node);
            resolved.min = parts[i].min;
            return resolved;
        });
        return out;
    };

    return { root: place(root, [], { x: 0, y: 0, w: width, h: height }), autoCollapsed: auto, overflow };
}

/**
 * The sizes of the children of a split on its axis. Pixels first (clamped to min and max), then
 * the weights share the rest, each one at its minimum at least and its `max` at most. When the
 * minimums do not fit, the pixel children shrink toward their minimums; then each child gets its
 * minimum, and the sum is larger than `length` (a column scrolls; a row overflows).
 */
export function distribute(parts: Array<{ child: LayoutNode; min: number; fixed?: boolean }>, length: number): number[] {
    const sizes = parts.map(() => 0);
    const free: number[] = [];
    let rest = length;
    parts.forEach((p, i) => {
        const size = p.child.size ?? { weight: 1 };
        const max = p.child.max ?? Infinity;
        if (p.fixed) sizes[i] = p.min;
        else if ("px" in size) sizes[i] = Math.max(p.min, Math.min(size.px, Math.max(max, p.min)));
        else {
            free.push(i);
            return;
        }
        rest -= sizes[i];
    });
    // Weights, with their minimums and maximums (fix each child that hits a limit, then share again).
    let open = [...free];
    let share = Math.max(0, rest);
    for (let round = 0; round <= parts.length && open.length > 0; round++) {
        const weight = (i: number) => {
            const s = parts[i].child.size;
            return s && "weight" in s ? s.weight : 1;
        };
        const total = open.reduce((a, i) => a + weight(i), 0);
        let changed = false;
        for (const i of open) {
            const want = (share * weight(i)) / total;
            const max = Math.max(parts[i].child.max ?? Infinity, parts[i].min);
            const limit = want < parts[i].min ? parts[i].min : want > max ? max : undefined;
            if (limit !== undefined) {
                sizes[i] = limit;
                share -= limit;
                open = open.filter((j) => j !== i);
                changed = true;
            }
        }
        if (!changed) {
            for (const i of open) sizes[i] = (share * weight(i)) / total;
            open = [];
        }
    }
    // Too small: the pixel children give back down to their minimums.
    let over = sizes.reduce((a, b) => a + b, 0) - length;
    if (over > 0) {
        const pixels = parts.map((p, i) => i).filter((i) => !free.includes(i) && !parts[i].fixed);
        const room = pixels.reduce((a, i) => a + (sizes[i] - parts[i].min), 0);
        if (room > 0) {
            const take = Math.min(over, room);
            for (const i of pixels) sizes[i] -= (take * (sizes[i] - parts[i].min)) / room;
            over -= take;
        }
    }
    return sizes;
}

/** Each leaf with its box, for the overlay layer: hidden when its stack shows another tab or is collapsed. */
export function leafBoxes(resolution: Resolution): Array<{ path: Path; leaf: LayoutLeaf; rect: Rect; visible: boolean }> {
    const out: Array<{ path: Path; leaf: LayoutLeaf; rect: Rect; visible: boolean }> = [];
    const walk = (r: Resolved, visible: boolean) => {
        if (isStack(r.node)) {
            const active = (r.node as LayoutStack).active ?? 0;
            r.children.forEach((c, i) => out.push({ path: c.path, leaf: c.node as LayoutLeaf, rect: c.rect, visible: visible && !r.collapsed && i === active }));
            return;
        }
        if (isLeaf(r.node)) {
            const rect = { ...r.rect, y: r.rect.y + r.header, h: Math.max(0, r.rect.h - r.header) };
            out.push({ path: r.path, leaf: r.node, rect, visible });
            return;
        }
        r.children.forEach((c) => walk(c, visible));
    };
    walk(resolution.root, true);
    return out;
}

/** The terminal leaf and its box. */
export function terminalBox(resolution: Resolution): Rect | undefined {
    return leafBoxes(resolution).find((b) => isTerminal(b.leaf))?.rect;
}

