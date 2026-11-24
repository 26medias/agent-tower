import { describe, expect, it } from "vitest";
import { OPENCODE_POLICY_HELP, POLICY_IDS, POLICY_INFO, defaultManager, policyLabel } from "./policies";

describe("policies", () => {
    it("names and explains each policy", () => {
        expect(POLICY_IDS).toEqual(["read_only", "edit_in_worktree", "ask_always"]);
        expect(policyLabel("read_only")).toBe("Read only");
        expect(policyLabel("edit_in_worktree")).toBe("Edits in its task folder");
        expect(policyLabel("ask_always")).toBe("Asks before each action");
        for (const id of POLICY_IDS) expect(POLICY_INFO[id].help.length).toBeGreaterThan(20);
    });

    it("says what each policy means for OpenCode (the table in adapter/opencode.rs)", () => {
        expect(Object.keys(OPENCODE_POLICY_HELP)).toEqual(POLICY_IDS);
        expect(OPENCODE_POLICY_HELP.read_only).toMatch(/file change asks you.*report files.*Commands run with no question/);
        expect(OPENCODE_POLICY_HELP.edit_in_worktree).toMatch(/file changes and commands run with no question/);
        expect(OPENCODE_POLICY_HELP.ask_always).toMatch(/each file change and each command asks you/);
        expect(POLICY_INFO.ask_always.help).toContain("OpenCode");
    });
});

describe("defaultManager", () => {
    it("picks the Project Manager, else the CEO, else nobody", () => {
        const ceo = { slug: "c", role: "CEO" };
        const pm = { slug: "p", role: "Project Manager" };
        const eng = { slug: "e", role: "Engineer" };
        expect(defaultManager([ceo, eng, pm])).toBe("p");
        expect(defaultManager([ceo, eng])).toBe("c");
        expect(defaultManager([eng])).toBe("");
        expect(defaultManager([])).toBe("");
    });
});
