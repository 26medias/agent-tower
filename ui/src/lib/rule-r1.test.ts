// Rule R1 of `docs/plan-v1.md` 1a (T-117): a component reads "the open floor" only through store values and the
// accessors `store.isOpen(path)` and `store.openKey`. Part B then changes "the open place" to (floor, project) in the
// store only. The list of floors and the floor menu are the exceptions: a floor is not a project.
import { describe, expect, it } from "vitest";

const sources = import.meta.glob("./components/*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const page = import.meta.glob("../routes/*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const ALLOWED = new Set(["./components/BuildingColumn.svelte", "./components/FloorMenu.svelte"]);

describe("rule R1", () => {
    it("no component reads store.openPath, except the list of floors and the floor menu", () => {
        const files = { ...sources, ...page };
        expect(Object.keys(sources).length).toBeGreaterThan(30);
        const found = Object.entries(files)
            .filter(([name]) => !ALLOWED.has(name))
            .flatMap(([name, text]) =>
                text
                    .split("\n")
                    .map((line, i) => ({ name, line: i + 1, text: line }))
                    .filter((l) => /\bstore\.openPath\b/.test(l.text)),
            )
            .map((l) => `${l.name}:${l.line}`);
        expect(found).toEqual([]);
    });
});
