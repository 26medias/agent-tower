import { describe, expect, it } from "vitest";
import { PICKER_CLIS, firstChoice, pickerLine, terminalLine } from "./floor-manager";

describe("pickerLine (W spec C.2, the table 'Line in the picker')", () => {
    const claude = "Claude: has no tool to read or change files. It cannot read the project or your home folder.";
    const shell = (name: string) =>
        `${name}: has a shell and the network. It cannot read the project or your home folder. It can read the system folders (/usr, /etc).`;

    it("gives each CLI its true line when the view works: Codex and OpenCode have a shell and the network", () => {
        expect(pickerLine("claude", true)).toEqual({ text: claude, warn: false, disabled: false });
        expect(pickerLine("codex", true)).toEqual({ text: shell("Codex"), warn: false, disabled: false });
        expect(pickerLine("opencode", true)).toEqual({ text: shell("OpenCode"), warn: false, disabled: false });
    });

    it("disables Codex and OpenCode when the view does not work, not Claude (DECISION 2026-12-02)", () => {
        const off = { text: "Not available on this computer: it has a shell, and the file system view needs a working bwrap.", warn: true, disabled: true };
        expect(pickerLine("codex", false)).toEqual(off);
        expect(pickerLine("opencode", false)).toEqual(off);
        expect(pickerLine("claude", false)).toEqual({ text: claude, warn: false, disabled: false });
    });

    it("keeps each CLI on while the probe has not answered: the app refuses a start with no view", () => {
        expect(pickerLine("codex", null).disabled).toBe(false);
        expect(pickerLine("opencode", null).disabled).toBe(false);
    });

    it("says Not installed for a CLI that the programs check does not find", () => {
        expect(pickerLine("codex", true, false)).toEqual({ text: "Not installed.", warn: false, disabled: true });
        expect(pickerLine("claude", false, false)).toEqual({ text: "Not installed.", warn: false, disabled: true });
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
