// The store: an answer for a floor that is no longer open does not replace the view (T-124). Four actions take the
// path of the open floor before their call. When the operator opens another floor during the call, the answer of
// the old floor must not become `floorView` of the new one.
import { describe, expect, it } from "vitest";
import * as ipc from "./ipc";
import type { MockControl } from "./mock";
import { store } from "./store.svelte";

const FLOOR = "/home/demo/tower";
const SECOND = "/home/demo/second";
const control = () => (globalThis as unknown as { __towerMock: MockControl }).__towerMock;

describe("the store: an answer of the floor that the operator left", () => {
    it("does not replace the view of the floor that is open now", async () => {
        await store.init();
        expect(await store.openFloor(FLOOR)).toBe(true);
        const second = await ipc.floorOpen(SECOND);
        const lin = store.floorView!.employees.find((e) => e.slug === "eng-lin")!;
        control().proposeRaise(FLOOR, { slug: "eng-sam", accountTools: true });

        const actions: Array<[string, () => Promise<unknown>]> = [
            ["saveEmployee", () => store.saveEmployee({ ...lin, role: "Senior Engineer" })],
            ["answerProposal", () => store.answerProposal("eng-sam", false)],
            ["setFloorDefaults", () => store.setFloorDefaults({ cli: null, model: null, effort: null, policy: null })],
            ["removeEmployee", () => store.removeEmployee("eng-lin")],
        ];
        for (const [name, run] of actions) {
            expect(await store.openFloor(FLOOR), name).toBe(true);
            const pending = run();
            // The operator opens the second floor while the call runs (what `switchTo` and `applyView` do).
            store.openPath = SECOND;
            store.floorView = second;
            const result = await pending;
            if (result !== undefined) expect(result, name).toBe(true);
            expect(store.floorView?.path, name).toBe(SECOND);
        }
    });
});
