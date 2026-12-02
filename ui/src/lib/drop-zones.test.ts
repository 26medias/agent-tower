import { describe, expect, it } from "vitest";
import { EDGE_STRIP, TOP_STRIP, type Unit, edgeZone, unitZone, zoneAt, zoneNameAt } from "./drop-zones";

// A host of 1000 x 600 with two units side by side: A at the left (400 px), B at the right (600 px).
const host = { w: 1000, h: 600 };
const A: Unit = { path: [0], rect: { x: 0, y: 0, w: 400, h: 600 }, header: { x: 0, y: 0, w: 400, h: 24 }, min: { w: 200, h: 120 } };
const B: Unit = { path: [1], rect: { x: 400, y: 0, w: 600, h: 600 }, header: { x: 400, y: 0, w: 600, h: 24 }, min: { w: 200, h: 120 } };
const small = { w: 120, h: 120 };

describe("drop zones (design note 5.5)", () => {
    it("names the 5 zones of a unit by the 25 % bands, and the header is the centre", () => {
        expect(zoneNameAt(B, 410, 300)).toBe("left");
        expect(zoneNameAt(B, 990, 300)).toBe("right");
        expect(zoneNameAt(B, 700, 100)).toBe("top");
        expect(zoneNameAt(B, 700, 500)).toBe("bottom");
        expect(zoneNameAt(B, 700, 300)).toBe("centre");
        expect(zoneNameAt(B, 410, 10)).toBe("centre");
    });

    it("gives a split with a half-size preview, and a tab drop with the whole unit as the preview", () => {
        expect(unitZone(B, "right", small)).toEqual({ drop: { kind: "split", target: [1], side: "right" }, preview: { x: 700, y: 0, w: 300, h: 600 } });
        expect(unitZone(B, "top", small)?.preview).toEqual({ x: 400, y: 0, w: 600, h: 300 });
        expect(unitZone(B, "centre", small)).toEqual({ drop: { kind: "tab", target: [1] }, preview: B.rect });
    });

    it("has no edge zone when the new stack and the target cannot both keep their minimum", () => {
        expect(unitZone(A, "left", { w: 240, h: 120 })).toBeNull();
        expect(unitZone(A, "left", { w: 200, h: 120 })).not.toBeNull();
        // Under the point the centre zone of that target shows in place of the split.
        expect(zoneAt([A, B], host, 60, 300, { w: 240, h: 120 })?.drop).toEqual({ kind: "tab", target: [0] });
    });

    it("gives the window edge strips before the units, with the min of the panel and 240 px at least", () => {
        expect(zoneAt([A, B], host, EDGE_STRIP - 1, 300, small)).toEqual(edgeZone("left", host, small));
        expect(edgeZone("left", host, small).preview).toEqual({ x: 0, y: 0, w: 240, h: 600 });
        expect(edgeZone("right", host, { w: 300, h: 120 }).preview).toEqual({ x: 700, y: 0, w: 300, h: 600 });
        expect(zoneAt([A, B], host, 500, host.h - 1, small)?.drop).toEqual({ kind: "edge", side: "bottom" });
    });

    it("keeps the headers at the top for tab drops: only the first px of the top strip are the top edge", () => {
        expect(zoneAt([A, B], host, 500, TOP_STRIP - 1, small)?.drop).toEqual({ kind: "edge", side: "top" });
        expect(zoneAt([A, B], host, 500, TOP_STRIP + 2, small)?.drop).toEqual({ kind: "tab", target: [1] });
    });

    it("gives no zone outside the host", () => {
        expect(zoneAt([A, B], host, -1, 300, small)).toBeNull();
        expect(zoneAt([A, B], host, 500, 600, small)).toBeNull();
    });
});
