// In-memory mock of the Rust side, for `pnpm dev` in a normal browser and for the e2e check.
// It follows docs/ipc-m1.md, docs/ipc-visuals-init.md, docs/ipc-m2.md and docs/ipc-m3.md: same
// command names, same argument names, same error texts.
import { base64ToBytes, bytesToBase64, concatBytes } from "./codec";
import type { Backend, Unlisten } from "./ipc";
import { STANDARD_EFFORTS, isValidEffort, isValidModelName } from "./models";
import { createLayoutMock } from "./mock-layouts";
import { ALLOW_RULES_MAX, checkAllowRule, ruleWarning } from "./permissions";
import type { LayoutFile } from "./types";
import type {
    AttachResult,
    CliKind,
    Employee,
    FloorDefaults,
    FloorEntry,
    FloorView,
    ModelCatalog,
    ModelKind,
    ModelOption,
    OperatorQuestion,
    OperatorRequest,
    OutputMessage,
    PermissionsSaved,
    ProgramName,
    Programs,
    Proposal,
    ResumeProgress,
    SandboxProbe,
    SessionView,
    Settings,
    Status,
    TaskDetail,
    TaskDiff,
    TaskEvent,
    TaskMerge,
    TaskStatus,
    TaskView,
} from "./types";
import { FLOOR_MANAGER_SLUG, SETUP_SLUG } from "./types";

interface MockFloor {
    path: string;
    name: string;
    employees: Employee[];
    sessions: SessionView[];
    description: string | null;
    logoPrompt: string | null;
    /** Base64 PNG of the logo, null when the floor has no logo. */
    logo: string | null;
    logoVersion: number | null;
    logoBusy: boolean;
    logoError: string | null;
    defaults: FloorDefaults;
    tasks: MockTask[];
    /** The rules that the app stores for the floor (its own config, not the project). */
    permissions: string[];
    /** The app config has an entry for the floor (also an empty list): the app offers no proposal then. */
    permissionsStored: boolean;
    /** The rules of an old `[permissions]` table in `floor.toml` that pass the check (`MockControl.setProposed`). */
    proposed: string[];
    /** `FloorView.resumable`: the employees of the last team that can resume. */
    resumable: string[];
    resumeProgress: ResumeProgress | null;
    /** When set, `task_merge` is blocked with this reason (a conflict, another branch). */
    mergeBlock: string | null;
    /** `FloorView.employeeErrors`: employee files that did not load. */
    employeeErrors: string[];
    /** `FloorView.gone`: the folder of the floor is gone (`MockControl.goneFloor`). */
    gone: boolean;
    /** `FloorView.requests`: the open requests for the operator, oldest first (`MockControl.operatorRequest`). */
    requests: OperatorRequest[];
    /** W1: the operator question queue (docs/ipc-w1.md section 2), each state. `MockControl.askQuestion` adds one. */
    questions: OperatorQuestion[];
    /** W1: the CLI of the Floor Manager (docs/ipc-w1.md section 3). null: not picked. */
    floorManagerCli: CliKind | null;
    /** `FloorView.proposals`: the raises of the Floor Manager (`MockControl.proposeRaise`). */
    raises: Proposal[];
}

interface MockTask {
    view: TaskView;
    events: TaskEvent[];
    /** The text of the report file (`task_report`), when the task has one. */
    reportText: string | null;
}

interface MockSession {
    view: SessionView;
    path: string;
    /**
     * The output, as chunks. Only the last `LOG_MAX` bytes count. A chunk list and not one array: a copy of the whole
     * log at each chunk took main-thread time that the real app does not spend (the core keeps the log), and it made
     * the typing measure of T-30 wrong.
     */
    log: Uint8Array[];
    logSize: number;
    channel: { onmessage: (m: OutputMessage) => void } | null;
    line: number[];
    timer: ReturnType<typeof setTimeout> | null;
    /** Work that waits for the end of the status `starting`. Like the real CLI, a new session is silent until it is ready. */
    onReady: (() => void)[];
}

/**
 * Settings of the mock, read from `globalThis.__towerMockConfig` each time a session starts.
 * The e2e check sets them to see the loading states.
 */
export interface MockConfig {
    /** How long a new session stays in `starting`, in ms. Default 1500. A very large value holds it. */
    startingMs?: number;
    /** How long `session_start`, `session_resume` and `setup_start` take before they return, in ms. Default 0. */
    startCallMs?: number;
    /** The pause between two starts of `team_resume`, in ms. Default 400 (the real app waits 2 s). */
    resumePauseMs?: number;
    /** How long `program_test` takes, in ms. Default 0. */
    programTestMs?: number;
    /**
     * What `codex_sandbox_probe` finds. Default `works`. `detail` is the text of the probe; the default for `fails` is the
     * error of this machine ("bwrap: setting up uid map: Permission denied"). A change applies to the next call.
     */
    sandboxProbe?: { state: SandboxProbe["state"]; detail?: string };
    /** How long `codex_sandbox_probe` takes, in ms. Default 0. */
    sandboxProbeMs?: number;
    /** Text that the CLI has already printed when a session is made (it shows in the scrollback of the attach). */
    startingText?: string;
    /** `programs_get` finds the optional program `rtk` (the examples of the rules in Settings then use it). Default false. */
    rtk?: boolean;
}

/** `globalThis.__towerMock`: a hand to the e2e check, to act on a session that is `starting`. */
export interface MockControl {
    /** Send text on the output channel of the session (also during `starting`). */
    output(sessionId: string, text: string): void;
    /** End the status `starting` at once. */
    leaveStarting(sessionId: string): void;
    /**
     * An employee starts another employee, as the tool `employee_start` does in the real app:
     * the session starts, `session-changed` follows, then `employee-started`. Returns the new
     * session ID.
     */
    employeeStart(path: string, bySlug: string, slug: string): string;
    /**
     * An employee changes a task, as the tools `task_create`, `task_assign` and `task_update` do in
     * the real app. `tasks-changed` follows. `create` makes a task (the creator is `bySlug`).
     */
    taskByEmployee(
        path: string,
        bySlug: string,
        change:
            | { create: string; description?: string }
            | { id: number; assign: string }
            | { id: number; status: TaskStatus; note?: string; report?: string },
    ): number;
    /** Give a task a git branch and a worktree, as `task_assign` does for an employee that edits files. */
    taskWorktree(path: string, id: number): void;
    /** The next `task_merge` calls of this floor are blocked with this reason. `null` removes the block. */
    blockMerge(path: string, reason: string | null): void;
    /** The employees of the last team (`FloorView.resumable`). A floor event follows. */
    setResumable(path: string, slugs: string[]): void;
    /**
     * The Floor Manager proposes a raise for an employee, as the tool `employee_define` does in the real app
     * (docs/ipc-w1.md section 5). It replaces an older proposal of that employee. A floor event follows.
     */
    proposeRaise(path: string, proposal: Omit<Proposal, "at">): void;
    /** The next `team_resume` start of this employee fails (a notice follows). */
    failResume(slug: string): void;
    /** The next call of this command is refused with this text (an error of the call, as the real app gives it). One time. */
    failNext(command: string, text: string): void;
    /** Stop the automatic status changes of all sessions (`true`), or let them run (`false`). A check that needs a fixed status uses it. */
    freeze(on: boolean): void;
    /** Set the status of a session now, like the real CLI does. `session-changed` follows. */
    setStatus(sessionId: string, status: Status): void;
    /** Start the session of an employee with no toast, as `session_start` does. Returns the session ID. */
    startSession(path: string, slug: string): string;
    /** Add `count` employees (engineers of the Project Manager) to a floor, with no model. A floor event follows. */
    addEmployees(path: string, count: number): void;
    /**
     * The app delivers a message from one employee to another, as the real app does by a paste, the Stop hook,
     * `inbox` or a first message: the event `message-delivered` follows. `text` is the body of the message (the
     * mock makes the preview: 80 characters, one line). For a message about a task give `task`: with `status`
     * it is a status message ("T-3 is now in review"), with no `status` it is an assignment. `fromSlug` can be
     * "operator".
     */
    deliverMessage(path: string, fromSlug: string, toSlug: string, what: string | { task: number; status?: string }): void;
    /**
     * Each Codex start so far, with the sandbox flag that the real app would give it: true when the mode is "Always" or
     * "Automatic" and the probe said `works` at that start, false for "Never" and for "Automatic" with a failing probe.
     */
    readonly codexStarts: { path: string; slug: string; sandbox: boolean }[];
    /**
     * Send the `notice` event. `kind` is `task_blocked` (a blocked merge, an error toast) when it is left out. `slug` is
     * the employee that the notice is about: the real app sends it for `exchange_stopped` (the employee that was refused).
     */
    notice(path: string, text: string, kind?: string, slug?: string): void;
    /**
     * The folder of the floor is gone, as the app finds it: `gone` is true, then `floor-changed`,
     * then the notice `floor_gone` (the text of docs/ipc-final.md). Commands on the floor give `FLOOR_GONE:`.
     */
    goneFloor(path: string): void;
    /** The folder is back: `gone` is false, then `floor-changed`, then the notice `floor_back`. */
    backFloor(path: string): void;
    /**
     * Put an old `[permissions]` table in the `floor.toml` of the floor, as an agent can write it. The rules show
     * in `floor_permissions_proposed` until a `floor_permissions_set` stores a list. Each rule must pass the check.
     */
    setProposed(path: string, rules: string[]): void;
    /** The employee files that did not load (`FloorView.employeeErrors`). A floor event follows. */
    setEmployeeErrors(path: string, errors: string[]): void;
    /** Set the `[brand]` description of a floor (`null` removes it). A floor event follows. */
    setDescription(path: string, text: string | null): void;
    /**
     * An employee asks the operator for something, as the MCP tool `ask_operator` does in the real app. The request goes in
     * `FloorView.requests` (a new request of the same employee replaces the old one), `floor-changed` follows, then
     * `operator-request`. The text has 1 to 500 characters and no control character except newline. Returns the ID of the
     * request.
     */
    operatorRequest(path: string, slug: string, text: string): number;
    /**
     * W1: an employee asks a question, as the MCP tool `ask_operator` does from W1.6 (docs/ipc-w1.md section 2). An
     * employee has 3 open questions at most; a 4th throws. A question with the subject of an open question of the same
     * employee updates it. `questions-changed` follows. Returns the ID.
     */
    askQuestion(
        path: string,
        slug: string,
        question: { subject: string; context?: string; choices?: string[]; taskId?: number | null },
    ): number;
    /** W1: an employee closes its own open question, as the MCP tool `withdraw_question` does. `questions-changed` follows. */
    withdrawQuestion(path: string, id: number): void;
    /** Change the defaults or one employee of a floor. A floor event follows. */
    patchFloor(path: string, change: { defaults?: Partial<FloorDefaults>; employee?: { slug: string; patch: Partial<Employee> } }): void;
    /** A layout file that an agent puts in the user folder: it sends `mods-changed` with `byApp: false`. */
    addLayout(layout: LayoutFile): void;
}

/** The result of `codex_sandbox_probe`, from the config of the mock. */
function sandboxProbe(): SandboxProbe {
    const set = config().sandboxProbe ?? { state: "works" as const };
    const detail =
        set.detail ??
        (set.state === "works"
            ? "bwrap works: /usr/bin/bwrap"
            : set.state === "fails"
              ? "bwrap: setting up uid map: Permission denied"
              : "bwrap was not found in the PATH of a session");
    return { state: set.state, detail };
}

const config = (): MockConfig => ((globalThis as Record<string, unknown>).__towerMockConfig ?? {}) as MockConfig;
const startingMs = (): number => config().startingMs ?? 1500;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const enc = new TextEncoder();
const dec = new TextDecoder();
const LOG_MAX = 256 * 1024;
const NEXT: Record<string, [Status, number]> = {
    idle: ["working", 6000],
    working: ["question", 4000],
    question: ["idle", 8000],
    done: ["idle", 6000],
};

// A 1 x 1 transparent PNG, for a place without a canvas (a test in Node).
const TINY_PNG = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

/** A small sticker-like PNG (base64) with one letter. It stands for the image of the OpenAI API. */
function makeLogo(letter: string, hue: number): string {
    if (typeof document === "undefined") return TINY_PNG;
    const canvas = document.createElement("canvas");
    canvas.width = 256;
    canvas.height = 256;
    const ctx = canvas.getContext("2d");
    if (!ctx) return TINY_PNG;
    ctx.fillStyle = "#ffffff";
    ctx.beginPath();
    ctx.roundRect(8, 8, 240, 240, 56);
    ctx.fill();
    ctx.fillStyle = `hsl(${hue} 65% 45%)`;
    ctx.beginPath();
    ctx.roundRect(28, 28, 200, 200, 44);
    ctx.fill();
    ctx.fillStyle = "#ffffff";
    ctx.font = "bold 130px sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(letter, 128, 138);
    return canvas.toDataURL("image/png").replace(/^data:image\/png;base64,/, "");
}

function employee(slug: string, name: string, role: string, manager: string | null, cli: CliKind): Employee {
    return {
        slug,
        name,
        role,
        manager,
        cli,
        model: cli === "claude" ? "haiku" : cli === "codex" ? "gpt-6-luna" : "zai-coding-plan/glm-5.4",
        effort: null,
        codeMode: false,
        accountTools: false,
        staff: false,
        policy: "read_only",
        roleText: `You are ${name}, the ${role}.`,
    };
}

const noDefaults = (): FloorDefaults => ({ cli: null, model: null, effort: null, policy: null });

function modelOption(id: string, label: string, efforts: readonly string[], defaultEffort: string | null): ModelOption {
    return { id, label, efforts: [...efforts], defaultEffort, custom: false };
}

/** The lists that the mock starts with. They look like the real ones (the Codex file has "ultra"). */
const CLAUDE_MODELS = [
    modelOption("fable", "Fable", STANDARD_EFFORTS, null),
    modelOption("opus", "Opus", STANDARD_EFFORTS, null),
    modelOption("sonnet", "Sonnet", STANDARD_EFFORTS, null),
    modelOption("haiku", "Haiku", STANDARD_EFFORTS, null),
];
const CODEX_MODELS = [
    modelOption("gpt-6.2-sol", "GPT-6.2-Sol", [...STANDARD_EFFORTS, "ultra"], "low"),
    modelOption("gpt-6-astra", "GPT-6-Astra", [...STANDARD_EFFORTS, "ultra"], "medium"),
    modelOption("gpt-6-luna", "GPT-6-Luna", STANDARD_EFFORTS, "medium"),
    modelOption("gpt-5.6-luna", "GPT-5.6-Luna", STANDARD_EFFORTS, "medium"),
];
/** The same list as `builtin_opencode()` in `crates/core/src/app/models.rs`. OpenCode has no efforts. */
const OPENCODE_MODELS = [
    modelOption("zai-coding-plan/glm-5.4", "GLM-5.4 (Z.AI Coding Plan)", [], null),
    modelOption("zai-coding-plan/glm-5.3", "GLM-5.3 (Z.AI Coding Plan)", [], null),
    modelOption("zai-coding-plan/glm-5.3-highspeed", "GLM-5.3 Highspeed (Z.AI Coding Plan)", [], null),
    modelOption("zai-coding-plan/glm-5.3-flash", "GLM-5.3 Flash (Z.AI Coding Plan)", [], null),
    modelOption("zai-coding-plan/glm-5.2", "GLM-5.2 (Z.AI Coding Plan)", [], null),
    modelOption("zai-coding-plan/glm-5-turbo", "GLM-5 Turbo (Z.AI Coding Plan)", [], null),
    modelOption("zai-coding-plan/glm-4.7", "GLM-4.7 (Z.AI Coding Plan)", [], null),
];
const IMAGE_MODELS = [
    modelOption("gpt-image-2.6-sunburst", "gpt-image-2.6-sunburst", [], null),
    modelOption("gpt-image-2.6-flare", "gpt-image-2.6-flare", [], null),
];

/** Paths that the mock turns into other paths, like a symlink does. */
const ALIASES: Record<string, string> = { "/home/demo/link": "/home/demo/tower" };

/**
 * Like the Rust side: `FloorView.path` is a canonical path. A typed `~/x`, `a/../b`, a trailing
 * slash or a symlink gives another text than the one that was typed.
 */
export function canonicalPath(typed: string): string {
    let p = typed.trim();
    if (p === "~" || p.startsWith("~/")) p = "/home/demo" + p.slice(1);
    const parts: string[] = [];
    for (const segment of p.split("/")) {
        if (segment === "" || segment === ".") continue;
        if (segment === "..") parts.pop();
        else parts.push(segment);
    }
    const out = "/" + parts.join("/");
    return ALIASES[out] ?? out;
}

export function createMockBackend(): Backend {
    const floors = new Map<string, MockFloor>();
    const known: string[] = [];
    const sessions = new Map<string, MockSession>();
    const listeners = new Map<string, Set<(payload: unknown) => void>>();
    // What the app finds when there is no override (the "reset" button goes back to this).
    const FOUND: Record<ProgramName, string | null> = {
        claude: "/usr/local/bin/claude",
        codex: null,
        node: "/usr/bin/node",
        opencode: "/usr/local/bin/opencode",
    };
    const VERSIONS: Record<ProgramName, string> = {
        claude: "2.1.330 (Claude Code)",
        codex: "codex-cli 0.9.1",
        node: "v24.10.0",
        opencode: "1.19.6",
    };
    const programs: Programs = {
        ...FOUND,
        hook: "/opt/agent-tower/bin/tower-hook",
        rtk: null,
        overrides: { claude: null, codex: null, node: null, opencode: null },
    };
    let counter = 0;
    // The ID of a request for the operator. It is unique in a run of the mock, over all floors (docs/ipc-final.md).
    let requestCounter = 0;
    // The ID of an operator question (W1). The real app numbers them in the floor database.
    let questionCounter = 0;
    // Errors that the mock gives one time, to show what the UI does when a start fails.
    const failOnce = new Set(["start:eng-sam", "resume:pm"]);
    // Employees whose start in `team_resume` fails one time (`MockControl.failResume`).
    const failResume = new Set<string>();
    // Commands whose next call is refused one time (`MockControl.failNext`), with the text of the refusal.
    const failNext = new Map<string, string>();
    // `MockControl.freeze`: no automatic status change while this is true.
    let frozen = false;

    const settings: Settings = {
        openaiKeySet: false,
        openaiKeySource: null,
        imageModel: "gpt-image-2.6-sunburst",
        notifyOnQuestion: true,
        claudeAutoMode: true,
        // The default is "Automatic" (the decision of 2026-11-21). The two other fields follow the mode and the last probe.
        codexSandboxMode: "auto",
        codexSandboxEffective: "off",
        codexSandbox: false,
        homeDir: "/home/demo",
    };
    // What the last probe said (any result), as in the real app: `settings_get` uses it. Null until a probe runs.
    let lastProbe: SandboxProbe["state"] | null = null;
    // The "Automatic" notice goes out one time in each run of the app.
    let autoNoticeSent = false;
    // Each Codex start: the sandbox flag that the real app would give (`MockControl.codexStarts`).
    const codexStarts: { path: string; slug: string; sandbox: boolean }[] = [];

    /** Run the probe of the mock, and remember the result. */
    function probeNow(): SandboxProbe {
        const probe = sandboxProbe();
        lastProbe = probe.state;
        return probe;
    }

    /** The effective state from the mode and the last probe (the first call runs a probe, as the real app does). */
    function refreshSandbox(): void {
        if (settings.codexSandboxMode === "off") settings.codexSandboxEffective = "off";
        else {
            const state = lastProbe ?? probeNow().state;
            settings.codexSandboxEffective = state === "works" ? "on" : settings.codexSandboxMode === "on" ? "refused" : "off";
        }
        settings.codexSandbox = settings.codexSandboxEffective === "on";
    }
    // The custom models of the app config (`[models]`).
    const custom: Record<ModelKind, string[]> = { claude: [], codex: [], opencode: [], image: [] };

    function catalog(): ModelCatalog {
        const build = (base: ModelOption[], kind: ModelKind): ModelOption[] => {
            const list = base.map((m) => ({ ...m, efforts: [...m.efforts] }));
            for (const id of custom[kind]) {
                if (list.some((m) => m.id === id)) continue;
                list.push({
                    id,
                    label: id,
                    efforts: kind === "image" || kind === "opencode" ? [] : [...STANDARD_EFFORTS],
                    defaultEffort: null,
                    custom: true,
                });
            }
            return list;
        };
        return {
            claude: build(CLAUDE_MODELS, "claude"),
            codex: build(CODEX_MODELS, "codex"),
            opencode: build(OPENCODE_MODELS, "opencode"),
            image: build(IMAGE_MODELS, "image"),
            codexSource: "cache",
        };
    }

    /** Like the Rust side: a model or an effort that is not valid is refused. */
    function checkModelAndEffort(what: string, model: string | null, effort: string | null): void {
        if (model && !isValidModelName(model)) throw `the ${what} model ${JSON.stringify(model)} is not a valid model name.`;
        if (effort && !isValidEffort(effort)) throw `the ${what} effort ${JSON.stringify(effort)} is not a valid effort.`;
    }
    const LOGO_MS = 1500;

    function addFloor(path: string, name: string, employees: Employee[]): MockFloor {
        const floor: MockFloor = {
            path,
            name,
            employees,
            sessions: [],
            description: null,
            logoPrompt: null,
            logo: null,
            logoVersion: null,
            logoBusy: false,
            logoError: null,
            defaults: noDefaults(),
            tasks: [],
            permissions: [],
            permissionsStored: false,
            proposed: [],
            resumable: [],
            resumeProgress: null,
            mergeBlock: null,
            employeeErrors: [],
            gone: false,
            requests: [],
            questions: [],
            floorManagerCli: null,
            raises: [],
        };
        floors.set(path, floor);
        if (!known.includes(path)) known.push(path);
        return floor;
    }

    function seedTask(
        floor: MockFloor,
        id: number,
        title: string,
        description: string,
        status: TaskStatus,
        creator: string,
        assignee: string | null,
        assigner: string | null,
        extra: { report?: string; reportText?: string } = {},
    ): void {
        const at = 1_700_000_000_000 + id * 60_000;
        const events: TaskEvent[] = [{ id: 1, at, author: creator, kind: "created", value: null, text: null }];
        if (assignee) events.push({ id: 2, at: at + 1000, author: assigner ?? creator, kind: "assigned", value: assignee, text: null });
        if (status !== "todo") {
            events.push({ id: events.length + 1, at: at + 2000, author: assignee ?? creator, kind: "status", value: status, text: null });
        }
        floor.tasks.push({
            view: {
                id,
                title,
                description,
                parent: null,
                creator,
                assignee,
                assigner,
                status,
                report: extra.report ?? null,
                createdAt: at,
                updatedAt: at + 2000,
                branch: null,
                baseBranch: null,
                baseCommit: null,
                worktree: null,
            },
            events,
            reportText: extra.reportText ?? null,
        });
    }

    const tower = addFloor("/home/demo/tower", "Demo Tower", [
        employee("ceo", "Ada", "CEO", null, "claude"),
        employee("pm", "Maya", "Project Manager", "ceo", "claude"),
        employee("eng-sam", "Sam", "Engineer", "pm", "codex"),
        employee("eng-lin", "Lin", "Engineer", "pm", "claude"),
    ]);
    // The first floor has a logo, a description and a logo prompt.
    tower.description = "A demo project with a CEO, a project manager and two engineers.";
    tower.logoPrompt = "A tall tower with a golden crown.";
    tower.logo = makeLogo("D", 165);
    tower.logoVersion = 1_700_000_000_000;
    // W1: two open questions of the queue (docs/ipc-w1.md section 2), so the mock page shows data. A browser under
    // automation (the e2e scripts, `navigator.webdriver`) starts with an empty queue: the checks ask their own questions.
    const automated = (globalThis as { navigator?: { webdriver?: boolean } }).navigator?.webdriver === true;
    const seed = [
        ["pm", "Pick the colour of the login button", "The page uses teal now. Orange is brighter.", ["Teal", "Orange"]],
        ["ceo", "Which customer do we demo first?", "Two customers asked for a demo this week.", []],
    ] as const;
    for (const [slug, subject, context, choices] of automated ? [] : seed) {
        const emp = tower.employees.find((e) => e.slug === slug);
        if (!emp) continue;
        questionCounter += 1;
        tower.questions.push({
            id: questionCounter,
            path: tower.path,
            slug,
            name: emp.name,
            role: emp.role,
            subject,
            context,
            choices: [...choices],
            allowText: choices.length === 0,
            taskId: null,
            askedAt: Date.now() - 60_000 * questionCounter,
            state: "open",
            answer: null,
            answeredAt: null,
        });
    }
    // The task board has one task in each group.
    seedTask(tower, 1, "Add a hello page", "Make a page that says hello.", "done", "operator", "eng-lin", "pm", {
        report: ".swarm/reports/T-1.md",
        reportText: "# T-1 report\n\nWhat I did: added hello.html.\nWhat I verified: opened it.\nWhat I did not do: styling.\nOpen questions: none.\n",
    });
    seedTask(tower, 2, "Write the login form", "A form with a name and a password.", "in_progress", "pm", "eng-lin", "pm");
    seedTask(tower, 3, "Check the build on Linux", "Run the build and report.", "review", "pm", "eng-sam", "pm", {
        report: ".swarm/reports/T-3.md",
        reportText: "# T-3 report\n\nThe build passes.\n",
    });
    // T-2 and T-3 have a branch and a worktree, like a task of an employee that edits files.
    giveWorktree(tower.tasks[1], tower.tasks[1].view.updatedAt);
    giveWorktree(tower.tasks[2], tower.tasks[2].view.updatedAt);
    seedTask(tower, 4, "Pick the colours", "Wait for the logo.", "blocked", "ceo", "pm", "ceo");
    seedTask(tower, 5, "Plan the release", "List the steps.", "todo", "operator", null, null);
    // Lin has a stopped session from "an earlier run" that can resume.
    tower.sessions.push({
        sessionId: "s-old-lin",
        slug: "eng-lin",
        status: "stopped",
        draft: false,
        messageWaiting: false,
        canResume: true,
    });
    // The second floor has no logo: the building shows the placeholder sticker.
    addFloor("/home/demo/second", "Second Floor", [employee("ceo", "Bo", "CEO", null, "claude")]);
    // A big office, to check the layout with 13 desks.
    const big = addFloor("/home/demo/big", "Big Office", [
        employee("ceo", "Eve", "CEO", null, "claude"),
        employee("pm", "Pia", "Project Manager", "ceo", "claude"),
        ...[
            ["eng-1", "Kai", "Engineer"],
            ["eng-2", "Leo", "Engineer"],
            ["eng-3", "Mo", "Engineer"],
            ["eng-4", "Nia", "Engineer"],
            ["des-1", "Noor", "Designer"],
            ["des-2", "Wolfeschlegel", "Designer"],
            ["qa-1", "Sam", "Tester"],
            ["qa-2", "Rhea", "Tester"],
            ["doc-1", "Bartholomew", "Writer"],
            ["ops-1", "Ola", "Support"],
            ["ops-2", "Jun", "Support"],
        ].map(([slug, name, role]) => employee(slug, name, role, "pm", slug.length % 2 === 0 ? "claude" : "codex")),
    ]);
    big.description = "An office with thirteen desks.";
    big.logoPrompt = "A busy beehive.";
    big.logo = makeLogo("B", 35);
    big.logoVersion = 1_700_000_100_000;
    // A path in the list that does not exist any more.
    known.push("/home/demo/gone");

    // ---- tasks (docs/ipc-m2.md) ----

    const TASK_STATUSES: TaskStatus[] = ["todo", "in_progress", "blocked", "review", "done"];

    function taskOf(floor: MockFloor, id: number): MockTask {
        const t = floor.tasks.find((x) => x.view.id === id);
        if (!t) throw `there is no task T-${id}`;
        return t;
    }

    function addEvent(t: MockTask, author: string, kind: TaskEvent["kind"], value: string | null, text: string | null): void {
        const at = Date.now();
        t.events.push({ id: t.events.length + 1, at, author, kind, value, text });
        t.view.updatedAt = at;
    }

    /** The rules of `task_create`: a one-line title of 1 to 200 characters, a description of 20000 at most. */
    function makeTask(floor: MockFloor, creator: string, title: string, description: string): MockTask {
        const line = title.replace(/[\n\t\r]/g, " ").trim();
        if (line === "") throw "The title is empty.";
        if ([...title].length > 200) throw `The title is too long: ${[...title].length} characters. The limit is 200.`;
        if ([...description].length > 20_000) {
            throw `The description is too long: ${[...description].length} characters. The limit is 20000. Write a shorter text, or put the details in a file.`;
        }
        const id = floor.tasks.reduce((m, t) => Math.max(m, t.view.id), 0) + 1;
        const now = Date.now();
        const t: MockTask = {
            view: {
                id,
                title: line,
                description,
                parent: null,
                creator,
                assignee: null,
                assigner: null,
                status: "todo",
                report: null,
                createdAt: now,
                updatedAt: now,
                branch: null,
                baseBranch: null,
                baseCommit: null,
                worktree: null,
            },
            events: [],
            reportText: null,
        };
        floor.tasks.push(t);
        addEvent(t, creator, "created", null, null);
        return t;
    }

    /** The branch name of the real app: `task/T-12-add-login` (see `branch_slug` in gitwork.rs). */
    function branchName(t: MockTask): string {
        const slug = t.view.title
            .toLowerCase()
            .replace(/[^a-z0-9]+/g, "-")
            .replace(/^-+|-+$/g, "")
            .slice(0, 40)
            .replace(/-+$/, "");
        return `task/T-${t.view.id}-${slug === "" ? "task" : slug}`;
    }

    /** A task gets its branch and worktree when it is given to an employee that edits files. */
    function giveWorktree(t: MockTask, at?: number): void {
        t.view.branch = branchName(t);
        t.view.baseBranch = "main";
        t.view.baseCommit = "0123456789abcdef0123456789abcdef01234567";
        t.view.worktree = `.swarm/worktrees/T-${t.view.id}`;
        const note = `Branch ${t.view.branch} from main at 0123456789ab.`;
        if (at === undefined) {
            addEvent(t, t.view.assigner ?? "operator", "worktree", t.view.branch, note);
        } else {
            t.events.push({ id: t.events.length + 1, at, author: t.view.assigner ?? "operator", kind: "worktree", value: t.view.branch, text: note });
        }
    }

    function assignTask(t: MockTask, by: string, slug: string): void {
        t.view.assignee = slug;
        t.view.assigner = by;
        addEvent(t, by, "assigned", slug, null);
    }

    /** A status change is an event of the kind `status`. The same status with a note is a `comment`. */
    function updateTask(t: MockTask, by: string, status: TaskStatus, note: string | null, report: string | null): void {
        const text = note !== null && note.trim() !== "" ? note : null;
        if (status !== t.view.status) {
            t.view.status = status;
            addEvent(t, by, "status", status, text);
        } else if (text !== null) {
            addEvent(t, by, "comment", null, text);
        }
        if (report !== null && report !== t.view.report) {
            t.view.report = report;
            t.reportText = `# ${report}\n\nReport text of the mock.\n`;
            addEvent(t, by, "report", report, null);
        }
        t.view.updatedAt = Date.now();
    }

    // ---- helpers ----

    // Events wait in one queue and go out in the order of `emit`, each with a copy of its payload
    // from the moment of the call. So a later change of a session does not change an event that
    // waits, and two events of the same moment keep their order (as the events of the real app do).
    const outbox: Array<() => void> = [];
    let draining = false;

    // The UI state and the layouts (docs/ipc-mods.md section 9, M1): see ./mock-layouts.ts.
    const layouts = createLayoutMock(emit);

    function emit(event: string, payload: unknown): void {
        const copy = payload === undefined ? payload : structuredClone(payload);
        for (const handler of listeners.get(event) ?? []) outbox.push(() => handler(copy));
        if (draining) return;
        draining = true;
        setTimeout(() => {
            draining = false;
            const batch = outbox.splice(0);
            for (const send of batch) {
                try {
                    send();
                } catch (error) {
                    console.error(error);
                }
            }
        }, 0);
    }

    function viewOf(floor: MockFloor): FloorView {
        const setup = floor.sessions.find((x) => x.slug === SETUP_SLUG && x.status !== "stopped");
        return {
            path: floor.path,
            name: floor.name,
            employees: structuredClone(floor.employees),
            employeeErrors: [...floor.employeeErrors],
            sessions: structuredClone(floor.sessions),
            description: floor.description,
            logoPrompt: floor.logoPrompt,
            logoVersion: floor.logoVersion,
            logoBusy: floor.logoBusy,
            logoError: floor.logoError,
            setupSessionId: setup ? setup.sessionId : null,
            defaults: { ...floor.defaults },
            resumable: floor.resumeProgress ? [] : [...floor.resumable],
            resumeProgress: floor.resumeProgress ? { ...floor.resumeProgress } : null,
            gone: floor.gone,
            requests: structuredClone(floor.requests),
            proposals: structuredClone(floor.raises),
        };
    }

    /** Paths of floors that were gone when the operator forgot them. The app does not hold them: `NOT_FOUND:`. */
    const forgottenGone = new Set<string>();

    /**
     * The path check of `floor_open` and `floor_create` (docs/ipc-final.md). `~` is expanded first.
     * The mock knows four simple cases: a relative path, a path under `/missing/`, a path that ends in
     * `.txt` (a file) and a path under `/readonly/`. Returns the path after the expansion of `~`.
     */
    function checkPath(typed: string): string {
        let p = typed.trim();
        if (p === "~" || p.startsWith("~/")) p = "/home/demo" + p.slice(1);
        if (!p.startsWith("/")) throw "NOT_ABSOLUTE: Type the full path of the folder, for example /home/you/project.";
        if (p === "/missing" || p.startsWith("/missing/") || forgottenGone.has(canonicalPath(p))) {
            throw `NOT_FOUND: The folder ${p} does not exist.`;
        }
        if (p.endsWith(".txt")) throw `NOT_A_FOLDER: ${p} is a file, not a folder.`;
        if (p === "/readonly" || p.startsWith("/readonly/")) throw `NO_WRITE: You cannot write in the folder ${p}.`;
        return p;
    }

    /** Commands that still work on a gone floor (docs/ipc-final.md). `session_stop` has no path. */
    const WORKS_ON_GONE = new Set(["floor_list", "floor_open", "floor_create", "floor_forget", "session_stop"]);

    function floorOf(path: string): MockFloor {
        const floor = floors.get(path);
        if (!floor) throw `no floor at ${path}`;
        return floor;
    }

    function sessionById(sessionId: string): MockSession {
        const s = sessions.get(sessionId);
        if (!s) throw `unknown session ${sessionId}`;
        return s;
    }

    function syncFloorSession(s: MockSession): void {
        const floor = floors.get(s.path);
        if (!floor) return;
        const i = floor.sessions.findIndex((x) => x.slug === s.view.slug);
        const copy = { ...s.view };
        if (i >= 0) floor.sessions[i] = copy;
        else floor.sessions.push(copy);
    }

    function changed(s: MockSession): void {
        syncFloorSession(s);
        emit("session-changed", { path: s.path, session: { ...s.view } });
    }

    function setStatus(s: MockSession, status: Status): void {
        if (s.view.status === status) return;
        const wasStarting = s.view.status === "starting";
        s.view.status = status;
        if (wasStarting && status !== "stopped") {
            // The CLI is ready: its first output shows now.
            const work = s.onReady;
            s.onReady = [];
            for (const fn of work) fn();
        }
        // The setup session cannot resume.
        if (status === "stopped" && s.view.slug !== SETUP_SLUG) s.view.canResume = true;
        changed(s);
        if (status === "stopped" && s.view.slug === SETUP_SLUG) emit("floor-changed", { path: s.path });
        schedule(s);
    }

    function schedule(s: MockSession): void {
        if (s.timer) clearTimeout(s.timer);
        s.timer = null;
        if (frozen) return;
        // The setup session goes to `working` and then waits for its own timer (see `startSetup`).
        const next: [Status, number] | undefined =
            s.view.status === "starting"
                ? [s.view.slug === SETUP_SLUG ? "working" : "idle", startingMs()]
                : s.view.slug === SETUP_SLUG
                  ? undefined
                  : NEXT[s.view.status];
        if (!next) return;
        s.timer = setTimeout(() => setStatus(s, next[0]), next[1]);
    }

    function output(s: MockSession, bytes: Uint8Array): void {
        s.log.push(bytes);
        s.logSize += bytes.length;
        // Drop old chunks while the rest still holds `LOG_MAX` bytes. `scrollbackOf` cuts the exact tail.
        while (s.log.length > 1 && s.logSize - s.log[0].length >= LOG_MAX) s.logSize -= s.log.shift()!.length;
        s.channel?.onmessage({ data: bytesToBase64(bytes) });
    }

    /** The last `LOG_MAX` bytes of the output: what `session_attach` returns. */
    function scrollbackOf(s: MockSession): Uint8Array {
        const all = concatBytes(s.log);
        return all.length > LOG_MAX ? all.slice(all.length - LOG_MAX) : all;
    }

    const text = (s: MockSession, value: string) => output(s, enc.encode(value));
    const showPrompt = (s: MockSession) => text(s, "\x1b[32m$\x1b[0m ");

    function banner(s: MockSession, emp: Employee): void {
        text(
            s,
            `\x1b[1;36mAgent Tower mock terminal\x1b[0m for \x1b[1m${emp.name}\x1b[0m (${emp.role}, ${emp.cli})\r\n` +
                `\x1b[31mred\x1b[0m \x1b[32mgreen\x1b[0m \x1b[33myellow\x1b[0m \x1b[34mblue\x1b[0m ` +
                `\x1b[35mmagenta\x1b[0m \x1b[36mcyan\x1b[0m \x1b[7m reverse \x1b[0m \x1b[4munderline\x1b[0m\r\n` +
                `Type something. It is echoed back when you press Enter.\r\n`,
        );
        showPrompt(s);
    }

    function startSession(path: string, slug: string): SessionView {
        const floor = floorOf(path);
        const emp = floor.employees.find((e) => e.slug === slug);
        if (!emp) throw `unknown employee ${slug}`;
        const old = floor.sessions.find((x) => x.slug === slug);
        if (old && old.status !== "stopped") throw `employee ${slug} already has a live session`;
        // The real app runs the probe at each Codex start, unless the mode is "Never". "Always" refuses the start when the
        // probe fails. "Automatic" starts with full access then, and sends one information notice in each run.
        if (emp.cli === "codex" && settings.codexSandboxMode !== "off") {
            const probe = probeNow();
            if (probe.state !== "works") {
                if (settings.codexSandboxMode === "on") {
                    throw `SANDBOX_DOWN: ${emp.name} did not start: the Codex sandbox does not work on this machine now (${probe.detail}). The setting "Codex sandbox" is "Always". Repair the sandbox, or choose "Automatic" or "Never" in Settings > Codex sandbox.`;
                }
                if (!autoNoticeSent) {
                    autoNoticeSent = true;
                    emit("notice", {
                        path,
                        kind: "sandbox_auto_off",
                        text: "The Codex sandbox does not work on this machine, so Codex employees run with full access. See Settings > Codex sandbox.",
                    });
                }
            }
            codexStarts.push({ path, slug, sandbox: probe.state === "works" });
        } else if (emp.cli === "codex") codexStarts.push({ path, slug, sandbox: false });
        counter += 1;
        const s: MockSession = {
            view: {
                sessionId: `s-${counter}`,
                slug,
                status: "starting",
                draft: false,
                messageWaiting: false,
                canResume: false,
                // W1 (docs/ipc-w1.md section 1): what the app gave to the CLI.
                cli: emp.cli,
                model: emp.model ?? floor.defaults.model ?? null,
                effort: emp.effort ?? floor.defaults.effort ?? null,
                reportedModel: null,
                accountTools: emp.cli === "opencode" ? null : (emp.accountTools ?? false),
                messageInInputBox: false,
            },
            path,
            log: [],
            logSize: 0,
            channel: null,
            line: [],
            timer: null,
            onReady: [],
        };
        sessions.set(s.view.sessionId, s);
        if (config().startingText) text(s, config().startingText as string);
        s.onReady.push(() => {
            // W1.5: Claude reports its model in `SessionStart`, Codex in each event. OpenCode: none.
            if (emp.cli !== "opencode") {
                s.view.reportedModel = s.view.model ?? (emp.cli === "claude" ? "claude-sonnet-5-5" : "gpt-6-luna");
                changed(s);
            }
            banner(s, emp);
        });
        changed(s);
        schedule(s);
        return { ...s.view };
    }

    /** The setup agent: prints a few lines, then adds one employee to the floor and ends its turn. */
    function startSetup(path: string, cli: string): SessionView {
        const floor = floorOf(path);
        if (cli !== "claude" && cli !== "codex" && cli !== "opencode") throw `unknown cli ${cli}`;
        const old = floor.sessions.find((x) => x.slug === SETUP_SLUG);
        if (old && old.status !== "stopped") throw "a setup session is already live for this floor";
        counter += 1;
        const s: MockSession = {
            view: {
                sessionId: `s-${counter}`,
                slug: SETUP_SLUG,
                status: "starting",
                draft: false,
                messageWaiting: false,
                canResume: false,
                cli: cli as CliKind,
                model: null,
                effort: null,
                reportedModel: null,
                accountTools: null,
                messageInInputBox: false,
            },
            path,
            log: [],
            logSize: 0,
            channel: null,
            line: [],
            timer: null,
            onReady: [],
        };
        sessions.set(s.view.sessionId, s);
        if (config().startingText) text(s, config().startingText as string);
        // Silent while `starting`. When the CLI is ready it prints, works for 2.3 s, and ends its turn.
        s.onReady.push(() => {
            text(s, `\x1b[1;36mAgent Tower mock setup agent\x1b[0m (${cli}) in \x1b[1m${floor.name}\x1b[0m\r\n`);
            text(s, "Reading CLAUDE.md, README.md and the top-level layout...\r\n");
            setTimeout(() => {
                if (s.view.status === "stopped") return;
                text(s, "I propose one ceo, one pm and one tester.\r\n");
                text(s, "Writing .swarm/employees/qa.md and the [brand] table...\r\n");
                if (!floor.employees.some((e) => e.slug === "qa")) {
                    floor.employees.push(employee("qa", "Quinn", "Tester", "pm", cli));
                }
                floor.description ??= `The project in ${floor.name}.`;
                floor.logoPrompt ??= `A friendly emblem for ${floor.name}.`;
                text(s, "\x1b[32mThe setup is complete. You can stop this session.\x1b[0m\r\n");
                showPrompt(s);
                emit("floor-changed", { path });
                setStatus(s, "idle");
            }, 2300);
        });
        changed(s);
        schedule(s);
        return { ...s.view };
    }

    /** The Floor Manager: one session for the floor with the picked CLI (W spec C.2). It resumes after a turn. */
    function startFloorManager(path: string): SessionView {
        const floor = floorOf(path);
        const cli = floor.floorManagerCli;
        if (cli === null) throw "REFUSED: pick the CLI of the Floor Manager first";
        const old = floor.sessions.find((x) => x.slug === FLOOR_MANAGER_SLUG);
        if (old && old.status !== "stopped") throw "floor-manager already has a live session. Stop it first.";
        // Codex and OpenCode have a shell: with no working view the app refuses them (W spec C.2, T-123).
        if (cli !== "claude" && sandboxProbe().state !== "works") {
            const name = cli === "codex" ? "Codex" : "OpenCode";
            throw `REFUSED: ${name} cannot be the Floor Manager on this computer: the file system view needs a working bwrap, and without it ${name} could read and change each file with its shell. Pick Claude.`;
        }
        counter += 1;
        const s: MockSession = {
            view: {
                sessionId: `s-${counter}`,
                slug: FLOOR_MANAGER_SLUG,
                status: "starting",
                draft: false,
                messageWaiting: false,
                canResume: false,
                cli,
                model: null,
                effort: null,
                reportedModel: null,
                accountTools: false,
                messageInInputBox: false,
            },
            path,
            log: [],
            logSize: 0,
            channel: null,
            line: [],
            timer: null,
            onReady: [],
        };
        sessions.set(s.view.sessionId, s);
        s.onReady.push(() => {
            text(s, `\x1b[1;35mAgent Tower mock Floor Manager\x1b[0m (${cli}) of \x1b[1m${floor.name}\x1b[0m\r\n`);
            text(s, "I can change the look of the floor and the team. Ask me.\r\n");
            showPrompt(s);
        });
        changed(s);
        schedule(s);
        return { ...s.view };
    }

    // ---- operator input: an echo terminal ----

    function echoInput(s: MockSession, bytes: Uint8Array): void {
        const out: number[] = [];
        let typedPrintable = false;
        // Like the core since T-38 (`classify`, crates/core/src/session.rs): the bytes of an escape sequence (a CSI
        // such as a focus report `ESC[I`, an OSC or DCS answer up to BEL or ESC \) are not typed text (W1.2).
        let escape: "none" | "start" | "csi" | "string" = "none";
        for (const b of bytes) {
            // A byte inside a sequence (the final byte of a CSI too) is not typed text.
            const inEscape = escape !== "none" || b === 0x1b;
            if (escape === "start") {
                escape = b === 0x5b ? "csi" : b === 0x5d || b === 0x50 ? "string" : "none";
            } else if (escape === "csi") {
                if (b >= 0x40 && b <= 0x7e) escape = "none";
            } else if (escape === "string") {
                if (b === 0x07 || b === 0x5c) escape = "none";
            } else if (b === 0x1b) {
                escape = "start";
            }
            if (b === 0x0d) {
                const line = dec.decode(new Uint8Array(s.line));
                s.line = [];
                out.push(...enc.encode(`\r\n\x1b[33myou typed:\x1b[0m ${JSON.stringify(line)}\r\n\x1b[32m$\x1b[0m `));
                if (s.view.draft) {
                    s.view.draft = false;
                    changed(s);
                }
                if (s.view.status === "question") setStatus(s, "working");
            } else if (b === 0x7f) {
                if (s.line.length > 0) {
                    s.line.pop();
                    out.push(0x08, 0x20, 0x08);
                }
            } else if (b < 0x20) {
                // Control byte, for example ESC of an arrow key or a bracketed paste: show as ^X.
                s.line.push(b);
                out.push(...enc.encode(`\x1b[2m^${String.fromCharCode(b + 64)}\x1b[0m`));
            } else {
                s.line.push(b);
                out.push(b);
                if (!inEscape) typedPrintable = true;
            }
        }
        if (out.length > 0) output(s, new Uint8Array(out));
        const status = s.view.status;
        if (typedPrintable && !s.view.draft && (status === "idle" || status === "working" || status === "done")) {
            s.view.draft = true;
            changed(s);
        }
    }

    // ---- command dispatch ----

    /** `optional` names may be missing, as an `Option` argument of a Tauri command may be. */
    /** A question of the floor in the state `open` or `discussing` (W1), or the errors of docs/ipc-w1.md section 2. */
    function openQuestion(path: string, id: number): OperatorQuestion {
        const q = floorOf(path).questions.find((x) => x.id === id);
        if (!q) throw `NOT_FOUND: There is no question ${id}.`;
        if (q.state !== "open" && q.state !== "discussing") throw `NOT_OPEN: The question ${id} is ${q.state}.`;
        return q;
    }

    function args<T>(raw: Record<string, unknown> | undefined, names: string[], optional: string[] = []): T {
        const a = raw ?? {};
        for (const name of names) {
            if (!(name in a)) throw `missing argument ${name}`;
        }
        for (const name of Object.keys(a)) {
            if (!names.includes(name) && !optional.includes(name)) throw `unexpected argument ${name}`;
        }
        return a as T;
    }

    async function handle(command: string, raw?: Record<string, unknown>): Promise<unknown> {
        // Each command that reads or writes a gone floor gives the same error and writes nothing.
        const target = typeof raw?.path === "string" ? floors.get(raw.path) : undefined;
        if (target?.gone && !WORKS_ON_GONE.has(command)) {
            throw `FLOOR_GONE: The folder of this floor is gone: ${target.path}.`;
        }
        switch (command) {
            case "floor_list": {
                args(raw, []);
                return known.map<FloorEntry>((path) => {
                    const floor = floors.get(path);
                    return {
                        path,
                        name: floor ? floor.name : null,
                        missing: !floor || floor.gone,
                        logoVersion: floor ? floor.logoVersion : null,
                    };
                });
            }
            case "floor_open": {
                const { path } = args<{ path: string }>(raw, ["path"]);
                const typed = path.trim();
                if (typed === "") throw "the path is empty";
                const expanded = checkPath(typed);
                const clean = canonicalPath(expanded);
                const floor = floors.get(clean);
                if (!floor) throw `NO_FLOOR: ${typed} has no .swarm/ folder`;
                if (!known.includes(clean)) known.push(clean);
                return viewOf(floor);
            }
            case "floor_create": {
                const { path, name } = args<{ path: string; name: string }>(raw, ["path", "name"]);
                const clean = canonicalPath(checkPath(path));
                if (floors.has(clean)) throw `${clean} already has a .swarm/ folder`;
                if (name.trim() === "") throw "the floor name is empty";
                const floor = addFloor(clean, name.trim(), [
                    employee("ceo", "CEO", "CEO", null, "claude"),
                    employee("pm", "PM", "Project Manager", "ceo", "claude"),
                    // W1.14: like the core, each new floor has the Efficiency Officer, a staff position of the CEO.
                    { ...employee("efficiency-officer", "Hermione", "Efficiency Officer", "ceo", "claude"), staff: true },
                ]);
                return viewOf(floor);
            }
            case "floor_forget": {
                const { path } = args<{ path: string }>(raw, ["path"]);
                // Like the real app: a floor with a live session is not forgotten.
                if ([...sessions.values()].some((s) => s.path === path && s.view.status !== "stopped")) {
                    throw "the floor has live sessions. Stop them before you forget the floor.";
                }
                const i = known.indexOf(path);
                if (i >= 0) known.splice(i, 1);
                // The app does not hold a gone floor that was forgotten: a later open gives `NOT_FOUND:`.
                if (floors.get(path)?.gone) {
                    floors.delete(path);
                    forgottenGone.add(path);
                }
                return null;
            }
            case "employee_save": {
                const { path, employee: emp } = args<{ path: string; employee: Employee }>(raw, ["path", "employee"]);
                const floor = floorOf(path);
                if (emp.slug === SETUP_SLUG) throw `the file name "${SETUP_SLUG}" is reserved for the setup agent. Use another name for the employee.`;
                if (!/^[a-z0-9][a-z0-9-]*$/.test(emp.slug)) throw `bad slug "${emp.slug}"`;
                checkModelAndEffort(`employee ${emp.slug}`, emp.model, emp.effort);
                // Like the Rust side (T-90): "Code Mode" is a Claude option, off for another CLI.
                const saved: Employee = {
                    ...structuredClone(emp),
                    codeMode: emp.cli === "claude" && emp.codeMode === true,
                    // W1.4: like the core, OpenCode has no setting yet, so it is off.
                    accountTools: emp.cli !== "opencode" && emp.accountTools === true,
                };
                const i = floor.employees.findIndex((e) => e.slug === emp.slug);
                if (i >= 0) floor.employees[i] = saved;
                else floor.employees.push(saved);
                emit("floor-changed", { path });
                return viewOf(floor);
            }
            case "proposal_accept":
            case "proposal_refuse": {
                const { path, slug } = args<{ path: string; slug: string }>(raw, ["path", "slug"]);
                const floor = floorOf(path);
                const proposal = floor.raises.find((p) => p.slug === slug);
                const employee = floor.employees.find((e) => e.slug === slug);
                if (!proposal || !employee) throw `REFUSED: there is no proposal for the employee "${slug}".`;
                if (command === "proposal_accept") {
                    if (proposal.permission) employee.policy = proposal.permission.to;
                    if (proposal.accountTools && employee.cli !== "opencode") employee.accountTools = true;
                    if (proposal.manager) {
                        const boss = proposal.manager.to;
                        if (boss !== null && !floor.employees.some((e) => e.slug === boss)) {
                            throw `REFUSED: the proposed manager "${boss}" is not in the team any more. Refuse the proposal.`;
                        }
                        employee.manager = boss;
                    }
                    if (proposal.roleText != null) employee.roleText = proposal.roleText;
                }
                floor.raises = floor.raises.filter((p) => p.slug !== slug);
                emit("floor-changed", { path });
                return viewOf(floor);
            }
            case "employee_remove": {
                const { path, slug } = args<{ path: string; slug: string }>(raw, ["path", "slug"]);
                const floor = floorOf(path);
                const live = floor.sessions.find((x) => x.slug === slug && x.status !== "stopped");
                if (live) throw `employee ${slug} has a live session`;
                floor.raises = floor.raises.filter((p) => p.slug !== slug);
                floor.employees = floor.employees.filter((e) => e.slug !== slug);
                floor.sessions = floor.sessions.filter((x) => x.slug !== slug);
                emit("floor-changed", { path });
                return viewOf(floor);
            }
            case "session_start": {
                const a = args<{ path: string; slug: string; firstMessage: string | null; rows: number; cols: number }>(
                    raw,
                    ["path", "slug", "firstMessage", "rows", "cols"],
                );
                await sleep(config().startCallMs ?? 0);
                if (failOnce.delete(`start:${a.slug}`)) {
                    throw `cannot start ${a.slug}: the program "codex" was not found. Set its path in Programs.`;
                }
                return startSession(a.path, a.slug);
            }
            case "session_resume": {
                const a = args<{ path: string; slug: string; message: string | null; rows: number; cols: number }>(
                    raw,
                    ["path", "slug", "message", "rows", "cols"],
                );
                await sleep(config().startCallMs ?? 0);
                const old = floorOf(a.path).sessions.find((x) => x.slug === a.slug);
                if (failOnce.delete(`resume:${a.slug}`)) {
                    throw `cannot resume ${a.slug}: the session never had a turn, so it has nothing to resume. Start it again.`;
                }
                if (!old?.canResume) throw `employee ${a.slug} has no session to resume`;
                return startSession(a.path, a.slug);
            }
            case "session_stop": {
                const { sessionId } = args<{ sessionId: string }>(raw, ["sessionId"]);
                const s = sessionById(sessionId);
                text(s, "\r\n\x1b[2m[process exited]\x1b[0m\r\n");
                setStatus(s, "stopped");
                return null;
            }
            case "session_attach": {
                const { sessionId, channel } = args<{
                    sessionId: string;
                    channel: { onmessage: (m: OutputMessage) => void };
                }>(raw, ["sessionId", "channel"]);
                const s = sessionById(sessionId);
                s.channel = channel; // a new attach replaces the old one
                const result: AttachResult = { scrollback: bytesToBase64(scrollbackOf(s)) };
                if (s.view.status !== "stopped") {
                    // Live output after attach, with a multi-byte character split over two chunks.
                    // A session that is still `starting` is silent: this waits for the end of the start.
                    const live = enc.encode("\r\n\x1b[2mchannel online ✓ café\x1b[0m\r\n");
                    const cut = live.indexOf(0xe2) + 1; // inside the 3 bytes of U+2713
                    const send = () =>
                        setTimeout(() => {
                            output(s, live.slice(0, cut));
                            setTimeout(() => {
                                output(s, live.slice(cut));
                                showPrompt(s);
                            }, 20);
                        }, 80);
                    if (s.view.status === "starting") s.onReady.push(send);
                    else send();
                }
                return result;
            }
            case "pty_write": {
                const { sessionId, data } = args<{ sessionId: string; data: string }>(raw, ["sessionId", "data"]);
                const s = sessionById(sessionId);
                if (s.view.status === "stopped") throw "the session has no live process";
                echoInput(s, base64ToBytes(data));
                return null;
            }
            case "pty_resize": {
                const { sessionId } = args<{ sessionId: string; rows: number; cols: number }>(raw, [
                    "sessionId",
                    "rows",
                    "cols",
                ]);
                sessionById(sessionId);
                return null;
            }
            case "clear_draft": {
                const { sessionId } = args<{ sessionId: string }>(raw, ["sessionId"]);
                const s = sessionById(sessionId);
                // Like the Rust side: clears the draft flag and the "message waiting" flag, then
                // sends session-changed. The mock also delivers a held message when it can.
                s.view.draft = false;
                if (s.view.messageWaiting && (s.view.status === "idle" || s.view.status === "done")) {
                    text(s, "\r\n\x1b[35m[held message delivered]\x1b[0m\r\n\x1b[32m$\x1b[0m ");
                }
                s.view.messageWaiting = false;
                changed(s);
                return null;
            }
            case "debug_paste": {
                const { sessionId, text: pasted } = args<{ sessionId: string; text: string }>(raw, [
                    "sessionId",
                    "text",
                ]);
                const s = sessionById(sessionId);
                const status = s.view.status;
                if (status === "question" || status === "starting" || status === "stopped") {
                    throw `REFUSED: status ${status}`;
                }
                if (s.view.draft) {
                    s.view.messageWaiting = true;
                    changed(s);
                    throw "REFUSED: draft";
                }
                s.view.messageWaiting = false;
                text(s, `\r\n\x1b[35m[paste]\x1b[0m ${pasted.replace(/\r?\n/g, "\r\n")}\r\n\x1b[32m$\x1b[0m `);
                changed(s);
                return null;
            }
            case "floor_logo": {
                const { path } = args<{ path: string }>(raw, ["path"]);
                return floorOf(path).logo;
            }
            case "logo_generate": {
                const { path, prompt } = args<{ path: string; prompt: string | null }>(raw, ["path", "prompt"]);
                const floor = floorOf(path);
                if (floor.logoBusy) throw "BUSY: a logo generation already runs for this floor";
                // An empty text removes the stored prompt (like the real app). A null keeps it.
                if (prompt !== null) floor.logoPrompt = prompt.trim() === "" ? null : prompt.trim();
                if (!settings.openaiKeySet) {
                    // No key: the call fails at once with `NO_KEY:`, like the real app. Nothing runs.
                    emit("floor-changed", { path });
                    throw "NO_KEY: no OpenAI key is known. Enter a key, or set OPENAI_API_KEY.";
                }
                floor.logoBusy = true;
                floor.logoError = null;
                emit("floor-changed", { path });
                setTimeout(() => {
                    floor.logoBusy = false;
                    floor.logoError = null;
                    floor.logo = makeLogo((floor.name[0] ?? "?").toUpperCase(), (Date.now() / 7) % 360);
                    floor.logoVersion = Date.now();
                    emit("floor-changed", { path });
                }, LOGO_MS);
                return null;
            }
            case "setup_start": {
                const a = args<{ path: string; cli: string; rows: number; cols: number }>(raw, [
                    "path",
                    "cli",
                    "rows",
                    "cols",
                ]);
                await sleep(config().startCallMs ?? 0);
                return startSetup(a.path, a.cli);
            }
            case "settings_get": {
                args(raw, []);
                refreshSandbox();
                return { ...settings };
            }
            case "settings_set": {
                const a = args<{
                    openaiKey: string | null;
                    imageModel: string | null;
                    notifyOnQuestion?: boolean | null;
                    claudeAutoMode?: boolean | null;
                    codexSandbox?: boolean | null;
                    codexSandboxMode?: string | null;
                }>(raw, ["openaiKey", "imageModel"], ["notifyOnQuestion", "codexSandbox", "codexSandboxMode", "claudeAutoMode"]);
                // The new argument wins. The old boolean is "on" (true) or "off" (false).
                let mode: Settings["codexSandboxMode"] | null = null;
                if (a.codexSandboxMode !== undefined && a.codexSandboxMode !== null) {
                    if (a.codexSandboxMode !== "auto" && a.codexSandboxMode !== "on" && a.codexSandboxMode !== "off") {
                        throw `REFUSED: codexSandboxMode must be "auto", "on" or "off", not "${a.codexSandboxMode}"`;
                    }
                    mode = a.codexSandboxMode;
                } else if (a.codexSandbox !== undefined && a.codexSandbox !== null) mode = a.codexSandbox ? "on" : "off";
                if (mode === "on") {
                    // Like the real app: it runs the probe, and it refuses "Always" unless the probe says `works`.
                    const probe = probeNow();
                    if (probe.state === "fails") {
                        throw `the Codex sandbox does not work on this machine, so it cannot be set to "Always": ${probe.detail}`;
                    }
                    if (probe.state === "missing") throw `the Codex sandbox cannot be set to "Always": ${probe.detail}`;
                }
                if (mode !== null) settings.codexSandboxMode = mode;
                if (a.claudeAutoMode !== undefined && a.claudeAutoMode !== null) {
                    settings.claudeAutoMode = a.claudeAutoMode;
                }
                if (a.notifyOnQuestion !== undefined && a.notifyOnQuestion !== null) {
                    settings.notifyOnQuestion = a.notifyOnQuestion;
                }
                if (a.openaiKey !== null) {
                    const key = a.openaiKey.trim();
                    settings.openaiKeySet = key !== "";
                    settings.openaiKeySource = key !== "" ? "config" : null;
                    if (key !== "") {
                        for (const floor of floors.values()) {
                            if (floor.logoError?.startsWith("NO_KEY:")) {
                                floor.logoError = null;
                                emit("floor-changed", { path: floor.path });
                            }
                        }
                    }
                }
                if (a.imageModel !== null) {
                    const model = a.imageModel.trim();
                    if (model !== "" && !isValidModelName(model)) {
                        throw `the image model ${JSON.stringify(model)} is not a valid model name.`;
                    }
                    // An empty text resets the model, like the real app.
                    settings.imageModel = model !== "" ? model : "gpt-image-2.6-sunburst";
                }
                refreshSandbox();
                return { ...settings };
            }
            case "models_get": {
                args(raw, []);
                return catalog();
            }
            case "models_set_custom": {
                const a = args<{ kind: string; models: string[] }>(raw, ["kind", "models"]);
                if (a.kind !== "claude" && a.kind !== "codex" && a.kind !== "opencode" && a.kind !== "image") {
                    throw `unknown model list ${JSON.stringify(a.kind)} (use claude, codex, opencode or image)`;
                }
                const names = a.models.map((m) => m.trim());
                for (const name of names) {
                    if (!isValidModelName(name)) throw `the model name ${JSON.stringify(name)} is not a valid model name.`;
                }
                const base = catalog()[a.kind].filter((m) => !m.custom).map((m) => m.id);
                custom[a.kind] = names.filter((n, i) => !base.includes(n) && names.indexOf(n) === i);
                return catalog();
            }
            case "floor_defaults_set": {
                const a = args<{ path: string; defaults: FloorDefaults }>(raw, ["path", "defaults"]);
                const floor = floorOf(a.path);
                checkModelAndEffort("default", a.defaults.model, a.defaults.effort);
                floor.defaults = {
                    cli: a.defaults.cli ?? null,
                    model: a.defaults.model ?? null,
                    effort: a.defaults.effort ?? null,
                    policy: a.defaults.policy ?? null,
                };
                emit("floor-changed", { path: a.path });
                return viewOf(floor);
            }
            case "programs_get": {
                args(raw, []);
                // `rtk` is optional. The e2e check sets `__towerMockConfig.rtk` to find it.
                programs.rtk = config().rtk ? "/usr/local/bin/rtk" : null;
                return { ...programs, overrides: { ...programs.overrides } };
            }
            case "programs_set": {
                const { name, path } = args<{ name: ProgramName; path: string }>(raw, ["name", "path"]);
                if (name !== "claude" && name !== "codex" && name !== "node" && name !== "opencode") throw `unknown program ${name}`;
                if (path.trim() === "") {
                    // An empty path removes the override. The app searches again, and shows what it finds.
                    programs.overrides[name] = null;
                    programs[name] = FOUND[name];
                } else {
                    programs.overrides[name] = path.trim();
                    programs[name] = path.trim();
                }
                return { ...programs, overrides: { ...programs.overrides } };
            }
            case "codex_sandbox_probe": {
                args(raw, []);
                await sleep(config().sandboxProbeMs ?? 0);
                return probeNow();
            }
            case "program_test": {
                const { name } = args<{ name: ProgramName }>(raw, ["name"]);
                if (name !== "claude" && name !== "codex" && name !== "node" && name !== "opencode") throw `unknown program ${name}`;
                await sleep(config().programTestMs ?? 0);
                const path = programs[name];
                if (path === null) {
                    return { ok: false, path: null, output: `The program "${name}" was not found. Set its path in Programs.` };
                }
                // A path whose file name starts with "broken" is a program that fails (for the e2e check).
                if (/(^|\/)broken[^/]*$/.test(path)) {
                    return { ok: false, path, output: "exit code 2: unknown option --version" };
                }
                return { ok: true, path, output: VERSIONS[name] };
            }
            case "task_list": {
                const a = args<{ path: string }>(raw, ["path"]);
                return floorOf(a.path).tasks.map((t) => ({ ...t.view }));
            }
            case "task_get": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const t = taskOf(floorOf(a.path), a.id);
                return { task: { ...t.view }, events: t.events.map((e) => ({ ...e })) } satisfies TaskDetail;
            }
            case "task_create": {
                const a = args<{ path: string; title: string; description: string }>(raw, ["path", "title", "description"]);
                const floor = floorOf(a.path);
                const t = makeTask(floor, "operator", a.title, a.description);
                emit("tasks-changed", { path: a.path });
                return { ...t.view };
            }
            case "task_assign": {
                const a = args<{ path: string; id: number; slug: string }>(raw, ["path", "id", "slug"]);
                const floor = floorOf(a.path);
                const t = taskOf(floor, a.id);
                if (a.slug === SETUP_SLUG || !floor.employees.some((e) => e.slug === a.slug)) {
                    throw `There is no employee with the slug "${a.slug}" on this floor. Use the tool org_chart to see the team.`;
                }
                assignTask(t, "operator", a.slug);
                emit("tasks-changed", { path: a.path });
                return { ...t.view };
            }
            case "task_update": {
                const a = args<{ path: string; id: number; status: TaskStatus; note: string | null }>(raw, [
                    "path",
                    "id",
                    "status",
                    "note",
                ]);
                const t = taskOf(floorOf(a.path), a.id);
                if (!TASK_STATUSES.includes(a.status)) throw `unknown variant \`${a.status}\``;
                const note = a.note ?? null;
                if (note !== null && [...note].length > 20_000) {
                    throw `The note is too long: ${[...note].length} characters. The limit is 20000. Write a shorter text, or put the details in a file.`;
                }
                updateTask(t, "operator", a.status, note, null);
                emit("tasks-changed", { path: a.path });
                return { ...t.view };
            }
            case "task_merge": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const floor = floorOf(a.path);
                const t = taskOf(floor, a.id);
                if (t.view.status !== "review" && t.view.status !== "blocked") {
                    throw `Task T-${a.id} has the status ${t.view.status}. Only a task in review or blocked can be merged.`;
                }
                if (t.view.branch === null) {
                    const note = "There is nothing to merge: the task has no worktree and no branch. The work is in the project folder.";
                    updateTask(t, "operator", "done", note, null);
                    emit("tasks-changed", { path: a.path });
                    return { merged: true, message: `Task T-${a.id}: ${note} The status is done.`, task: { ...t.view } } satisfies TaskMerge;
                }
                if (floor.mergeBlock !== null) {
                    updateTask(t, "operator", "blocked", floor.mergeBlock, null);
                    emit("tasks-changed", { path: a.path });
                    emit("notice", { path: a.path, kind: "task_blocked", text: `Task T-${a.id} is blocked: ${floor.mergeBlock}` });
                    return {
                        merged: false,
                        message: `Task T-${a.id} is blocked and not merged. ${floor.mergeBlock} The status is blocked.`,
                        task: { ...t.view },
                    } satisfies TaskMerge;
                }
                const branch = t.view.branch;
                const note = `Merged ${branch} into main (commit 89abcdef0123). The worktree is removed. The branch is removed.`;
                updateTask(t, "operator", "done", note, null);
                t.view.worktree = null;
                emit("tasks-changed", { path: a.path });
                return { merged: true, message: `Task T-${a.id}: ${note} The status is done.`, task: { ...t.view } } satisfies TaskMerge;
            }
            case "task_diff": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const t = taskOf(floorOf(a.path), a.id);
                if (t.view.branch === null) {
                    return {
                        branch: null,
                        baseBranch: null,
                        stat: "",
                        patch: "",
                        truncated: false,
                        note: "This task has no git branch: no worktree was made for it. The employee edits the project folder directly, so there is no diff to show.",
                    } satisfies TaskDiff;
                }
                return {
                    branch: t.view.branch,
                    baseBranch: t.view.baseBranch,
                    stat: " a.txt | 1 +\n 1 file changed, 1 insertion(+)\n",
                    patch:
                        "diff --git a/a.txt b/a.txt\nnew file mode 100644\nindex 0000000..8c7e5a6\n--- /dev/null\n+++ b/a.txt\n@@ -0,0 +1 @@\n+A\n",
                    truncated: false,
                    note: null,
                } satisfies TaskDiff;
            }
            case "task_discard": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const t = taskOf(floorOf(a.path), a.id);
                if (t.view.status === "done") throw `Task T-${a.id} is done. The app does not discard a done task.`;
                updateTask(t, "operator", "blocked", "discarded by the operator", null);
                t.view.branch = null;
                t.view.baseBranch = null;
                t.view.baseCommit = null;
                t.view.worktree = null;
                emit("tasks-changed", { path: a.path });
                return { ...t.view };
            }
            case "floor_permissions_get": {
                const a = args<{ path: string }>(raw, ["path"]);
                return [...floorOf(a.path).permissions];
            }
            case "floor_permissions_set": {
                const a = args<{ path: string; allow: string[] }>(raw, ["path", "allow"]);
                const floor = floorOf(a.path);
                const clean: string[] = [];
                for (const raw of a.allow) {
                    const rule = raw.trim();
                    const bad = checkAllowRule(rule);
                    if (bad !== null) throw `the rule "${rule}" is refused: ${bad}`;
                    // A rule that the client check accepts and that the "server" refuses, for the e2e check.
                    if (rule.includes("server-says-no")) throw `the rule "${rule}" is refused by the server: this word is on its list.`;
                    if (!clean.includes(rule)) clean.push(rule);
                }
                if (clean.length > ALLOW_RULES_MAX) throw `there are ${clean.length} rules, and the limit is ${ALLOW_RULES_MAX}`;
                floor.permissions = clean;
                floor.permissionsStored = true;
                emit("floor-changed", { path: a.path });
                // The server gives one warning for each rule that runs the code of the project.
                const warnings = clean.map(ruleWarning).filter((w): w is string => w !== null);
                return { allow: [...clean], warnings } satisfies PermissionsSaved;
            }
            case "floor_permissions_proposed": {
                const a = args<{ path: string }>(raw, ["path"]);
                const floor = floorOf(a.path);
                return floor.permissionsStored ? [] : [...floor.proposed];
            }
            case "team_resume": {
                const a = args<{ path: string }>(raw, ["path"]);
                const floor = floorOf(a.path);
                if (floor.resumeProgress !== null) throw "the last team is resuming now";
                const list = [...floor.resumable];
                if (list.length === 0) throw "there is no session of the last team to resume";
                floor.resumeProgress = { done: 0, total: list.length };
                emit("floor-changed", { path: a.path });
                void (async () => {
                    let sandboxNoticeSent = false;
                    for (const [index, slug] of list.entries()) {
                        if (index > 0) await sleep(config().resumePauseMs ?? 400);
                        try {
                            if (failResume.delete(slug)) throw "forced test failure";
                            startSession(a.path, slug);
                            floor.resumable = floor.resumable.filter((s) => s !== slug);
                        } catch (e) {
                            if (String(e).startsWith("SANDBOX_DOWN:")) {
                                // One notice for the team, as the real app sends (one in each 60 s).
                                if (!sandboxNoticeSent) emit("notice", { path: a.path, kind: "sandbox_down", text: String(e) });
                                sandboxNoticeSent = true;
                            } else emit("notice", { path: a.path, kind: "resume_failed", text: `Could not resume ${slug}: ${String(e)}` });
                        }
                        floor.resumeProgress = { done: index + 1, total: list.length };
                        emit("floor-changed", { path: a.path });
                    }
                    floor.resumeProgress = null;
                    emit("floor-changed", { path: a.path });
                })();
                return { done: 0, total: list.length } satisfies ResumeProgress;
            }
            case "operator_request_clear": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const floor = floorOf(a.path);
                // An unknown ID is not an error. `floor-changed` follows in each case.
                floor.requests = floor.requests.filter((r) => r.id !== a.id);
                emit("floor-changed", { path: a.path });
                return null;
            }
            // ---- W1 (docs/ipc-w1.md) ----
            case "questions_list": {
                const a = args<{ path: string }>(raw, ["path"]);
                return structuredClone(floorOf(a.path).questions.filter((q) => q.state === "open" || q.state === "discussing"));
            }
            case "question_answer": {
                const a = args<{ path: string; id: number; choice: string | null; text: string | null }>(raw, ["path", "id", "choice", "text"]);
                const q = openQuestion(a.path, a.id);
                if (a.choice !== null && !q.choices.includes(a.choice)) throw `BAD_ARGS: "${a.choice}" is not a choice of this question.`;
                const text = (a.text ?? "").trim();
                if (a.choice === null && (text.length < 1 || [...text].length > 2000)) throw "BAD_ARGS: Write an answer of 1 to 2000 characters.";
                const parts = [a.choice, text].filter((p) => p !== null && p !== "").join(". ");
                q.state = "answered";
                q.answer = `Answer to your question "${q.subject}": ${parts}${parts.endsWith(".") ? "" : "."}`;
                q.answeredAt = Date.now();
                emit("questions-changed", { path: a.path });
                return structuredClone(q);
            }
            case "question_close": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const q = openQuestion(a.path, a.id);
                q.state = "closed";
                q.answer = `The operator closed your question "${q.subject}" with no answer.`;
                q.answeredAt = Date.now();
                emit("questions-changed", { path: a.path });
                return structuredClone(q);
            }
            case "question_talk": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const q = openQuestion(a.path, a.id);
                q.state = "discussing";
                emit("questions-changed", { path: a.path });
                return structuredClone(q);
            }
            case "floor_manager_start": {
                const a = args<{ path: string; rows: number; cols: number }>(raw, ["path", "rows", "cols"]);
                await sleep(config().startCallMs ?? 0);
                return startFloorManager(a.path);
            }
            case "floor_manager_cli_get": {
                const a = args<{ path: string }>(raw, ["path"]);
                return floorOf(a.path).floorManagerCli;
            }
            case "floor_manager_cli_set": {
                const a = args<{ path: string; cli: string }>(raw, ["path", "cli"]);
                const floor = floorOf(a.path);
                if (a.cli !== "claude" && a.cli !== "codex" && a.cli !== "opencode") throw `BAD_ARGS: unknown CLI "${a.cli}".`;
                floor.floorManagerCli = a.cli;
                return a.cli;
            }
            case "task_report": {
                const a = args<{ path: string; id: number }>(raw, ["path", "id"]);
                const t = taskOf(floorOf(a.path), a.id);
                if (t.view.report === null) return null;
                if (t.reportText === null) throw `cannot read the report file ${t.view.report}: No such file or directory (os error 2)`;
                return t.reportText;
            }
            default: {
                const result = layouts.handle(command, raw);
                if (result) return result.value;
                throw `unknown command ${command}`;
            }
        }
    }

    (globalThis as Record<string, unknown>).__towerMock = {
        codexStarts,
        output(sessionId, value) {
            text(sessionById(sessionId), value);
        },
        leaveStarting(sessionId) {
            const s = sessionById(sessionId);
            if (s.view.status === "starting") setStatus(s, s.view.slug === SETUP_SLUG ? "working" : "idle");
        },
        employeeStart(path, bySlug, slug) {
            const floor = floorOf(path);
            const by = floor.employees.find((e) => e.slug === bySlug);
            const target = floor.employees.find((e) => e.slug === slug);
            if (!by || !target) throw `unknown employee ${by ? slug : bySlug}`;
            const view = startSession(path, slug);
            emit("employee-started", {
                path,
                sessionId: view.sessionId,
                slug,
                name: target.name,
                bySlug,
                byName: by.name,
                resumed: false,
            });
            return view.sessionId;
        },
        taskByEmployee(path, bySlug, change) {
            const floor = floorOf(path);
            let id: number;
            if ("create" in change) {
                id = makeTask(floor, bySlug, change.create, change.description ?? "").view.id;
            } else if ("assign" in change) {
                id = change.id;
                assignTask(taskOf(floor, id), bySlug, change.assign);
            } else {
                id = change.id;
                updateTask(taskOf(floor, id), bySlug, change.status, change.note ?? null, change.report ?? null);
            }
            emit("tasks-changed", { path });
            return id;
        },
        taskWorktree(path, id) {
            giveWorktree(taskOf(floorOf(path), id));
            emit("tasks-changed", { path });
        },
        blockMerge(path, reason) {
            floorOf(path).mergeBlock = reason;
        },
        setResumable(path, slugs) {
            floorOf(path).resumable = [...slugs];
            emit("floor-changed", { path });
        },
        proposeRaise(path, proposal) {
            const floor = floorOf(path);
            floor.raises = [...floor.raises.filter((p) => p.slug !== proposal.slug), { ...structuredClone(proposal), at: Date.now() }];
            emit("floor-changed", { path });
        },
        failResume(slug) {
            failResume.add(slug);
        },
        failNext(command, text) {
            failNext.set(command, text);
        },
        freeze(on) {
            frozen = on;
            if (on) {
                for (const s of sessions.values()) {
                    if (s.timer) clearTimeout(s.timer);
                    s.timer = null;
                }
            }
        },
        setStatus(sessionId, status) {
            setStatus(sessionById(sessionId), status);
        },
        startSession(path, slug) {
            return startSession(path, slug).sessionId;
        },
        addEmployees(path, count) {
            const floor = floorOf(path);
            const start = floor.employees.length;
            const pm = floor.employees.find((e) => e.role === "Project Manager")?.slug ?? floor.employees[0].slug;
            for (let i = 0; i < count; i++) {
                const e = employee(`gen-${start + i}`, `Worker ${String(start + i).padStart(2, "0")}`, "Engineer", pm, "claude");
                e.model = null;
                floor.employees.push(e);
            }
            emit("floor-changed", { path });
        },
        deliverMessage(path, fromSlug, toSlug, what) {
            const floor = floorOf(path);
            const nameOf = (slug: string): string =>
                slug === "operator" ? "Operator" : (floor.employees.find((e) => e.slug === slug)?.name ?? slug);
            const body = typeof what === "string" ? what : what.status === undefined ? `Title: ${taskOf(floor, what.task).view.title}` : `Title: ${taskOf(floor, what.task).view.title}\nStatus: ${what.status}`;
            // The same rule as the Rust side: remove control characters, turn a newline into a space, keep 80 characters.
            // eslint-disable-next-line no-control-regex
            const preview = [...body.replace(/\r\n/g, "\n").replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u200b-\u200f\u2028-\u202e\ufeff]/g, "").replace(/[\n\t]/g, " ")]
                .slice(0, 80)
                .join("");
            emit("message-delivered", {
                path,
                fromSlug,
                fromName: nameOf(fromSlug),
                toSlug,
                toName: nameOf(toSlug),
                kind: typeof what === "string" ? "message" : "task",
                taskId: typeof what === "string" ? null : what.task,
                taskStatus: typeof what === "string" || what.status === undefined ? null : what.status,
                preview,
            });
        },
        notice(path, text, kind = "task_blocked", slug) {
            emit("notice", slug === undefined ? { path, kind, text } : { path, kind, text, slug });
        },
        goneFloor(path) {
            const floor = floorOf(path);
            floor.gone = true;
            const live = [...sessions.values()].filter((s) => s.path === path && s.view.status !== "stopped").length;
            const running = live === 0 ? "" : live === 1 ? " 1 session of it still runs." : ` ${live} sessions of it still run.`;
            emit("floor-changed", { path });
            emit("notice", { path, kind: "floor_gone", text: `The folder of the floor ${floor.name} is gone: ${path}.${running}` });
        },
        backFloor(path) {
            const floor = floorOf(path);
            floor.gone = false;
            emit("floor-changed", { path });
            emit("notice", { path, kind: "floor_back", text: `The folder of the floor ${floor.name} is back: ${path}.` });
        },
        setProposed(path, rules) {
            const floor = floorOf(path);
            floor.proposed = [...rules];
            floor.permissionsStored = false;
        },
        setEmployeeErrors(path, errors) {
            floorOf(path).employeeErrors = [...errors];
            emit("floor-changed", { path });
        },
        setDescription(path, text) {
            floorOf(path).description = text;
            emit("floor-changed", { path });
        },
        operatorRequest(path, slug, text) {
            const floor = floorOf(path);
            const emp = floor.employees.find((e) => e.slug === slug);
            if (!emp) throw `unknown employee ${slug}`;
            const length = [...text].length;
            if (length < 1 || length > 500) throw `the text of a request has 1 to 500 characters, not ${length}`;
            // eslint-disable-next-line no-control-regex
            if (/[\u0000-\u0009\u000b-\u001f\u007f-\u009f]/.test(text)) throw "the text of a request has a control character";
            requestCounter += 1;
            const request: OperatorRequest = { id: requestCounter, slug, name: emp.name, role: emp.role, text, at: Date.now() };
            // One request for each employee: the new call replaces the old request.
            floor.requests = [...floor.requests.filter((r) => r.slug !== slug), request];
            emit("floor-changed", { path });
            emit("operator-request", { path, ...request });
            return request.id;
        },
        askQuestion(path, slug, question) {
            const floor = floorOf(path);
            const emp = floor.employees.find((e) => e.slug === slug);
            if (!emp) throw `unknown employee ${slug}`;
            const subject = question.subject.trim();
            if (subject.length < 1 || [...subject].length > 80 || subject.includes("\n")) throw "the subject has 1 to 80 characters on one line";
            const choices = question.choices ?? [];
            if (choices.length > 6) throw "a question has 6 choices at most";
            const live = floor.questions.filter((q) => q.slug === slug && (q.state === "open" || q.state === "discussing"));
            const same = live.find((q) => q.subject === subject);
            if (same) {
                same.context = question.context ?? "";
                same.choices = [...choices];
                same.allowText = choices.length === 0;
                same.taskId = question.taskId ?? null;
                emit("questions-changed", { path });
                return same.id;
            }
            if (live.length >= 3) throw `${emp.name} has 3 open questions. Withdraw one first.`;
            questionCounter += 1;
            floor.questions.push({
                id: questionCounter,
                path,
                slug,
                name: emp.name,
                role: emp.role,
                subject,
                context: question.context ?? "",
                choices: [...choices],
                allowText: choices.length === 0,
                taskId: question.taskId ?? null,
                askedAt: Date.now(),
                state: "open",
                answer: null,
                answeredAt: null,
            });
            emit("questions-changed", { path });
            // As the core (W1.6): a new question also gives the notification `operator-request`, with the text of today's request.
            const context = question.context ?? "";
            const text = context === "" ? subject : context.replace(/\n/g, " ").startsWith(subject) ? context : `${subject}\n${context}`;
            emit("operator-request", { path, id: questionCounter, slug, name: emp.name, role: emp.role, text, at: Date.now() });
            return questionCounter;
        },
        withdrawQuestion(path, id) {
            const q = openQuestion(path, id);
            q.state = "withdrawn";
            q.answeredAt = Date.now();
            emit("questions-changed", { path });
        },
        patchFloor(path, change) {
            const floor = floorOf(path);
            if (change.defaults) floor.defaults = { ...floor.defaults, ...change.defaults };
            if (change.employee) {
                const e = floor.employees.find((x) => x.slug === change.employee?.slug);
                if (e) Object.assign(e, change.employee.patch);
            }
            emit("floor-changed", { path });
        },
        addLayout(layout) {
            layouts.addSource(layout);
        },
    } satisfies MockControl;

    return {
        kind: "mock",
        async invoke<T>(command: string, a?: Record<string, unknown>): Promise<T> {
            // A little delay, like a real IPC call.
            await new Promise((r) => setTimeout(r, 5));
            // A log of calls, for the e2e check (`window.__towerMockCalls`).
            const log = ((globalThis as Record<string, unknown>).__towerMockCalls ??= []) as unknown[];
            log.push({ command, args: a && "channel" in a ? { ...a, channel: "[channel]" } : a });
            const refusal = failNext.get(command);
            if (refusal !== undefined) {
                failNext.delete(command);
                throw refusal;
            }
            return (await handle(command, a)) as T;
        },
        async listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
            const set = listeners.get(event) ?? new Set();
            set.add(handler as (payload: unknown) => void);
            listeners.set(event, set);
            return () => set.delete(handler as (payload: unknown) => void);
        },
        newChannel(onMessage) {
            return { onmessage: onMessage };
        },
    };
}
