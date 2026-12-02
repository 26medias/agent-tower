import { describe, expect, it } from "vitest";
import { createMockBackend, type MockControl } from "./mock";
import { layoutProblem } from "./mock-layouts";
import type { LayoutEntry, LayoutFile, ModsChangedPayload, UiState } from "./types";

const control = () => (globalThis as unknown as { __towerMock: MockControl }).__towerMock;

async function rejected(promise: Promise<unknown>): Promise<string> {
    try {
        await promise;
    } catch (e) {
        return String(e);
    }
    return "";
}

const settle = () => new Promise((r) => setTimeout(r, 20));

describe("mock: the layout commands of docs/ipc-mods.md 9.2", () => {
    it("gives the M1 defaults and the built-in layouts", async () => {
        const b = createMockBackend();
        expect(await b.invoke<UiState>("ui_state_get", {})).toEqual({ layout: "default", theme: "night", safe: false, modNetwork: "open" });
        const list = await b.invoke<LayoutEntry[]>("layouts_list", {});
        expect(list.map((e) => [e.name, e.title, e.origin, e.valid])).toEqual([
            ["default", "Default", "builtin", true],
            ["focus", "Focus", "builtin", true],
        ]);
        const tree = await b.invoke<LayoutFile>("layout_get", { name: "default" });
        expect(layoutProblem(tree, "default")).toBeNull();
    });

    it("keeps the changed copy until reset, and refuses a tree with two terminals", async () => {
        const b = createMockBackend();
        const source = await b.invoke<LayoutFile>("layout_get", { name: "focus" });
        const changed = { ...source, title: "Mine" };
        expect((await b.invoke<LayoutEntry>("layout_save", { name: "focus", layout: changed })).changed).toBe(true);
        expect(await b.invoke("layout_get", { name: "focus" })).toEqual(changed);
        expect(await b.invoke("layout_get", { name: "focus", source: true })).toEqual(source);
        const two = structuredClone(source);
        if ("children" in two.root) two.root.children.push({ core: "terminal" } as never);
        expect(await rejected(b.invoke("layout_save", { name: "focus", layout: two }))).toMatch(/^NOT_VALID: the layout has 2 terminal leaves/);
        expect((await b.invoke<LayoutEntry>("layout_reset", { name: "focus" })).changed).toBe(false);
        expect(await rejected(b.invoke("layout_get", { name: "nope" }))).toMatch(/^NOT_FOUND: /);
        expect(await rejected(b.invoke("layout_save", { name: "focus", tree: source }))).toBe("missing argument layout");
    });

    it("save as and delete send mods-changed with byApp, and move the active layout", async () => {
        const b = createMockBackend();
        const events: ModsChangedPayload[] = [];
        await b.listen<ModsChangedPayload>("mods-changed", (payload) => events.push(payload));
        const tree = await b.invoke<LayoutFile>("layout_get", { name: "default" });
        await b.invoke("layout_save", { name: "default", layout: tree });
        const state = await b.invoke<UiState>("layout_save_as", { newName: "mine", layout: { ...tree, title: "Mine" } });
        expect(state.layout).toBe("mine");
        const list = await b.invoke<LayoutEntry[]>("layouts_list", {});
        expect(list.find((e) => e.name === "default")?.changed).toBe(false);
        expect(list[2]).toMatchObject({ name: "mine", title: "Mine", origin: "user", path: "/home/demo/.config/agent-tower/layouts/mine.json" });
        expect(await rejected(b.invoke("layout_save_as", { newName: "mine", layout: tree }))).toMatch(/^EXISTS: /);
        expect(await rejected(b.invoke("layout_save_as", { newName: "focus", layout: tree }))).toMatch(/^BAD_NAME: /);
        expect(await rejected(b.invoke("layout_delete", { name: "default" }))).toMatch(/^BUILTIN: /);
        expect((await b.invoke<UiState>("layout_delete", { name: "mine" })).layout).toBe("default");
        expect(await rejected(b.invoke("layout_delete", { name: "mine" }))).toMatch(/^NOT_FOUND: /);
        await settle();
        expect(events).toEqual([
            { items: [{ kind: "layout", id: "mine", change: "added", byApp: true, valid: true }] },
            { items: [{ kind: "layout", id: "mine", change: "removed", byApp: true, valid: false }] },
        ]);
    });

    it("stores the active names and refuses an unknown one", async () => {
        const b = createMockBackend();
        expect(await b.invoke<UiState>("ui_state_set", { layout: "focus", theme: "pixel" })).toMatchObject({ layout: "focus", theme: "pixel" });
        expect(await rejected(b.invoke("ui_state_set", { layout: "nope" }))).toMatch(/^NOT_FOUND: /);
        expect(await rejected(b.invoke("ui_state_set", { theme: "nope" }))).toMatch(/^NOT_FOUND: /);
        expect((await b.invoke<UiState>("ui_state_get", {})).layout).toBe("focus");
    });

    it("a file that an agent adds comes as mods-changed with byApp false", async () => {
        const b = createMockBackend();
        const events: ModsChangedPayload[] = [];
        await b.listen<ModsChangedPayload>("mods-changed", (payload) => events.push(payload));
        control().addLayout({ layout: 1, name: "broken", root: { type: "row", children: [] } });
        await settle();
        expect(events[0].items[0]).toMatchObject({ kind: "layout", id: "broken", change: "added", byApp: false, valid: false });
        const row = (await b.invoke<LayoutEntry[]>("layouts_list", {})).find((e) => e.name === "broken");
        expect(row).toMatchObject({ valid: false, error: "the layout has 0 terminal leaves. It must have exactly one." });
        expect(await rejected(b.invoke("ui_state_set", { layout: "broken" }))).toMatch(/^NOT_VALID: /);
    });

    it("item_open refuses a path in the id, and user_folder_rescan answers null", async () => {
        const b = createMockBackend();
        expect(await b.invoke("item_open", { kind: "layout", id: "default" })).toBeNull();
        expect(await rejected(b.invoke("item_open", { kind: "layout", id: "../x" }))).toMatch(/^BAD_NAME: /);
        expect(await rejected(b.invoke("item_open", { kind: "file", id: "x" }))).toMatch(/^BAD_ARGS: /);
        expect(await b.invoke("user_folder_rescan", {})).toBeNull();
    });
});
