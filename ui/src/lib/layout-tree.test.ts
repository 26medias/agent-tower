import { describe, expect, it } from "vitest";
import defaultLayout from "./layouts/default.json";
import focusLayout from "./layouts/focus.json";
import {
    BUILTIN_PANELS,
    type Drop,
    type Path,
    addPanel,
    checkLayout,
    childrenOf,
    depthOf,
    isNormal,
    isPanel,
    isSplit,
    isStack,
    isTerminal,
    leaves,
    moveNode,
    nodeAt,
    removeLeaf,
    resizeAt,
    setActive,
    setCollapsed,
} from "./layout-tree";
import type { LayoutFile, LayoutNode } from "./types";

const DEFAULT = defaultLayout as LayoutFile;
const FOCUS = focusLayout as LayoutFile;
const T = { core: "terminal" } as const;
const P = (panel: string) => ({ type: "panel", panel }) as const;
const file = (root: unknown, extra: Record<string, unknown> = {}) => ({ layout: 1, name: "t", root, ...extra });
const ok = (root: unknown, extra?: Record<string, unknown>) => {
    const r = checkLayout(file(root, extra), "t");
    if (!r.ok) throw new Error(r.error);
    return r;
};
const error = (root: unknown) => {
    const r = checkLayout(file(root), "t");
    return r.ok ? "" : r.error;
};

describe("L-1: the check of a layout file, one case for each rule of contract 7.2", () => {
    it("accepts the built-in layouts with no repair", () => {
        for (const [name, layout] of [["default", DEFAULT], ["focus", FOCUS]] as const) {
            const r = checkLayout(layout, name);
            expect(r).toMatchObject({ ok: true, repairs: [] });
        }
    });

    it("rule 1: exactly one terminal leaf", () => {
        expect(error({ type: "row", children: [P("builtin/agents"), P("builtin/floors")] })).toBe("the layout has 0 terminal leaves. It must have exactly one.");
        expect(error({ type: "row", children: [T, P("builtin/agents"), T] })).toBe("the layout has 2 terminal leaves. It must have exactly one.");
        expect(error({ type: "row", children: [T, { type: "stack", children: [P("x/a"), T] }] })).toMatch(/2 terminal leaves/);
    });

    it("rule 2: a row in a row merges into one row, with the sizes kept", () => {
        const r = ok({ type: "row", children: [T, { type: "row", size: { weight: 2 }, children: [P("x/a"), { ...P("x/b"), size: { weight: 3 } }] }] });
        expect(r.repairs).toHaveLength(1);
        expect(r.layout.root).toEqual({ type: "row", children: [T, { ...P("x/a"), size: { weight: 0.5 } }, { ...P("x/b"), size: { weight: 1.5 } }] });
        const c = ok({ type: "column", children: [T, { type: "column", size: { px: 300 }, children: [P("x/a"), { ...P("x/b"), size: { px: 50 } }] }] });
        expect(c.layout.root).toEqual({ type: "column", children: [T, { ...P("x/a"), size: { px: 300 } }, { ...P("x/b"), size: { px: 50 } }] });
    });

    it("rule 3: a row or column with one child becomes the child; a stack with no child goes away", () => {
        const r = ok({ type: "row", children: [{ type: "column", size: { px: 300 }, min: 250, children: [T] }, { type: "stack", children: [] }] });
        expect(r.layout.root).toEqual({ core: "terminal" });
        const s = ok({ type: "row", children: [T, { type: "column", size: { px: 300 }, min: 250, children: [P("x/a")] }] });
        expect(s.layout.root).toEqual({ type: "row", children: [T, { ...P("x/a"), size: { px: 300 }, min: 250 }] });
    });

    it("rule 4: a panel leaf that is a direct child of a row is valid and stays a leaf", () => {
        const r = ok({ type: "row", children: [T, P("builtin/agents")] });
        expect(r.repairs).toEqual([]);
        expect(r.layout.root).toEqual({ type: "row", children: [T, P("builtin/agents")] });
    });

    it("rule 5: a single panel is kept one time, the first one", () => {
        const r = ok({ type: "row", children: [{ type: "stack", children: [P("builtin/agents"), P("x/a")] }, T, P("builtin/agents")] });
        expect(r.repairs[0]).toMatch(/"builtin\/agents" is in the layout more than one time/);
        expect(leaves(r.layout.root).map((l) => (isPanel(l.leaf) ? l.leaf.panel : "terminal"))).toEqual(["builtin/agents", "x/a", "terminal"]);
        // A panel that is not single can be there two times.
        expect(ok({ type: "row", children: [P("x/a"), T, P("x/a")] }).repairs).toEqual([]);
    });

    it("rule 6: a panel id that the app does not know is valid", () => {
        expect(ok({ type: "row", children: [T, P("weather/main")] }).repairs).toEqual([]);
    });

    it("rule 7: at most 8 levels, 64 leaves and 256 KB", () => {
        let deep: unknown = T;
        for (let i = 0; i < 8; i++) deep = { type: i % 2 ? "row" : "column", children: [deep, P(`x/${i}`)] };
        expect(error(deep)).toBe("the tree is deeper than 8 levels.");
        const many = { type: "row", children: [T, ...Array.from({ length: 64 }, (_, i) => P(`x/${i}`))] };
        expect(error(many)).toBe("the layout has 65 leaves. The limit is 64.");
        const big = file({ type: "row", children: [T, P("x/a")] }, { title: "a".repeat(256 * 1024) });
        expect(checkLayout(big, "t", undefined, JSON.stringify(big))).toEqual({ ok: false, error: "the file is larger than 256 KB." });
    });

    it("rule 8: a stack with the terminal never collapses", () => {
        const root: LayoutNode = { type: "row", children: [{ type: "stack", children: [T] }, P("x/a")] };
        expect(setCollapsed(root, [0], true)).toEqual({ ok: false, reason: "a stack with the terminal never collapses." });
        expect(setCollapsed(root, [0], false).ok).toBe(true);
    });

    it("rule 9: the minimum of a leaf is the manifest minimum, or the terminal minimum", async () => {
        const { leafMin } = await import("./layout-tree");
        expect(leafMin({ core: "terminal" })).toEqual({ w: 320, h: 160 });
        expect(leafMin(P("builtin/office-room"))).toEqual({ w: 240, h: 120 });
        expect(leafMin(P("weather/main"))).toEqual({ w: 120, h: 120 });
        expect(leafMin(P("weather/main"), () => ({ single: false, min: { w: 300, h: 50 } }))).toEqual({ w: 300, h: 50 });
    });

    it("rule 10: a field that the app does not know stays", () => {
        const r = ok({ type: "row", note: "mine", children: [T, { ...P("x/a"), extra: { a: 1 } }] }, { author: "Ada" });
        expect(r.layout.author).toBe("Ada");
        expect(r.layout.root).toMatchObject({ note: "mine", children: [T, { extra: { a: 1 } }] });
    });

    it("refuses a broken shape with a reason", () => {
        expect(checkLayout({ layout: 2, name: "t", root: T }, "t")).toEqual({ ok: false, error: 'the field "layout" must be 1.' });
        expect(checkLayout(file(T), "u")).toMatchObject({ ok: false, error: 'the field "name" is "t". It must be "u", the file name.' });
        expect(error({ type: "grid", children: [T] })).toBe('the node type "grid" is not known.');
        expect(error({ type: "stack", children: [{ type: "row", children: [T, P("x/a")] }] })).toBe('a child of a "stack" must be a leaf.');
        expect(error({ type: "row", children: [T, { ...P("x/a"), size: { px: 0 } }] })).toMatch(/"size" must be/);
        expect(error({ type: "row", children: [T, { ...P("x/a"), size: { px: 10, weight: 1 } }] })).toMatch(/"size" must be/);
    });
});

describe("the operations of the tree", () => {
    const tree = (): LayoutNode => structuredClone(DEFAULT.root);
    const pathOfPanel = (root: LayoutNode, panel: string): Path => leaves(root).find((l) => isPanel(l.leaf) && l.leaf.panel === panel)!.path;
    const pathOfTerminal = (root: LayoutNode): Path => leaves(root).find((l) => isTerminal(l.leaf))!.path;
    const must = (r: ReturnType<typeof moveNode>) => {
        if (!r.ok) throw new Error(r.reason);
        return r.root;
    };

    it("remove: the terminal is refused; the last panel of a stack removes the stack", () => {
        const root = tree();
        expect(removeLeaf(root, pathOfTerminal(root))).toEqual({ ok: false, reason: "The terminal is part of the app. You can move it. You cannot remove it." });
        const after = must(removeLeaf(root, pathOfPanel(root, "builtin/task-board")));
        expect(isSplit(after) && after.children).toHaveLength(2);
        expect(root).toEqual(DEFAULT.root);
    });

    it("move: a tab to a split, to a stack, and to a window edge", () => {
        const root = tree();
        const split = must(moveNode(root, pathOfPanel(root, "builtin/hierarchy"), { kind: "split", target: pathOfTerminal(root), side: "left" }));
        const t = pathOfTerminal(split);
        const row = nodeAt(split, t.slice(0, -1))!;
        expect(isSplit(row) && row.type).toBe("row");
        expect(childrenOf(row)[0]).toMatchObject({ type: "stack", children: [P("builtin/hierarchy")] });
        const tab = must(moveNode(root, pathOfPanel(root, "builtin/floors"), { kind: "tab", target: pathOfPanel(root, "builtin/task-board") }));
        const board = nodeAt(tab, pathOfPanel(tab, "builtin/task-board").slice(0, -1))!;
        expect(board).toMatchObject({ type: "stack", active: 1, children: [P("builtin/task-board"), P("builtin/floors")] });
        const edge = must(moveNode(root, pathOfPanel(root, "builtin/agents"), { kind: "edge", side: "right" }));
        const last = childrenOf(edge).at(-1)!;
        expect(last).toMatchObject({ type: "stack", size: { px: 240 }, children: [P("builtin/agents")] });
        for (const r of [split, tab, edge]) expect(isNormal(r)).toBe(true);
    });

    it("move: the terminal moves, but never into a tab with other panels", () => {
        const root = tree();
        expect(moveNode(root, pathOfTerminal(root), { kind: "tab", target: pathOfPanel(root, "builtin/agents") })).toEqual({ ok: false, reason: "the terminal cannot share a stack with other panels." });
        const moved = must(moveNode(root, pathOfTerminal(root), { kind: "split", target: pathOfPanel(root, "builtin/task-board"), side: "bottom" }));
        expect(leaves(moved).filter((l) => isTerminal(l.leaf))).toHaveLength(1);
        expect(isNormal(moved)).toBe(true);
    });

    it("add: a single panel that is in the layout is refused", () => {
        const root = tree();
        expect(addPanel(root, P("builtin/agents"), { kind: "edge", side: "left" })).toEqual({ ok: false, reason: 'the panel "builtin/agents" is in the layout already.' });
        const added = must(addPanel(root, P("weather/main"), { kind: "tab", target: pathOfPanel(root, "builtin/building") }));
        expect(leaves(added)).toHaveLength(leaves(root).length + 1);
    });

    it("resize: the delta stops at the minimums; weights keep their sum; pixels stay pixels", () => {
        const root: LayoutNode = { type: "row", children: [{ ...P("x/a"), size: { weight: 1 } }, { ...T, size: { weight: 3 } }, { ...P("x/b"), size: { px: 200 } }] };
        const w = must(resizeAt(root, [], 0, 50, [200, 600, 200], [120, 320, 120]));
        expect(childrenOf(w).map((c) => c.size)).toEqual([{ weight: 1.25 }, { weight: 2.75 }, { px: 200 }]);
        const stop = must(resizeAt(root, [], 0, 1000, [200, 600, 200], [120, 320, 120]));
        expect(childrenOf(stop)[1].size).toEqual({ weight: (4 * 320) / 800 });
        const px = must(resizeAt(root, [], 1, 500, [200, 600, 200], [120, 320, 120]));
        expect(childrenOf(px)[2].size).toEqual({ px: 120 });
    });

    it("the active tab", () => {
        const root = tree();
        const stack = pathOfPanel(root, "builtin/floors").slice(0, -1);
        const r = must(setActive(root, stack, 1));
        expect((nodeAt(r, stack) as { active: number }).active).toBe(1);
        expect(setActive(root, stack, 5).ok).toBe(false);
    });
});

// ---- L-2: random lists of operations ----

function random(seed: number): () => number {
    let a = seed >>> 0;
    return () => {
        a = (a + 0x6d2b79f5) >>> 0;
        let t = a;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

function allPaths(root: LayoutNode): Path[] {
    const out: Path[] = [];
    const walk = (node: LayoutNode, path: Path) => {
        out.push(path);
        childrenOf(node).forEach((c, i) => walk(c, [...path, i]));
    };
    walk(root, []);
    return out;
}

const SIDES = ["left", "right", "top", "bottom"] as const;
const EXTRA = ["weather/main", "notes/pad", ...Object.keys(BUILTIN_PANELS)];

function step(root: LayoutNode, next: () => number): { name: string; result: ReturnType<typeof moveNode> } {
    const pick = <T>(list: readonly T[]): T => list[Math.floor(next() * list.length)];
    const paths = allPaths(root);
    const movable = paths.filter((p) => p.length > 0 && (isStack(nodeAt(root, p)!) || !isSplit(nodeAt(root, p)!)));
    const drop = (): Drop => {
        const r = next();
        if (r < 0.2) return { kind: "edge", side: pick(SIDES) };
        if (r < 0.6) return { kind: "split", target: pick(paths), side: pick(SIDES) };
        return { kind: "tab", target: pick(paths), index: Math.floor(next() * 4) };
    };
    const kind = next();
    const skip = (name: string) => ({ name, result: { ok: false as const, reason: "nothing to pick" } });
    if (kind < 0.35) return movable.length ? { name: "move", result: moveNode(root, pick(movable), drop()) } : skip("move");
    if (kind < 0.55) {
        const leaf = pick(leaves(root)).path;
        return { name: "remove", result: removeLeaf(root, leaf) };
    }
    if (kind < 0.75) return { name: "add", result: addPanel(root, P(pick(EXTRA)), drop()) };
    if (kind < 0.9) {
        const splits = paths.filter((p) => isSplit(nodeAt(root, p)!));
        if (splits.length === 0) return skip("resize");
        const at = pick(splits);
        const n = childrenOf(nodeAt(root, at)!).length;
        const pixels = Array.from({ length: n }, () => 100 + next() * 400);
        const mins = pixels.map((p) => p * next());
        return { name: "resize", result: resizeAt(root, at, Math.floor(next() * (n - 1)), (next() - 0.5) * 600, pixels, mins) };
    }
    const stacks = paths.filter((p) => isStack(nodeAt(root, p)!));
    if (stacks.length === 0) return { name: "active", result: { ok: true, root } };
    const s = pick(stacks);
    return { name: "active", result: setActive(root, s, Math.floor(next() * childrenOf(nodeAt(root, s)!).length)) };
}

describe("L-2: after each list of move, remove, add, resize, the tree is valid and in normal form, with one terminal", () => {
    it("holds for 400 random lists of 40 operations", () => {
        let applied = 0;
        for (let seed = 1; seed <= 400; seed++) {
            const next = random(seed);
            let root: LayoutNode = structuredClone((seed % 2 ? DEFAULT : FOCUS).root);
            const done: string[] = [];
            for (let i = 0; i < 40; i++) {
                const before = structuredClone(root);
                const { name, result } = step(root, next);
                expect(root, `seed ${seed}: ${name} changed its argument`).toEqual(before);
                if (!result.ok) continue;
                done.push(name);
                applied += 1;
                root = result.root;
                const where = `seed ${seed}, after ${done.join(", ")}`;
                const check = checkLayout({ layout: 1, name: "t", root }, "t");
                expect(check, `${where}: ${check.ok ? "" : check.error}`).toMatchObject({ ok: true, repairs: [] });
                expect(isNormal(root), where).toBe(true);
                expect(leaves(root).filter((l) => isTerminal(l.leaf)), where).toHaveLength(1);
                expect(depthOf(root), where).toBeLessThanOrEqual(8);
                const singles = leaves(root).flatMap((l) => (isPanel(l.leaf) && BUILTIN_PANELS[l.leaf.panel]?.single ? [l.leaf.panel] : []));
                expect(new Set(singles).size, where).toBe(singles.length);
            }
        }
        // The lists really change the tree (not only refusals).
        expect(applied).toBeGreaterThan(400 * 15);
    });
});
