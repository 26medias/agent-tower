// L-14 (docs/spec.md 11.9): the scroll place after a reflow, with a real xterm.
import { Terminal } from "@xterm/xterm";
import { describe, expect, it } from "vitest";
import { restorePlace, scrollPlace } from "./scroll-place";

async function filled(): Promise<Terminal> {
    const term = new Terminal({ cols: 35, rows: 12, scrollback: 5000, allowProposedApi: true });
    // 300 lines of 48 characters: each one wraps at 35 columns, and not at 110.
    const text = Array.from({ length: 300 }, (_, i) => `L${String(i).padStart(3, "0")} ${"x".repeat(43)}`).join("\r\n");
    await new Promise<void>((done) => term.write(text, done));
    return term;
}

/** The text of the logical line at the top of the view. */
function topLine(term: Terminal): string {
    const buffer = term.buffer.active;
    let row = buffer.viewportY;
    while (row > 0 && buffer.getLine(row)?.isWrapped) row -= 1;
    return (buffer.getLine(row)?.translateToString(true) ?? "").slice(0, 4);
}

/** A resize as the host does it: note the place, change the width, put the place back. */
function resize(term: Terminal, cols: number): void {
    const place = scrollPlace(term.buffer.active);
    term.resize(cols, term.rows);
    restorePlace(term, place);
}

describe("L-14: the scroll place after a reflow", () => {
    it("keeps the first logical line of the view when the width goes to 110 columns and back", async () => {
        const term = await filled();
        term.scrollLines(-100);
        const before = topLine(term);
        expect(before).toMatch(/^L\d{3}$/);
        expect(term.buffer.active.viewportY).toBeLessThan(term.buffer.active.baseY);
        resize(term, 110);
        expect(topLine(term)).toBe(before);
        resize(term, 35);
        expect(topLine(term)).toBe(before);
        term.dispose();
    });

    it("keeps a view at the bottom at the bottom", async () => {
        const term = await filled();
        expect(scrollPlace(term.buffer.active)).toEqual({ bottom: true });
        resize(term, 110);
        expect(term.buffer.active.viewportY).toBe(term.buffer.active.baseY);
        resize(term, 35);
        expect(term.buffer.active.viewportY).toBe(term.buffer.active.baseY);
        expect(topLine(term)).not.toBe("");
        term.dispose();
    });
});
