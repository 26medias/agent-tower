import { describe, expect, it } from "vitest";
import { InputSource, OPERATOR_WINDOW_MS, forwardInput } from "./input-source";

describe("InputSource", () => {
    it("is not operator input with no operator event", () => {
        const source = new InputSource(() => 1000);
        expect(source.isOperator()).toBe(false);
    });

    it("is operator input in the window after a key, and not after it", () => {
        let now = 1000;
        const source = new InputSource(() => now);
        source.noteOperatorEvent();
        expect(source.isOperator()).toBe(true);
        now += OPERATOR_WINDOW_MS; // an IME composition sends its text one timer turn later
        expect(source.isOperator()).toBe(true);
        now += 1;
        expect(source.isOperator()).toBe(false);
    });
});

describe("forwardInput", () => {
    it("drops all input of a stopped session", () => {
        expect(forwardInput(false, false, true)).toBe(false);
        expect(forwardInput(false, true, true)).toBe(false);
    });

    it("drops the automatic answers that the scrollback replay makes, and keeps the keys", () => {
        // T-30: the replay of `ESC]11;?` made xterm send `ESC]11;rgb:…`, and the core set "draft".
        expect(forwardInput(true, true, false)).toBe(false);
        expect(forwardInput(true, true, true)).toBe(true);
    });

    it("sends everything of a live session after the replay", () => {
        expect(forwardInput(true, false, false)).toBe(true);
        expect(forwardInput(true, false, true)).toBe(true);
    });
});
