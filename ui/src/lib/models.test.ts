import { describe, expect, it } from "vitest";
import {
    STANDARD_EFFORTS,
    afterCliChange,
    afterModelChange,
    defaultModelFor,
    effortChoices,
    effortList,
    floorDefaultLabel,
    hasEfforts,
    isValidEffort,
    isValidModelName,
    listFor,
    modelChoices,
    modelDisplay,
    modelText,
    sessionLine,
} from "./models";
import type { FloorDefaults, ModelCatalog, ModelOption } from "./types";

const opt = (id: string, efforts: string[], label = id, custom = false): ModelOption => ({
    id,
    label,
    efforts,
    defaultEffort: null,
    custom,
});

const catalog: ModelCatalog = {
    claude: [opt("haiku", ["low", "medium"], "Haiku"), opt("opus", ["low", "max"], "Opus")],
    codex: [opt("gpt-a", ["low", "ultra"], "GPT A"), opt("gpt-b", ["medium"], "GPT B"), opt("mine", [...STANDARD_EFFORTS], "mine", true)],
    opencode: [opt("zai-coding-plan/glm-5.4", [], "GLM-5.4"), opt("other/model", [], "other/model", true)],
    image: [],
    codexSource: "cache",
};

const none: FloorDefaults = { cli: null, model: null, effort: null, policy: null };

describe("model names", () => {
    it("accepts the contract characters and refuses a leading dash", () => {
        for (const ok of ["haiku", "gpt-6-luna", "a.b_c:d/e[1m]", "a", "a".repeat(100), "x-"]) {
            expect(isValidModelName(ok), ok).toBe(true);
        }
        for (const bad of ["", "-x", "--foo", "a b", "a\nb", "é", "a;b", "a".repeat(101)]) {
            expect(isValidModelName(bad), JSON.stringify(bad)).toBe(false);
        }
    });

    it("accepts efforts of 1 to 20 lowercase letters", () => {
        expect(isValidEffort("xhigh")).toBe(true);
        expect(isValidEffort("High")).toBe(false);
        expect(isValidEffort("")).toBe(false);
        expect(isValidEffort("a".repeat(21))).toBe(false);
    });
});

describe("the list of a CLI", () => {
    it("is the list of that CLI, and empty before the catalog is loaded", () => {
        expect(listFor(catalog, "claude").map((m) => m.id)).toEqual(["haiku", "opus"]);
        expect(listFor(catalog, "codex").map((m) => m.id)).toEqual(["gpt-a", "gpt-b", "mine"]);
        expect(listFor(catalog, "opencode").map((m) => m.id)).toEqual(["zai-coding-plan/glm-5.4", "other/model"]);
        expect(listFor(null, "codex")).toEqual([]);
        expect(listFor(null, "opencode")).toEqual([]);
    });

    it("shows the label and the ID", () => {
        expect(modelText(opt("haiku", [], "Haiku"))).toBe("Haiku (haiku)");
        expect(modelText(opt("x", [], "x"))).toBe("x");
    });
});

describe("the floor default model", () => {
    it("goes to an employee when the floor has no default CLI or the same CLI", () => {
        expect(defaultModelFor({ ...none, model: "m" }, "claude")).toBe("m");
        expect(defaultModelFor({ ...none, model: "m", cli: "claude" }, "claude")).toBe("m");
        expect(defaultModelFor({ ...none, model: "m", cli: "codex" }, "claude")).toBeNull();
        expect(defaultModelFor(none, "claude")).toBeNull();
        expect(defaultModelFor(null, "claude")).toBeNull();
    });

    it("gives the text of the first option of the model select", () => {
        expect(floorDefaultLabel({ ...none, model: "haiku" }, "claude")).toBe("floor default (haiku)");
        expect(floorDefaultLabel({ ...none, model: "haiku", cli: "codex" }, "claude")).toBe("floor default (CLI default)");
        expect(floorDefaultLabel(none, "codex")).toBe("floor default (CLI default)");
    });
});

describe("efforts", () => {
    const list = catalog.codex;

    it("are the efforts of the selected model", () => {
        expect(effortList(list, "gpt-a", null)).toEqual(["low", "ultra"]);
        expect(effortList(list, "gpt-b", "gpt-a")).toEqual(["medium"]);
    });

    it("are the efforts of the floor default model when no model is selected", () => {
        expect(effortList(list, "", "gpt-a")).toEqual(["low", "ultra"]);
    });

    it("are the 5 standard efforts with no model, and for a model that is not in the list", () => {
        expect(effortList(list, "", null)).toEqual([...STANDARD_EFFORTS]);
        expect(effortList(list, "", "unknown-default")).toEqual([...STANDARD_EFFORTS]);
        expect(effortList(list, "unknown", null)).toEqual([...STANDARD_EFFORTS]);
        expect(effortList(list, "mine", null)).toEqual([...STANDARD_EFFORTS]);
    });
});

describe("the entries of the selects", () => {
    it("add a stored model that is not in the list, with the text '(not in the list)'", () => {
        const choices = modelChoices(catalog.claude, "ghost");
        expect(choices.map((c) => c.value)).toEqual(["haiku", "opus", "ghost"]);
        expect(choices[2]).toEqual({ value: "ghost", label: "ghost (not in the list)", unknown: true });
        expect(choices[0].label).toBe("Haiku (haiku)");
        expect(modelChoices(catalog.claude, "opus").some((c) => c.unknown)).toBe(false);
        expect(modelChoices(catalog.claude, "").some((c) => c.unknown)).toBe(false);
    });

    it("add a stored effort that is not in the list", () => {
        const choices = effortChoices(["low", "high"], "ultra");
        expect(choices.map((c) => c.label)).toEqual(["low", "high", "ultra (not in the list)"]);
        expect(effortChoices(["low"], "low").some((c) => c.unknown)).toBe(false);
        expect(effortChoices(["low"], "").some((c) => c.unknown)).toBe(false);
    });
});

describe("a change of CLI", () => {
    const codexList = catalog.codex;
    const claudeList = catalog.claude;

    it("resets a model of the other CLI to the floor default", () => {
        expect(afterCliChange(codexList, "haiku", "", null)).toEqual({ model: "", effort: "" });
    });

    it("keeps a model that is in the new list", () => {
        expect(afterCliChange(codexList, "gpt-a", "ultra", null)).toEqual({ model: "gpt-a", effort: "ultra" });
    });

    it("resets a stored unknown model too", () => {
        expect(afterCliChange(claudeList, "ghost", "low", null).model).toBe("");
    });

    it("resets an effort that the new model does not have", () => {
        expect(afterCliChange(codexList, "gpt-b", "ultra", null)).toEqual({ model: "gpt-b", effort: "" });
        // The model went to the floor default: its efforts decide.
        expect(afterCliChange(codexList, "haiku", "max", "gpt-a")).toEqual({ model: "", effort: "" });
        expect(afterCliChange(codexList, "haiku", "low", "gpt-a")).toEqual({ model: "", effort: "low" });
    });
});

describe("a change of model", () => {
    it("keeps an effort that the new model has and resets one that it does not have", () => {
        expect(afterModelChange(catalog.codex, "gpt-a", "ultra", null)).toBe("ultra");
        expect(afterModelChange(catalog.codex, "gpt-b", "ultra", null)).toBe("");
        expect(afterModelChange(catalog.codex, "gpt-b", "", null)).toBe("");
    });
});

describe("modelDisplay", () => {
    const none: FloorDefaults = { cli: null, model: null, effort: null, policy: null };
    it("shows the model of the employee first", () => {
        expect(modelDisplay({ cli: "claude", model: "opus" }, { ...none, model: "haiku" })).toBe("opus");
    });
    it("shows the floor default when the employee has no model", () => {
        expect(modelDisplay({ cli: "claude", model: null }, { ...none, model: "haiku" })).toBe("haiku (floor default)");
        expect(modelDisplay({ cli: "claude", model: null }, { cli: "claude", model: "haiku", effort: null, policy: null })).toBe(
            "haiku (floor default)",
        );
    });
    it("shows CLI default when no default applies", () => {
        expect(modelDisplay({ cli: "claude", model: null }, none)).toBe("CLI default");
        expect(modelDisplay({ cli: "codex", model: null }, { cli: "claude", model: "haiku", effort: null, policy: null })).toBe(
            "CLI default",
        );
        expect(modelDisplay({ cli: "claude", model: null }, null)).toBe("CLI default");
    });
});

describe("OpenCode", () => {
    const list = listFor(catalog, "opencode");

    it("takes the model IDs of the form provider/model", () => {
        expect(isValidModelName("zai-coding-plan/glm-5.4")).toBe(true);
    });

    it("has no efforts, with a model, with no model, and with an unknown model", () => {
        expect(hasEfforts("opencode")).toBe(false);
        expect(hasEfforts("claude")).toBe(true);
        expect(hasEfforts("codex")).toBe(true);
        expect(effortList(list, "zai-coding-plan/glm-5.4", null, "opencode")).toEqual([]);
        expect(effortList(list, "", null, "opencode")).toEqual([]);
        expect(effortList(list, "not/listed", null, "opencode")).toEqual([]);
        // Without the CLI, an empty choice gives the standard efforts (the rule of the other CLIs).
        expect(effortList(list, "", null)).toEqual([...STANDARD_EFFORTS]);
    });

    it("drops an effort when the CLI changes to OpenCode, and keeps the model that is in its list", () => {
        expect(afterCliChange(list, "haiku", "low", null, "opencode")).toEqual({ model: "", effort: "" });
        expect(afterCliChange(list, "other/model", "high", null, "opencode")).toEqual({ model: "other/model", effort: "" });
        expect(afterModelChange(list, "other/model", "high", null, "opencode")).toBe("");
    });

    it("shows the model of the floor defaults only for an OpenCode employee, or for any CLI", () => {
        const defaults: FloorDefaults = { cli: "opencode", model: "zai-coding-plan/glm-5.4", effort: null, policy: null };
        expect(defaultModelFor(defaults, "opencode")).toBe("zai-coding-plan/glm-5.4");
        expect(defaultModelFor(defaults, "claude")).toBeNull();
        expect(floorDefaultLabel(defaults, "opencode")).toBe("floor default (zai-coding-plan/glm-5.4)");
        expect(modelDisplay({ cli: "opencode", model: null }, defaults)).toBe("zai-coding-plan/glm-5.4 (floor default)");
        expect(modelDisplay({ cli: "opencode", model: null }, none)).toBe("CLI default");
    });
});

describe("sessionLine (W1.5, W note 2)", () => {
    const none: FloorDefaults = { cli: null, model: null, effort: null, policy: null };
    const claude = { cli: "claude" as const, model: null, effort: null, accountTools: false };
    const codex = { cli: "codex" as const, model: "gpt-6-luna", effort: "high", accountTools: true };

    it("shows the reported model of a live session, with the configured one in the tooltip when it differs", () => {
        const line = sessionLine(
            { status: "idle", cli: "claude", model: "haiku", effort: null, reportedModel: "claude-haiku-5-5", accountTools: false },
            claude,
            none,
        );
        expect(line).toEqual({ cli: "claude", model: "claude-haiku-5-5", title: "Model reported by Claude. Configured: haiku.", online: false });
    });

    it("shows the model of the start before a report, with 'default' for no model", () => {
        const line = sessionLine({ status: "starting", cli: "claude", model: null, effort: null, reportedModel: null }, claude, none);
        expect(line?.model).toBe("default");
        expect(line?.title).toBe("Configured model. The CLI can use another one after /model.");
    });

    it("shows the employee file for a stopped session, with the effort and the online mark", () => {
        const line = sessionLine({ status: "stopped", cli: "claude", model: "opus", reportedModel: "x" }, codex, none);
        expect(line).toEqual({ cli: "codex", model: "gpt-6-luna · high", title: "Configured model. The CLI can use another one after /model.", online: true });
    });

    it("keeps '(floor default)' when the floor default fills the model, and shows nothing for the setup session", () => {
        const line = sessionLine({ status: "stopped" }, claude, { ...none, model: "haiku" });
        expect(line?.model).toBe("haiku (floor default)");
        expect(sessionLine({ status: "idle" }, undefined, none)).toBeNull();
    });

    it("uses the employee file for a live session with no stored CLI (a row before W1.5)", () => {
        expect(sessionLine({ status: "idle", cli: null }, codex, none)?.cli).toBe("codex");
    });
});
