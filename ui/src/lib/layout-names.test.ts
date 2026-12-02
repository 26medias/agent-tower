import { describe, expect, it } from "vitest";
import { NAME_MAX, freeName, nameFromTitle } from "./layout-names";

describe("the file name of a new layout (design note 4.6)", () => {
    it("is the title in lower case, with each run of other characters as one -", () => {
        expect(nameFromTitle("Mine")).toBe("mine");
        expect(nameFromTitle("  My  big layout!! ")).toBe("my-big-layout");
        expect(nameFromTitle("Café / Night 2")).toBe("caf-night-2");
    });

    it("is empty when the title has no letter or digit", () => {
        expect(nameFromTitle("")).toBe("");
        expect(nameFromTitle(" !? ")).toBe("");
        expect(nameFromTitle("ééé")).toBe("");
    });

    it("has at most 40 characters and does not end with -", () => {
        const name = nameFromTitle(`${"a".repeat(39)} b`);
        expect(name.length).toBeLessThanOrEqual(NAME_MAX);
        expect(name).toBe("a".repeat(39));
    });

    it("gets a number when the name exists, and the built-in names always exist", () => {
        expect(freeName("mine", [])).toBe("mine");
        expect(freeName("mine", ["mine"])).toBe("mine-2");
        expect(freeName("mine", ["mine", "mine-2"])).toBe("mine-3");
        expect(freeName("default", [])).toBe("default-2");
        expect(freeName("focus", [])).toBe("focus-2");
        const long = "b".repeat(NAME_MAX);
        expect(freeName(long, [long])).toBe(`${"b".repeat(NAME_MAX - 2)}-2`);
    });
});
