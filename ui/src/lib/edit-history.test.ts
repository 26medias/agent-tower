import { describe, expect, it } from "vitest";
import { EditHistory } from "./edit-history";

describe("edit history (design note 5.4: Undo, Redo)", () => {
    it("undoes each step in order, redoes them, and a new step clears the redo list", () => {
        const h = new EditHistory<string>();
        expect(h.canUndo).toBe(false);
        h.push("a");
        h.push("b");
        // Now: "c".
        expect(h.undo("c")).toBe("b");
        expect(h.undo("b")).toBe("a");
        expect(h.undo("a")).toBeUndefined();
        expect(h.redo("a")).toBe("b");
        expect(h.canRedo).toBe(true);
        h.push("b");
        expect(h.canRedo).toBe(false);
        h.clear();
        expect(h.canUndo).toBe(false);
    });
});
