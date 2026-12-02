import { describe, expect, it } from "vitest";
import { PICKER_CLIS, firstChoice, pickerLine, terminalLine } from "./floor-manager";

describe("pickerLine (W spec C.2, the table 'Line in the picker')", () => {
    it("gives each CLI its line when the view works", () => {
        expect(pickerLine("claude", true)).toEqual({ text: "Claude: cannot read the project, and has no tool to change files.", warn: false });
        expect(pickerLine("codex", true)).toEqual({ text: "Codex: cannot read the project files or change the rules of the app.", warn: false });
        // P6b did not run for OpenCode: the shorter line.
        expect(pickerLine("opencode", true)).toEqual({ text: "OpenCode: cannot read the project.", warn: false });
    });

    it("warns for Codex and OpenCode when the view does not work, not for Claude", () => {
        expect(pickerLine("codex", false)).toEqual({ text: "Codex: can read and change the files of this computer, the project too.", warn: true });
        expect(pickerLine("opencode", false).warn).toBe(true);
        expect(pickerLine("claude", false).warn).toBe(false);
    });

    it("says Not installed for a CLI that the programs check does not find", () => {
        expect(pickerLine("codex", true, false)).toEqual({ text: "Not installed.", warn: false });
        expect(pickerLine("claude", false, false)).toEqual({ text: "Not installed.", warn: false });
    });

    it("selects the saved CLI, else the floor default, else Claude, and skips a CLI that is not installed", () => {
        const all = () => true;
        expect(firstChoice("codex", "opencode", all)).toBe("codex");
        expect(firstChoice(null, "opencode", all)).toBe("opencode");
        expect(firstChoice(null, null, all)).toBe("claude");
        expect(firstChoice(null, null, (cli) => cli !== "claude")).toBe("codex");
        expect(firstChoice(null, null, () => false)).toBe("claude");
    });

    it("lists the three CLIs, Claude first", () => {
        expect(PICKER_CLIS).toEqual(["claude", "codex", "opencode"]);
    });
});

describe("terminalLine (W note 3)", () => {
    const usual = "The Floor Manager changes the floor and the team of Shop. It does not touch the project files.";
    const first = "The first start of Claude asks a few questions. Answer them here.";

    it("shows the first-start line for Claude before its first turn, while it starts or asks", () => {
        expect(terminalLine("claude", "starting", false, "Shop")).toEqual({ text: first, warn: true });
        expect(terminalLine("claude", "question", false, "Shop")).toEqual({ text: first, warn: true });
    });

    it("shows the usual line after the first turn, for an idle Claude, and for Codex", () => {
        expect(terminalLine("claude", "question", true, "Shop")).toEqual({ text: usual, warn: false });
        expect(terminalLine("claude", "idle", false, "Shop")).toEqual({ text: usual, warn: false });
        expect(terminalLine("codex", "starting", false, "Shop")).toEqual({ text: usual, warn: false });
    });
});
