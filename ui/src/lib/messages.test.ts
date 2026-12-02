import { describe, expect, it } from "vitest";
import { blockedTaskId, describeError, isFloorGone, isPathError, messageWaitText, noticePlan, talkWaitText, programProblem, sandboxDown, splitFileError, tidyError } from "./messages";

describe("tidyError", () => {
    it("removes the code prefix and starts with a capital letter", () => {
        expect(tidyError("NO_KEY: no OpenAI key is known")).toBe("No OpenAI key is known.");
        expect(tidyError("NO_FLOOR: /x has no .swarm/ folder")).toBe("/x has no .swarm/ folder.");
        expect(tidyError("cannot start Cy: the CLI is gone")).toContain("Cannot start Cy");
    });

    it("adds a hint for a folder that you cannot write", () => {
        const t = tidyError("I/O error on /p/.swarm: Permission denied (os error 13)");
        expect(t.startsWith("I/O error on /p/.swarm")).toBe(true);
        expect(t).toContain("You cannot write in this folder. Choose a folder that you own.");
    });

    it("adds a hint for a folder that does not exist", () => {
        expect(tidyError("the folder /x does not exist or is not a folder")).toMatch(/^The folder \/x does not exist.*Check the path/);
    });

    it("points to Settings for a program that is missing", () => {
        const t = tidyError("cannot start Cy: cannot start /x/fake2.sh: Unable to spawn /x/fake2.sh (ENOENT)");
        expect(t).toContain("Change the program path in Settings > Programs.");
        // The text of the mock already says where to fix it.
        expect(tidyError('cannot start sam: the program "codex" was not found. Set its path in Programs.')).not.toContain("Settings > Programs");
    });

    it("does not end a sentence twice, and handles an empty text", () => {
        expect(tidyError("It failed.")).toBe("It failed.");
        expect(tidyError("")).toBe("Something went wrong.");
        expect(tidyError("BUSY:")).toBe("Something went wrong.");
    });
});

describe("describeError", () => {
    it("offers the Settings action only for a program problem", () => {
        expect(describeError('cannot start sam: the program "codex" was not found.').action).toBe("settings-programs");
        expect(describeError("Could not resume pm: forced test failure").action).toBeNull();
        expect(programProblem("the task T-1 is not found")).toBe(false);
    });
});

describe("the refused start of a Codex employee (SANDBOX_DOWN)", () => {
    const text =
        'SANDBOX_DOWN: Sam did not start: the Codex sandbox does not work on this machine now (bwrap: setting up uid map: Permission denied). The setting "Codex sandbox" is "Always". Repair the sandbox, or choose "Automatic" or "Never" in Settings > Codex sandbox.';

    it("shows the text with no code prefix, with no extra hint", () => {
        expect(tidyError(text)).toBe(text.replace("SANDBOX_DOWN: ", ""));
        expect(sandboxDown(text)).toBe(true);
        expect(sandboxDown("Could not resume pm: SANDBOX_DOWN: x")).toBe(false);
    });

    it("offers the Open Settings action for the Codex sandbox section", () => {
        expect(describeError(text).action).toBe("settings-sandbox");
        // A detail with the words of a missing program does not turn it into a program problem.
        const missing = text.replace("bwrap: setting up uid map: Permission denied", "cannot run /usr/bin/bwrap: No such file or directory");
        expect(describeError(missing).action).toBe("settings-sandbox");
        expect(tidyError(missing)).not.toContain("Settings > Programs");
    });

    it("shows the sandbox_down notice as an error toast that stays", () => {
        expect(noticePlan("sandbox_down")).toEqual({ tone: "error", stay: true });
    });

    it("shows the sandbox_auto_off notice as an information toast that stays", () => {
        expect(noticePlan("sandbox_auto_off")).toEqual({ tone: "info", stay: true });
    });
});

describe("splitFileError", () => {
    it("puts the file name first and the folder apart", () => {
        const e = splitFileError("/work/floor/.swarm/employees/broken.md: line 1, column 15: a quote is missing");
        expect(e.file).toBe("broken.md");
        expect(e.folder).toBe("/work/floor/.swarm/employees");
        expect(e.message).toBe("line 1, column 15: a quote is missing");
    });

    it("keeps a text that has no file name", () => {
        expect(splitFileError("something odd")).toEqual({ file: "", folder: "", message: "something odd" });
    });
});

describe("the path errors of floor_open and floor_create", () => {
    it("removes the code prefix of each of them, and of FLOOR_GONE", () => {
        expect(tidyError("NOT_ABSOLUTE: Type the full path of the folder, for example /home/you/project.")).toBe(
            "Type the full path of the folder, for example /home/you/project.",
        );
        expect(tidyError("NOT_FOUND: The folder /x/y does not exist.")).toBe("The folder /x/y does not exist.");
        expect(tidyError("NOT_A_FOLDER: /x/a.txt is a file, not a folder.")).toBe("/x/a.txt is a file, not a folder.");
        expect(tidyError("NO_WRITE: You cannot write in the folder /ro.")).toBe("You cannot write in the folder /ro.");
        expect(tidyError("FLOOR_GONE: The folder of this floor is gone: /x.")).toBe("The folder of this floor is gone: /x.");
    });

    it("knows the four path errors, and not NO_FLOOR", () => {
        for (const code of ["NOT_ABSOLUTE", "NOT_FOUND", "NOT_A_FOLDER", "NO_WRITE"]) expect(isPathError(`${code}: text`)).toBe(true);
        expect(isPathError("NO_FLOOR: /x has no .swarm/ folder")).toBe(false);
        expect(isPathError("FLOOR_GONE: The folder of this floor is gone: /x.")).toBe(false);
        expect(isPathError("the task T-1 is not found")).toBe(false);
        expect(isFloorGone("FLOOR_GONE: The folder of this floor is gone: /x.")).toBe(true);
        expect(isFloorGone("NOT_FOUND: x")).toBe(false);
    });
});

describe("noticePlan", () => {
    it("shows the error kinds as an error toast", () => {
        for (const kind of ["task_blocked", "resume_failed", "floor_gone"]) {
            expect(noticePlan(kind).tone).toBe("error");
        }
    });

    it("shows exchange_stopped as an error toast that stays", () => {
        expect(noticePlan("exchange_stopped")).toEqual({ tone: "error", stay: true });
    });

    it("shows floor_back as an information toast that closes by itself", () => {
        expect(noticePlan("floor_back")).toEqual({ tone: "info", stay: false });
    });

    it("shows task_done_unmerged as an information toast that stays", () => {
        expect(noticePlan("task_done_unmerged")).toEqual({ tone: "info", stay: true });
    });

    it("shows a kind that it does not know as an information toast", () => {
        expect(noticePlan("something_new")).toEqual({ tone: "info", stay: false });
        // The app removed this kind (docs/ipc-m3.md): it is not an error any more.
        expect(noticePlan("permissions_restored")).toEqual({ tone: "info", stay: false });
    });
});

describe("blockedTaskId", () => {
    it("reads the task of a blocked-merge notice", () => {
        expect(blockedTaskId("Task T-3 is blocked: The main checkout has uncommitted changes.")).toBe(3);
        expect(blockedTaskId("Task T-12 is blocked: a conflict")).toBe(12);
    });

    it("gives null for another text", () => {
        expect(blockedTaskId("Some notice.")).toBeNull();
        expect(blockedTaskId("Could not resume eng: T-3 is blocked")).toBeNull();
        expect(blockedTaskId("Task T-3 is blockedness")).toBeNull();
    });
});

describe("messageWaitText (W note 1.2, W1.11)", () => {
    const base = { status: "idle", cli: "claude", draft: false, messageInInputBox: false };
    it("says that a stopped paste is in the input box, before the draft text", () => {
        expect(messageWaitText({ ...base, draft: true, messageInInputBox: true }, "Ada")).toBe("A message is in the input box; it was not sent.");
    });
    it("says that a working Claude gets it at its next tool call, also with a draft", () => {
        expect(messageWaitText({ ...base, status: "working" }, "Ada")).toBe("Waits for its next tool call.");
        expect(messageWaitText({ ...base, status: "working", draft: true }, "Ada")).toBe("Waits for its next tool call.");
    });
    it("gives the one draft text for the other cases with a draft", () => {
        expect(messageWaitText({ ...base, draft: true }, "Ada")).toBe("Waits: you have unsent text here.");
        expect(messageWaitText({ ...base, cli: "codex", status: "working", draft: true }, "Ada")).toBe("Waits: you have unsent text here.");
    });
    it("names the end of the turn for OpenCode, a dialog and a start", () => {
        expect(messageWaitText({ ...base, cli: "opencode", status: "working" }, "Ada")).toBe("Waits for the end of the turn.");
        expect(messageWaitText({ ...base, status: "question" }, "Ada")).toBe("Waits: Ada shows a dialog.");
        expect(messageWaitText({ ...base, status: "starting" }, "Ada")).toBe("Waits: Ada is starting.");
    });
    it("shows loop_suspected as an information toast that stays", () => {
        expect(noticePlan("loop_suspected")).toEqual({ tone: "info", stay: true });
    });
});

describe("talkWaitText (W note 1.3, W1.12)", () => {
    const base = { status: "idle", cli: "claude", draft: false, messageInInputBox: false };
    it("gives no toast when the text goes in at once", () => {
        expect(talkWaitText({ ...base }, "Ada")).toBeNull();
        expect(talkWaitText({ ...base, status: "done" }, "Ada")).toBeNull();
        expect(talkWaitText({ ...base, cli: "codex", status: "working" }, "Ada")).toBeNull();
        expect(talkWaitText(undefined, "Ada")).toBeNull();
        expect(talkWaitText({ ...base, status: "stopped" }, "Ada")).toBeNull();
    });
    it("says why the text waits: a working Claude, a draft, a prompt, a start, OpenCode at work", () => {
        expect(talkWaitText({ ...base, status: "working" }, "Ada")).toBe("Waits for its next tool call.");
        expect(talkWaitText({ ...base, draft: true }, "Ada")).toBe("Waits: you have unsent text here.");
        expect(talkWaitText({ ...base, cli: "codex", status: "working", draft: true }, "Ada")).toBe("Waits: you have unsent text here.");
        expect(talkWaitText({ ...base, status: "question" }, "Ada")).toBe("Waits: Ada shows a dialog.");
        expect(talkWaitText({ ...base, status: "starting" }, "Ada")).toBe("Waits: Ada is starting.");
        expect(talkWaitText({ ...base, cli: "opencode", status: "working" }, "Ada")).toBe("Waits for the end of the turn.");
    });
});
