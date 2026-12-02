import { describe, expect, it } from "vitest";
import defaultLayout from "./layouts/default.json";
import focusLayout from "./layouts/focus.json";
import { HEADER, STRIP, distribute, leafBoxes, resolveLayout, terminalBox } from "./layout-size";
import { TERMINAL_MIN_H, TERMINAL_MIN_W, nodeAt } from "./layout-tree";
import type { LayoutFile, LayoutNode, LayoutPanel } from "./types";

const DEFAULT = (defaultLayout as LayoutFile).root;
const FOCUS = (focusLayout as LayoutFile).root;
const T = { core: "terminal" } as const;
const P = (panel: string, extra: Record<string, unknown> = {}) => ({ type: "panel", panel, ...extra }) as LayoutPanel;
/** The layout host is the window less the app bar of 30 px (design note 4.1). */
const H = 800 - 30;

describe("L-3: the sizes", () => {
    it("pixels first, then the weights share the rest", () => {
        const root: LayoutNode = { type: "row", children: [P("x/a", { size: { px: 200 } }), P("x/b"), { ...T, size: { weight: 3 } }] };
        const r = resolveLayout(root, 1000, 600);
        expect(r.root.children.map((c) => c.rect.w)).toEqual([200, 200, 600]);
        expect(r.root.children.map((c) => c.rect.x)).toEqual([0, 200, 400]);
        expect(r.overflow).toBe(false);
    });

    it("a weight child gets its minimum at least; a pixel size below the minimum is clamped", () => {
        const parts = [
            { child: P("x/a", { size: { weight: 1 } }), min: 300 },
            { child: P("x/b", { size: { weight: 9 } }), min: 100 },
            { child: P("x/c", { size: { px: 50 } }), min: 120 },
        ];
        expect(distribute(parts, 1000)).toEqual([300, 580, 120]);
    });

    it("the min of the file is used when it is larger than the panel minimum (rule 9)", () => {
        const root: LayoutNode = { type: "row", children: [P("builtin/agents", { size: { weight: 1 }, min: 400 }), { ...T, size: { weight: 9 } }] };
        expect(resolveLayout(root, 1000, 600).root.children[0].rect.w).toBe(400);
    });

    it("the max of the file caps a weight child, and the others take the rest", () => {
        const root: LayoutNode = { type: "row", children: [P("x/a", { max: 200 }), T] };
        expect(resolveLayout(root, 1000, 600).root.children.map((c) => c.rect.w)).toEqual([200, 800]);
    });

    it("the default layout at 1280 x 800: no collapse; the sizes of design note 4.1", () => {
        const r = resolveLayout(DEFAULT, 1280, H);
        expect(r.autoCollapsed).toEqual([]);
        expect(r.root.children.map((c) => c.rect.w)).toEqual([320, 700, 260]);
        const left = r.root.children[0].children.map((c) => Math.round(c.rect.h));
        expect(left).toEqual([104, 250, 167, 250]);
        expect(terminalBox(r)!.w).toBe(700);
    });

    it("at 900 px the stack at the right edge collapses, and the terminal keeps its minimum", () => {
        for (const root of [DEFAULT, FOCUS]) {
            const r = resolveLayout(root, 900, H);
            expect(r.autoCollapsed).toEqual([[2]]);
            expect(r.root.children[2].rect.w).toBe(STRIP);
            expect(r.root.children[2].collapsed).toBe(true);
            const terminal = terminalBox(r)!;
            expect(terminal.w).toBeGreaterThanOrEqual(480);
            expect(terminal.h).toBeGreaterThanOrEqual(TERMINAL_MIN_H);
            expect(r.overflow).toBe(false);
        }
    });

    it("the collapse order: the right edge first, then the left edge; the terminal never collapses", () => {
        const root: LayoutNode = {
            type: "row",
            children: [
                { type: "stack", children: [P("builtin/agents")] },
                T,
                { type: "stack", children: [P("builtin/office-room")] },
            ],
        };
        expect(resolveLayout(root, 760, 600).autoCollapsed).toEqual([]);
        expect(resolveLayout(root, 700, 600).autoCollapsed).toEqual([[2]]);
        const small = resolveLayout(root, 500, 600);
        expect(small.autoCollapsed).toEqual([[2], [0]]);
        expect(small.root.children.map((c) => c.rect.w)).toEqual([STRIP, 500 - 2 * STRIP, STRIP]);
        const tiny = resolveLayout(root, 300, 600);
        expect(tiny.overflow).toBe(true);
        expect(terminalBox(tiny)!.w).toBe(TERMINAL_MIN_W);
        const terminalStack: LayoutNode = { type: "row", children: [P("x/a"), { type: "stack", children: [T] }] };
        expect(resolveLayout(terminalStack, 300, 600).autoCollapsed).toEqual([]);
    });

    it("the collapse of the operator applies only to a stack at the left or right edge (rule 8)", () => {
        const middle: LayoutNode = {
            type: "row",
            children: [P("x/a"), { type: "stack", collapsed: true, children: [P("x/b")] }, T, { type: "stack", collapsed: true, children: [P("x/c")] }],
        };
        const r = resolveLayout(middle, 1200, 600);
        expect(r.root.children.map((c) => c.collapsed)).toEqual([false, false, false, true]);
        expect(r.root.children[3].rect.w).toBe(STRIP);
        expect(r.autoCollapsed).toEqual([]);
    });

    it("a column whose minimum heights do not fit scrolls", () => {
        const root: LayoutNode = { type: "column", children: [P("builtin/building"), P("builtin/task-board"), T] };
        const r = resolveLayout(root, 800, 400);
        expect(r.root.scroll).toBe(200 + 160 + 160);
        expect(r.root.children.map((c) => c.rect.h)).toEqual([200, 160, 160]);
        expect(resolveLayout(root, 800, 900).root.scroll).toBe(0);
    });

    it("the edit mode gives each stack and each bare leaf a header of 24 px", () => {
        const normal = leafBoxes(resolveLayout(DEFAULT, 1280, H));
        const edit = leafBoxes(resolveLayout(DEFAULT, 1280, H, { editMode: true }));
        const of = (boxes: typeof normal, panel: string) => boxes.find((b) => "panel" in b.leaf && b.leaf.panel === panel)!;
        // The task board: a stack of one tab has no header out of the mode.
        expect(of(edit, "builtin/task-board").rect.h).toBe(of(normal, "builtin/task-board").rect.h - HEADER);
        // The building: a stack of two tabs always has one.
        expect(of(normal, "builtin/building").rect.y).toBe(of(normal, "builtin/floors").rect.y);
        expect(of(normal, "builtin/building").visible).toBe(true);
        expect(of(normal, "builtin/floors").visible).toBe(false);
    });

    it("the content of a collapsed stack is hidden", () => {
        const r = resolveLayout(DEFAULT, 900, H);
        const board = leafBoxes(r).find((b) => "panel" in b.leaf && b.leaf.panel === "builtin/task-board")!;
        expect(board.visible).toBe(false);
        expect(nodeAt(DEFAULT, board.path)).toEqual({ type: "panel", panel: "builtin/task-board" });
    });
});
