import { describe, expect, it } from "vitest";
import { isDragging, onDragEnd, setDragging } from "./drag";

describe("drag: the state of a handle drag (T-125)", () => {
    it("runs each end function once at the end of a drag, and not after it stops", () => {
        let count = 0;
        const stop = onDragEnd(() => (count += 1));
        setDragging(true);
        expect(isDragging()).toBe(true);
        expect(count).toBe(0);
        setDragging(false);
        setDragging(false);
        expect(isDragging()).toBe(false);
        expect(count).toBe(1);
        stop();
        setDragging(true);
        setDragging(false);
        expect(count).toBe(1);
    });
});
