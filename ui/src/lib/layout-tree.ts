// The layout tree of V1 (docs/ipc-mods.md section 7; docs/spec.md 11.4 item 1): the check of a
// layout file with the repairs of contract 7.2, the normal form, and the operations of the
// operator (move, remove, add, resize, the active tab, collapse). Pure functions: each one
// returns a new tree and never changes its argument. No Svelte, no DOM.
//
// A node is named by its path: the list of child indexes from the root (`[]` is the root).
import type { LayoutFile, LayoutLeaf, LayoutNode, LayoutPanel, LayoutSize, LayoutSplit, LayoutStack } from "./types";

/** The minimum width of the terminal (contract 7.2 rule 9). */
export const TERMINAL_MIN_W = 320;
/** The minimum height of the terminal (`TERMINAL_MIN`, `sizes.ts`). */
export const TERMINAL_MIN_H = 160;
/** The minimum of a panel whose manifest gives none (contract 2, `panels[].min`). */
export const PANEL_MIN_DEFAULT = { w: 120, h: 120 };
/** The smallest size of a new stack at a window edge (design note 5.5). */
export const EDGE_MIN = 240;
export const MAX_DEPTH = 8;
export const MAX_LEAVES = 64;
export const MAX_BYTES = 256 * 1024;
const NAME = /^[a-z0-9][a-z0-9-]{0,39}$/;

export interface PanelInfo {
    single: boolean;
    min: { w: number; h: number };
}

/** The built-in panels (contract 7.3). */
export const BUILTIN_PANELS: Record<string, PanelInfo> = {
    "builtin/office-header": { single: true, min: { w: 200, h: 72 } },
    "builtin/agents": { single: true, min: { w: 200, h: 120 } },
    "builtin/team-activity": { single: true, min: { w: 200, h: 96 } },
    "builtin/building": { single: true, min: { w: 200, h: 200 } },
    "builtin/floors": { single: true, min: { w: 200, h: 120 } },
    "builtin/office-room": { single: true, min: { w: 240, h: 120 } },
    "builtin/hierarchy": { single: true, min: { w: 240, h: 120 } },
    "builtin/task-board": { single: true, min: { w: 200, h: 160 } },
};

/** What the app knows of a panel id. A panel that it does not know is valid (rule 6). */
export type PanelLookup = (panel: string) => PanelInfo | undefined;
export const builtinLookup: PanelLookup = (panel) => BUILTIN_PANELS[panel];

export type Path = number[];
export type Side = "left" | "right" | "top" | "bottom";

/** Where a node goes (design note 5.5). */
export type Drop =
    /** A tab in the target stack (or beside the target panel leaf), at `index` or at the end. */
    | { kind: "tab"; target: Path; index?: number }
    /** A new stack beside the target, with 50 % of its size. */
    | { kind: "split"; target: Path; side: Side }
    /** A new full-height column (left, right) or full-width row (top, bottom) at the window edge. */
    | { kind: "edge"; side: Side };

// ---- Node helpers ----

export const isTerminal = (node: LayoutNode): node is LayoutLeaf & { core: "terminal" } => "core" in node && node.core === "terminal";
export const isPanel = (node: LayoutNode): node is LayoutPanel => "type" in node && node.type === "panel";
export const isLeaf = (node: LayoutNode): node is LayoutLeaf => isTerminal(node) || isPanel(node);
export const isStack = (node: LayoutNode): node is LayoutStack => "type" in node && node.type === "stack";
export const isSplit = (node: LayoutNode): node is LayoutSplit => "type" in node && (node.type === "row" || node.type === "column");

const clone = <T>(value: T): T => structuredClone(value);

/** The children of a node, or [] for a leaf. */
export function childrenOf(node: LayoutNode): LayoutNode[] {
    return isSplit(node) || isStack(node) ? node.children : [];
}

/** The node at a path, or undefined. */
export function nodeAt(root: LayoutNode, path: Path): LayoutNode | undefined {
    let node: LayoutNode | undefined = root;
    for (const index of path) node = node ? childrenOf(node)[index] : undefined;
    return node;
}

/** Each leaf with its path, in the order of the tree. */
export function leaves(root: LayoutNode): Array<{ path: Path; leaf: LayoutLeaf }> {
    const out: Array<{ path: Path; leaf: LayoutLeaf }> = [];
    const walk = (node: LayoutNode, path: Path) => {
        if (isLeaf(node)) out.push({ path, leaf: node });
        else childrenOf(node).forEach((child, i) => walk(child, [...path, i]));
    };
    walk(root, []);
    return out;
}

export function depthOf(node: LayoutNode): number {
    return 1 + Math.max(0, ...childrenOf(node).map(depthOf));
}

function pathOf(root: LayoutNode, target: LayoutNode): Path | undefined {
    if (root === target) return [];
    const children = childrenOf(root);
    for (let i = 0; i < children.length; i++) {
        const below = pathOf(children[i], target);
        if (below) return [i, ...below];
    }
    return undefined;
}

/** The common fields of a child: size, min, max. */
function common(node: LayoutNode): Pick<LayoutNode, "size" | "min" | "max"> {
    const out: Pick<LayoutNode, "size" | "min" | "max"> = {};
    if (node.size !== undefined) out.size = node.size;
    if (node.min !== undefined) out.min = node.min;
    if (node.max !== undefined) out.max = node.max;
    return out;
}

function withCommon<T extends LayoutNode>(node: T, from: Pick<LayoutNode, "size" | "min" | "max">): T {
    const copy = { ...node };
    delete copy.size;
    delete copy.min;
    delete copy.max;
    return { ...copy, ...from };
}

// ---- The normal form (contract 7.2, rules 2 and 3; design note 5.6) ----

/**
 * The normal form of a tree:
 * - a stack with no child goes away; a row or a column with no child goes away;
 * - a row or a column with one child becomes that child (the child takes its size, min, max);
 * - a row in a row, or a column in a column, merges into its parent. Its children share its size
 *   by their weights; a child with pixels keeps its pixels;
 * - the active index of a stack is clamped to its children.
 * `undefined` when nothing is left.
 */
export function normalize(node: LayoutNode): LayoutNode | undefined {
    if (isLeaf(node)) return node;
    if (isStack(node)) {
        if (node.children.length === 0) return undefined;
        const active = node.active ?? 0;
        if (active < 0 || active >= node.children.length || !Number.isInteger(active)) return { ...node, active: node.children.length - 1 };
        return node;
    }
    const split = node as LayoutSplit;
    const children: LayoutNode[] = [];
    for (const raw of split.children) {
        const child = normalize(raw);
        if (!child) continue;
        if (isSplit(child) && child.type === split.type) children.push(...mergeChildren(child));
        else children.push(child);
    }
    if (children.length === 0) return undefined;
    if (children.length === 1) return withCommon(children[0], common(split));
    return { ...split, children };
}

/** The children of a split that merges into a parent of the same type, with their sizes. */
function mergeChildren(inner: LayoutSplit): LayoutNode[] {
    const outer = inner.size ?? { weight: 1 };
    const weights = inner.children.map((c) => (c.size && "weight" in c.size ? c.size.weight : c.size ? 0 : 1));
    const total = weights.reduce((a, b) => a + b, 0) || 1;
    return inner.children.map((child, i) => {
        if (child.size && "px" in child.size) return child;
        const part = weights[i] / total;
        const size: LayoutSize = "px" in outer ? { px: Math.max(1, Math.round(outer.px * part)) } : { weight: outer.weight * part };
        return { ...child, size };
    });
}

/** Is the tree in normal form? */
export function isNormal(node: LayoutNode, parent?: LayoutNode): boolean {
    if (isLeaf(node)) return true;
    if (isStack(node)) {
        const active = node.active ?? 0;
        return node.children.length > 0 && active >= 0 && active < node.children.length && node.children.every(isLeaf);
    }
    if (node.children.length < 2) return false;
    if (parent && isSplit(parent) && parent.type === node.type) return false;
    return node.children.every((child) => isNormal(child, node));
}

// ---- The check of a layout file (contract 7.1 and 7.2) ----

export type CheckResult = { ok: true; layout: LayoutFile; repairs: string[] } | { ok: false; error: string };

/**
 * Check a layout file. The repairs of rules 2, 3 and 5 are applied (the result has them in
 * `repairs`). A file that breaks another rule gives the first line of the reason. `text` is the
 * text of the file, for the size limit (rule 7).
 */
export function checkLayout(file: unknown, name: string, lookup: PanelLookup = builtinLookup, text?: string): CheckResult {
    const fail = (error: string): CheckResult => ({ ok: false, error });
    if (text !== undefined && new TextEncoder().encode(text).length > MAX_BYTES) return fail(`the file is larger than ${MAX_BYTES / 1024} KB.`);
    if (typeof file !== "object" || file === null || Array.isArray(file)) return fail("the layout is not a JSON object.");
    const top = file as Record<string, unknown>;
    if (top.layout !== 1) return fail('the field "layout" must be 1.');
    if (!NAME.test(name)) return fail(`"${name}" is not a layout name.`);
    if (typeof top.name !== "string") return fail('the field "name" is missing.');
    if (top.name !== name) return fail(`the field "name" is "${top.name}". It must be "${name}", the file name.`);
    for (const field of ["title", "theme"]) {
        if (field in top && typeof top[field] !== "string") return fail(`the field "${field}" must be a text.`);
    }
    if ("requires" in top && !(Array.isArray(top.requires) && top.requires.every((r) => typeof r === "string"))) {
        return fail('the field "requires" must be a list of texts.');
    }
    if (!("root" in top)) return fail('the field "root" is missing.');
    const shape = shapeProblem(top.root, 1);
    if (shape) return fail(shape);
    const raw = top.root as LayoutNode;
    const terminals = leaves(raw).filter((l) => isTerminal(l.leaf)).length;
    if (terminals !== 1) return fail(`the layout has ${terminals} terminal leaves. It must have exactly one.`);
    const count = leaves(raw).length;
    if (count > MAX_LEAVES) return fail(`the layout has ${count} leaves. The limit is ${MAX_LEAVES}.`);

    const repairs: string[] = [];
    // Rule 5: a single panel one time at most. The first stays.
    const seen = new Set<string>();
    const dropped = new Set<LayoutNode>();
    let root = clone(raw);
    for (const { leaf } of leaves(root)) {
        if (!isPanel(leaf) || !lookup(leaf.panel)?.single) continue;
        if (seen.has(leaf.panel)) {
            dropped.add(leaf);
            repairs.push(`the panel "${leaf.panel}" is in the layout more than one time. The first one stays.`);
        }
        seen.add(leaf.panel);
    }
    if (dropped.size > 0) root = withoutNodes(root, dropped) ?? root;
    // Rules 2 and 3.
    if (!isNormal(root)) repairs.push("the tree was put in its normal form (a row in a row, a column in a column, or a node with one child).");
    const normal = normalize(root);
    if (!normal) return fail("the layout has no node.");
    return { ok: true, layout: { ...(clone(top) as LayoutFile), root: normal }, repairs };
}

function withoutNodes(node: LayoutNode, drop: Set<LayoutNode>): LayoutNode | undefined {
    if (drop.has(node)) return undefined;
    if (isSplit(node) || isStack(node)) {
        const children = node.children.map((c) => withoutNodes(c, drop)).filter((c): c is LayoutNode => c !== undefined);
        return { ...node, children } as LayoutNode;
    }
    return node;
}

function sizeProblem(value: unknown): string | null {
    if (value === undefined) return null;
    const size = value as Record<string, unknown>;
    const keys = typeof value === "object" && value !== null ? Object.keys(size) : [];
    const ok = keys.length === 1 && (keys[0] === "px" || keys[0] === "weight") && typeof size[keys[0]] === "number" && (size[keys[0]] as number) > 0;
    return ok ? null : 'a "size" must be {"px": n} or {"weight": n} with n above 0.';
}

function shapeProblem(value: unknown, depth: number): string | null {
    if (depth > MAX_DEPTH) return `the tree is deeper than ${MAX_DEPTH} levels.`;
    if (typeof value !== "object" || value === null || Array.isArray(value)) return "a node is not a JSON object.";
    const node = value as Record<string, unknown>;
    const size = sizeProblem(node.size);
    if (size) return size;
    for (const field of ["min", "max"]) {
        if (field in node && !(typeof node[field] === "number" && (node[field] as number) >= 0)) return `the field "${field}" must be a number of pixels.`;
    }
    if (node.core === "terminal") return null;
    if ("core" in node) return `the core leaf "${String(node.core)}" is not known.`;
    const kind = node.type;
    if (kind === "panel") return typeof node.panel === "string" && node.panel !== "" ? null : 'a "panel" leaf has no "panel" id.';
    if (kind !== "row" && kind !== "column" && kind !== "stack") return typeof kind === "string" ? `the node type "${kind}" is not known.` : 'a node has no "type".';
    if (!Array.isArray(node.children)) return `a "${kind}" node has no "children" list.`;
    if (kind === "stack") {
        if ("active" in node && !(Number.isInteger(node.active) && (node.active as number) >= 0)) return 'the field "active" must be an index.';
        if ("collapsed" in node && typeof node.collapsed !== "boolean") return 'the field "collapsed" must be true or false.';
    }
    for (const child of node.children) {
        const leaf = typeof child === "object" && child !== null && ((child as Record<string, unknown>).type === "panel" || "core" in child);
        if (kind === "stack" && !leaf) return 'a child of a "stack" must be a leaf.';
        const problem = shapeProblem(child, depth + 1);
        if (problem) return problem;
    }
    return null;
}

// ---- Minimums (contract 7.2 rule 9) ----

/** The effective minimum of a leaf, with no `min` of the file: the manifest or the terminal. */
export function leafMin(leaf: LayoutLeaf, lookup: PanelLookup = builtinLookup): { w: number; h: number } {
    if (isTerminal(leaf)) return { w: TERMINAL_MIN_W, h: TERMINAL_MIN_H };
    return lookup((leaf as LayoutPanel).panel)?.min ?? PANEL_MIN_DEFAULT;
}

// ---- Operations ----

export type OpResult = { ok: true; root: LayoutNode } | { ok: false; reason: string };

const refuse = (reason: string): OpResult => ({ ok: false, reason });

/**
 * Normal form after an operation. The tree always keeps its terminal, so it is never empty. A
 * result that breaks rule 7 (the depth, the count of leaves) is refused, so a saved copy is
 * always a valid file.
 */
function done(root: LayoutNode): OpResult {
    const normal = normalize(root);
    if (!normal) return refuse("the layout would be empty.");
    if (depthOf(normal) > MAX_DEPTH) return refuse(`the layout would be deeper than ${MAX_DEPTH} levels.`);
    if (leaves(normal).length > MAX_LEAVES) return refuse(`the layout would have more than ${MAX_LEAVES} panels.`);
    return { ok: true, root: normal };
}

function containsTerminal(node: LayoutNode): boolean {
    return leaves(node).some((l) => isTerminal(l.leaf));
}

/** Remove the node at `path` from its parent, in place. The active index of a stack follows. */
function detach(root: LayoutNode, node: LayoutNode): void {
    const path = pathOf(root, node);
    if (!path || path.length === 0) return;
    const parent = nodeAt(root, path.slice(0, -1)) as LayoutSplit | LayoutStack;
    const index = path[path.length - 1];
    parent.children.splice(index, 1);
    if (isStack(parent)) {
        const active = parent.active ?? 0;
        if (index < active || active >= parent.children.length) parent.active = Math.max(0, active - 1);
    }
}

/** Remove a leaf (design note 5.4: `×`). The terminal cannot be removed. */
export function removeLeaf(root: LayoutNode, path: Path): OpResult {
    const node = nodeAt(root, path);
    if (!node || !isLeaf(node)) return refuse("there is no panel at this place.");
    if (isTerminal(node)) return refuse("The terminal is part of the app. You can move it. You cannot remove it.");
    const copy = clone(root);
    detach(copy, nodeAt(copy, path) as LayoutNode);
    return done(copy);
}

/** Add a panel (`+ Add panel`, design note 5.7). A single panel that is in the tree is refused. */
export function addPanel(root: LayoutNode, panel: LayoutPanel, drop: Drop, lookup: PanelLookup = builtinLookup): OpResult {
    if (lookup(panel.panel)?.single && leaves(root).some((l) => isPanel(l.leaf) && l.leaf.panel === panel.panel)) {
        return refuse(`the panel "${panel.panel}" is in the layout already.`);
    }
    const copy = clone(root);
    const fresh = withCommon(clone(panel), {});
    return place(copy, fresh, drop, lookup);
}

/** Move a leaf or a whole stack to a drop place (design note 5.4 and 5.5). */
export function moveNode(root: LayoutNode, from: Path, drop: Drop, lookup: PanelLookup = builtinLookup): OpResult {
    const moving = nodeAt(root, from);
    if (!moving || !(isLeaf(moving) || isStack(moving))) return refuse("only a panel or a stack can move.");
    if (from.length === 0) return refuse("the whole layout cannot move.");
    const copy = clone(root);
    const node = nodeAt(copy, from) as LayoutNode;
    const target = drop.kind === "edge" ? undefined : targetOf(copy, drop.target);
    if (drop.kind !== "edge" && !target) return refuse("there is no target at this place.");
    // A tab drop on its own stack with one child, or on itself, changes nothing.
    const own = nodeAt(copy, from.slice(0, -1));
    if (drop.kind === "tab" && (target === node || (own !== undefined && target === own && isStack(own) && own.children.length === 1))) {
        return { ok: true, root: clone(root) };
    }
    if (target && pathOf(node, target)) return refuse("a node cannot move into itself.");
    detach(copy, node);
    return place(copy, withCommon(node, {}), drop, lookup, target);
}

/** The target node of a drop: a leaf inside a stack means that stack. */
function targetOf(root: LayoutNode, path: Path): LayoutNode | undefined {
    const node = nodeAt(root, path);
    const parent = path.length > 0 ? nodeAt(root, path.slice(0, -1)) : undefined;
    return node && isLeaf(node) && parent && isStack(parent) ? parent : node;
}

/** Put `node` (a leaf or a stack, detached) at the drop place. `target` is the target node of the tree. */
function place(root: LayoutNode, node: LayoutNode, drop: Drop, lookup: PanelLookup, target?: LayoutNode): OpResult {
    if (drop.kind === "edge") return done(atEdge(root, node, drop.side, lookup));
    const goal = target ?? targetOf(root, drop.target);
    if (!goal) return refuse("there is no target at this place.");
    if (drop.kind === "tab") return tabInto(root, node, goal, drop.index);
    return done(beside(root, node, goal, drop.side));
}

/** A tab drop. The terminal is never a tab with other panels, so it is never hidden by a tab. */
function tabInto(root: LayoutNode, node: LayoutNode, goal: LayoutNode, index?: number): OpResult {
    const added: LayoutLeaf[] = isStack(node) ? node.children : [node as LayoutLeaf];
    if (added.some(isTerminal) || containsTerminal(goal)) return refuse("the terminal cannot share a stack with other panels.");
    if (isStack(goal)) {
        const at = index === undefined ? goal.children.length : Math.max(0, Math.min(index, goal.children.length));
        goal.children.splice(at, 0, ...added);
        goal.active = at;
        return done(root);
    }
    if (isPanel(goal)) {
        const stack: LayoutStack = { type: "stack", ...common(goal), active: 1, children: [withCommon(goal, {}), ...added] };
        return done(replace(root, goal, stack));
    }
    return refuse("a tab drop needs a stack or a panel.");
}

function replace(root: LayoutNode, old: LayoutNode, fresh: LayoutNode): LayoutNode {
    if (root === old) return fresh;
    const path = pathOf(root, old);
    if (!path) return root;
    const parent = nodeAt(root, path.slice(0, -1)) as LayoutSplit | LayoutStack;
    (parent.children as LayoutNode[])[path[path.length - 1]] = fresh;
    return root;
}

const axisOf = (side: Side): "row" | "column" => (side === "left" || side === "right" ? "row" : "column");
const before = (side: Side) => side === "left" || side === "top";

/** A new stack (or the moved stack) beside the target, with half of its size. */
function beside(root: LayoutNode, node: LayoutNode, goal: LayoutNode, side: Side): LayoutNode {
    const fresh = asStack(node);
    const kind = axisOf(side);
    const path = pathOf(root, goal) ?? [];
    const parent = path.length > 0 ? (nodeAt(root, path.slice(0, -1)) as LayoutNode) : undefined;
    if (parent && isSplit(parent) && parent.type === kind) {
        const size = goal.size ?? { weight: 1 };
        const half: LayoutSize = "px" in size ? { px: Math.max(1, Math.round(size.px / 2)) } : { weight: size.weight / 2 };
        goal.size = half;
        fresh.size = { ...half };
        const at = path[path.length - 1] + (before(side) ? 0 : 1);
        parent.children.splice(at, 0, fresh);
        return root;
    }
    const kept = withCommon(goal, { size: { weight: 1 } });
    fresh.size = { weight: 1 };
    const split: LayoutSplit = { type: kind, ...common(goal), children: before(side) ? [fresh, kept] : [kept, fresh] };
    return replace(root, goal, split);
}

/** A new full-height column (left, right) or full-width row (top, bottom) at the window edge. */
function atEdge(root: LayoutNode, node: LayoutNode, side: Side, lookup: PanelLookup): LayoutNode {
    const fresh = asStack(node);
    const kind = axisOf(side);
    const mins = leaves(fresh).map((l) => leafMin(l.leaf, lookup));
    const min = Math.max(...mins.map((m) => (kind === "row" ? m.w : m.h)));
    fresh.size = { px: Math.max(min, EDGE_MIN) };
    if (isSplit(root) && root.type === kind) {
        if (before(side)) root.children.unshift(fresh);
        else root.children.push(fresh);
        return root;
    }
    const rest = withCommon(root, { size: { weight: 1 } });
    return { type: kind, children: before(side) ? [fresh, rest] : [rest, fresh] };
}

/** A leaf as a stack of one tab; a stack as it is. The terminal stays a leaf. */
function asStack(node: LayoutNode): LayoutNode & { size?: LayoutSize } {
    if (isStack(node) || isTerminal(node)) return withCommon(node, {});
    return { type: "stack", active: 0, children: [withCommon(node as LayoutLeaf, {})] };
}

/**
 * Drag the handle between child `index` and child `index + 1` of the split at `path` by `delta`
 * pixels (a positive delta makes the first child larger). `pixels` and `mins` are the sizes and
 * the minimums of the children on the axis of the split, from the resolver. The delta is clamped
 * so that both children keep their minimum (design note 5.3: "A line stops there"). A child with
 * pixels keeps pixels; two weights keep their sum.
 */
export function resizeAt(root: LayoutNode, path: Path, index: number, delta: number, pixels: number[], mins: number[]): OpResult {
    const split = nodeAt(root, path);
    if (!split || !isSplit(split) || index < 0 || index + 1 >= split.children.length) return refuse("there is no handle at this place.");
    const [pa, pb] = [pixels[index], pixels[index + 1]];
    // Each side keeps its minimum, and 1 px at least (a size must be above 0).
    const [ma, mb] = [Math.max(1, mins[index]), Math.max(1, mins[index + 1])];
    const d = Math.max(Math.min(0, -(pa - ma)), Math.min(Math.max(0, pb - mb), delta));
    if (d === 0 || !Number.isFinite(d)) return { ok: true, root: clone(root) };
    const copy = clone(root);
    const children = (nodeAt(copy, path) as LayoutSplit).children;
    const [a, b] = [children[index], children[index + 1]];
    const sa = a.size ?? { weight: 1 };
    const sb = b.size ?? { weight: 1 };
    if ("weight" in sa && "weight" in sb) {
        const sum = sa.weight + sb.weight;
        const total = pa + pb;
        a.size = { weight: (sum * (pa + d)) / total };
        b.size = { weight: (sum * (pb - d)) / total };
    } else {
        if ("px" in sa) a.size = { px: Math.round(pa + d) };
        if ("px" in sb) b.size = { px: Math.round(pb - d) };
    }
    return done(copy);
}

/** Change the active tab of a stack. */
export function setActive(root: LayoutNode, path: Path, index: number): OpResult {
    const stack = nodeAt(root, path);
    if (!stack || !isStack(stack) || index < 0 || index >= stack.children.length) return refuse("there is no tab at this place.");
    const copy = clone(root);
    (nodeAt(copy, path) as LayoutStack).active = index;
    return done(copy);
}

/** Collapse or open a stack. A stack with the terminal never collapses (rule 8). */
export function setCollapsed(root: LayoutNode, path: Path, collapsed: boolean): OpResult {
    const stack = nodeAt(root, path);
    if (!stack || !isStack(stack)) return refuse("there is no stack at this place.");
    if (collapsed && containsTerminal(stack)) return refuse("a stack with the terminal never collapses.");
    const copy = clone(root);
    (nodeAt(copy, path) as LayoutStack).collapsed = collapsed;
    return done(copy);
}
