// Types copied from docs/ipc-final.md (`gone`), docs/ipc-m3.md (worktrees, the restore of the team, `[permissions]`), docs/ipc-m2.md (tasks),
// docs/ipc-m1.md ("Types" and "Events"), docs/ipc-visuals-init.md (section 3) and docs/ipc-settings.md (section 3).
// Keep in step with those files.

export type Status = "starting" | "working" | "idle" | "question" | "done" | "stopped";
export type CliKind = "claude" | "codex" | "opencode";
export type Policy = "read_only" | "edit_in_worktree" | "ask_always";

export interface FloorEntry {
    path: string;
    name: string | null;
    missing: boolean;
    logoVersion: number | null; // modification time of logo.png in ms, null when there is no logo
}

export interface Employee {
    slug: string; // [a-z0-9][a-z0-9-]*, unique in the floor
    name: string;
    role: string; // "CEO", "Project Manager", "Engineer", ...
    manager: string | null; // slug of the manager
    cli: CliKind;
    model: string | null;
    effort: string | null;
    /** Claude only: start the CLI with CLAUDE_CODE_EXPERIMENTAL_CODE_MODE=1 (T-90). The app always
     *  sends it; it is optional so that older test data and a client with no field read as off. */
    codeMode?: boolean;
    /** The online tools of the account (docs/ipc-w1.md section 1, W spec C.6). Missing: false. */
    accountTools?: boolean;
    /** A staff employee, for example the Efficiency Officer (W spec C.5). Missing: false. */
    staff?: boolean;
    policy: Policy;
    roleText: string;
}

export interface SessionView {
    sessionId: string; // app session ID
    slug: string; // employee
    status: Status;
    draft: boolean; // the operator has unsent text in this terminal
    messageWaiting: boolean; // a paste was refused and waits
    canResume: boolean; // stopped, and a CLI session ID is stored
    // W1 (docs/ipc-w1.md section 1). The app always sends them; optional so that older test data stays valid.
    cli?: CliKind | null; // the CLI that the app started. null: not stored
    model?: string | null; // the model that the app gave. null: the default of the CLI
    effort?: string | null; // the effort that the app gave. null: the default
    reportedModel?: string | null; // the model that the CLI reported in a hook event. null: none yet
    accountTools?: boolean | null; // the online tools of the account at the start of this session. null: not known
    messageInInputBox?: boolean; // a paste that the prompt gate stopped is in the input box, not sent
}

/** `[defaults]` of `floor.toml`. A null field is not in the file. */
export interface FloorDefaults {
    cli: CliKind | null;
    model: string | null;
    effort: string | null;
    policy: Policy | null;
}

export interface FloorView {
    path: string;
    name: string;
    employees: Employee[];
    employeeErrors: string[]; // employee files that did not load
    sessions: SessionView[]; // one for each employee that has a live or a last session
    description: string | null; // [brand] description
    logoPrompt: string | null; // [brand] logo_prompt
    logoVersion: number | null;
    logoBusy: boolean; // a logo generation runs now for this floor
    logoError: string | null; // the error text of the last failed generation (in memory only)
    setupSessionId: string | null; // the live setup session, if one runs
    defaults: FloorDefaults; // [defaults] of floor.toml
    resumable: string[]; // employees that were live at the last close and can resume now, managers first (M3)
    resumeProgress: ResumeProgress | null; // the background resume of the last team, null when none runs (M3)
    gone: boolean; // the folder of the floor is gone (docs/ipc-final.md). false in normal use
    requests: OperatorRequest[]; // the open requests for the operator, oldest first (docs/ipc-final.md). A missing field is an empty list
    proposals?: Proposal[]; // the raises of the Floor Manager that wait for the operator (docs/ipc-w1.md section 5). Missing: none
}

/**
 * The changes that the Floor Manager proposed for one employee (docs/ipc-w1.md section 5, W spec C.2): a raise, a new
 * manager, a new role text. They are not applied until the operator accepts them in the employee form. Memory only in the
 * app: a restart drops them.
 */
export interface Proposal {
    slug: string; // the employee
    permission?: { from: Policy; to: Policy } | null; // a policy with fewer prompts. null: none
    accountTools: boolean; // true: the online tools of the account from off to on
    manager?: { from: string | null; to: string | null } | null; // a new manager (slugs; null: no manager). null: no change
    roleText?: string | null; // the new role text. null: no change
    at: number; // Unix ms of the last change
}

/**
 * A request of a blocked employee for the operator (docs/ipc-final.md, "Requests for the operator"). The employee calls
 * the MCP tool `ask_operator`. The request stays until the operator clears it. There is one request for each employee.
 */
export interface OperatorRequest {
    id: number; // unique in this app run
    slug: string; // the employee that asks
    name: string;
    role: string;
    text: string; // one to 500 characters, no control character except newline
    at: number; // Unix ms
}

/** Payload of the `operator-request` event: sent one time when a request is made, after `floor-changed`. */
export type OperatorRequestPayload = { path: string } & OperatorRequest;

/** How far the resume of the last team is. `done` counts the starts that were tried (docs/ipc-m3.md). */
export interface ResumeProgress {
    done: number;
    total: number;
}

/** `SessionView.slug` of the setup session. The slug is reserved: `employee_save` refuses it. */
export const SETUP_SLUG = "setup";

/** `SessionView.slug` of the Floor Manager (W spec C.2). Reserved: `employee_save` refuses it. */
export const FLOOR_MANAGER_SLUG = "floor-manager";

/** The stored state of the setting "Codex sandbox". */
export type CodexSandboxMode = "auto" | "on" | "off";

/** What a Codex start gets now (see `Settings.codexSandboxEffective`). */
export type CodexSandboxEffective = "on" | "off" | "refused";

export interface Settings {
    openaiKeySet: boolean;
    openaiKeySource: "config" | "env" | null;
    imageModel: string;
    /** `[interface] notify_on_question` of the app config. The default is true. */
    notifyOnQuestion: boolean;
    /** `[claude] auto_mode` of the app config: Claude employees start in the permission mode `auto`. The default is true. */
    claudeAutoMode?: boolean;
    /**
     * `[codex] sandbox` of the app config as it is stored: `auto` (no key, the default), `on` ("Always") or `off`
     * ("Never"). It applies at the next start of a session.
     */
    codexSandboxMode: CodexSandboxMode;
    /**
     * What a Codex start gets now: `on` (the sandbox profile), `off` (full access: the mode is `off`, or the mode is
     * `auto` and the sandbox does not work) or `refused` (the mode is `on` and the sandbox does not work, so a Codex start
     * is refused). The app takes it from the last probe.
     */
    codexSandboxEffective: CodexSandboxEffective;
    /** The old boolean field. Since 2026-11-21 it is the EFFECTIVE state: true when `codexSandboxEffective` is `on`. */
    codexSandbox: boolean;
    /** The home folder of the app. The "Browse..." dialog opens there when no floor gives a better place. Null when unknown. */
    homeDir: string | null;
}

export interface ModelOption {
    id: string; // the value that goes to the CLI
    label: string; // text for the list
    efforts: string[]; // empty for an image model
    defaultEffort: string | null;
    custom: boolean; // from the [models] table of the app config
}

export interface ModelCatalog {
    claude: ModelOption[];
    codex: ModelOption[];
    /** The OpenCode models (`provider/model`). They have no efforts. */
    opencode: ModelOption[];
    image: ModelOption[];
    codexSource: "cache" | "builtin";
}

/** The lists that take custom models. */
export type ModelKind = "claude" | "codex" | "opencode" | "image";

export interface Programs {
    claude: string | null;
    codex: string | null;
    node: string | null;
    /** The optional program `opencode`. Null when the app finds none. */
    opencode: string | null;
    hook: string;
    /** The optional program `rtk`. Null when the app finds none. It has no override. */
    rtk: string | null;
    /** The path that the operator set for each program. Null: no override (the app searches). */
    overrides: Record<ProgramName, string | null>;
}

/** Result of `program_test`: `<path> --version` with the environment of a session. */
export interface ProgramTestResult {
    ok: boolean;
    /** The path that was tried. Null when the app found no program with this name. */
    path: string | null;
    /** The first line of the output, or the error text. At most 200 characters. */
    output: string;
}

/** Result of `codex_sandbox_probe`: `bwrap --unshare-user --ro-bind / / true` with the environment of a session. */
export interface SandboxProbe {
    /** `works`, `fails` (bwrap is there but it failed or hung), or `missing` (no bwrap in the PATH). */
    state: "works" | "fails" | "missing";
    /** One line: the path of bwrap, the first line of its error, or a short sentence. */
    detail: string;
}

/** Message on the output channel of `session_attach`: base64 of the output bytes, in order. */
export interface OutputMessage {
    data: string;
}

/** Result of `session_attach`. `scrollback` is base64. */
export interface AttachResult {
    scrollback: string;
}

/** Payload of the `session-changed` event. */
export interface SessionChangedPayload {
    path: string;
    session: SessionView;
}

/** Payload of the `floor-changed` event. */
export interface FloorChangedPayload {
    path: string;
}

/** Payload of the `employee-started` event (docs/ipc-m1.md, "Events"). */
export interface EmployeeStartedPayload {
    path: string;
    sessionId: string; // the new session. Its `session-changed` events come as for any session
    slug: string; // the employee that was started
    name: string;
    bySlug: string; // the employee that started it
    byName: string;
    resumed: boolean; // the last CLI session was resumed (not a fresh start)
}

/** Payload of the `message-delivered` event (docs/ipc-final.md): the app delivered a message to a session. */
export interface MessageDeliveredPayload {
    path: string;
    fromSlug: string; // "operator" for a task that the operator gave
    fromName: string;
    toSlug: string;
    toName: string;
    kind: "message" | "task";
    taskId: number | null; // the task of a "task" message
    /** A task status message: the status it names ("review"). "" when unknown. null: an assignment, or not a task message. */
    taskStatus: string | null;
    preview: string; // the first 80 characters of the body, one line. Never the full text
}

/** Payload of the `tasks-changed` event (docs/ipc-m2.md). */
export interface TasksChangedPayload {
    path: string;
}

/**
 * Kinds of the `notice` event that the UI knows (docs/ipc-m3.md and docs/ipc-final.md). The Rust side
 * can send another kind later: the UI shows it as an information toast.
 */
export type NoticeKind =
    | "task_blocked"
    | "resume_failed"
    | "sandbox_down"
    | "sandbox_auto_off"
    | "task_done_unmerged"
    | "exchange_stopped"
    | "loop_suspected"
    | "floor_gone"
    | "floor_back";

/** Payload of the `notice` event (docs/ipc-m3.md): something the operator must see. */
export interface NoticePayload {
    path: string;
    kind: NoticeKind | string;
    text: string;
    /** The employee that the notice is about: for `exchange_stopped` and `loop_suspected`, the employee that sent the message over the limit. */
    slug?: string;
}

/** The state of an operator question (docs/ipc-w1.md section 2, W spec C.3). */
export type QuestionState = "open" | "discussing" | "answered" | "closed" | "withdrawn";

/** One question of the operator question queue (docs/ipc-w1.md section 2). */
export interface OperatorQuestion {
    id: number;
    path: string;
    slug: string;
    name: string;
    role: string;
    subject: string; // 1 to 80 characters, one line
    context: string; // 0 to 2,000 characters
    choices: string[]; // 0 to 6, each 1 to 80 characters
    allowText: boolean; // true when there is no choice
    taskId: number | null;
    askedAt: number;
    state: QuestionState;
    answer: string | null;
    answeredAt: number | null;
}

/** Payload of the event `questions-changed`: the UI reads `questions_list` again. */
export interface QuestionsChangedPayload {
    path: string;
}

/**
 * Result of `floor_permissions_set` (docs/ipc-m3.md, "Where the rules are"). `allow` is the stored list.
 * Each warning is `<rule>: This rule lets each agent of the floor run the project's own code with no question.`
 */
export interface PermissionsSaved {
    allow: string[];
    warnings: string[];
}

export type TaskStatus = "todo" | "in_progress" | "blocked" | "review" | "done";

/** A task of a floor (docs/ipc-m2.md). */
export interface TaskView {
    id: number; // the number in the floor. The UI shows "T-" + id
    title: string;
    description: string;
    parent: number | null;
    creator: string; // an employee slug, or "operator"
    assignee: string | null;
    assigner: string | null; // an employee slug, or "operator"
    status: TaskStatus;
    report: string | null; // relative to the floor folder: ".swarm/reports/T-12.md"
    createdAt: number; // Unix ms
    updatedAt: number; // Unix ms
    branch: string | null; // the git branch of the task, "task/T-12-add-login" (docs/ipc-m3.md)
    baseBranch: string | null; // the branch of the main checkout when the worktree was made
    baseCommit: string | null; // the commit of the main checkout when the worktree was made
    worktree: string | null; // relative to the floor folder: ".swarm/worktrees/T-12". null when there is none now
}

/** The result of `task_merge`. A merge that is blocked has `merged` false and the task is `blocked`. */
export interface TaskMerge {
    merged: boolean;
    message: string;
    task: TaskView;
}

/** The result of `task_diff`. */
export interface TaskDiff {
    branch: string | null;
    baseBranch: string | null;
    stat: string;
    patch: string;
    truncated: boolean;
    note: string | null;
}

export type TaskEventKind = "created" | "assigned" | "status" | "comment" | "report" | "worktree";

export interface TaskEvent {
    id: number;
    at: number; // Unix ms
    author: string; // an employee slug, or "operator"
    kind: TaskEventKind;
    value: string | null; // status: the new status. assigned: the slug. report: the path
    text: string | null; // status: the note. comment: the comment
}

export interface TaskDetail {
    task: TaskView;
    events: TaskEvent[]; // oldest first
}

/** Names accepted by `programs_set`. */
export type ProgramName = "claude" | "codex" | "node" | "opencode";

/** A session that the UI tracks, with the floor it belongs to. UI type, not part of the contract. */
export interface TrackedSession extends SessionView {
    path: string;
}

export const ALL_STATUSES: Status[] = ["starting", "working", "idle", "question", "done", "stopped"];

// ---- Mods, layouts and themes (docs/ipc-mods.md section 9; M1: the UI state and the layouts) ----

export type ItemOrigin = "builtin" | "user";

export interface UiState {
    /** The active layout name. */
    layout: string;
    /** The active theme name. */
    theme: string;
    /** Safe mode is on in this run (M2; always false in M1). */
    safe: boolean;
    /** "sealed": text set A of the review dialog; "open": the fallback set B. M1 gives "open". */
    modNetwork: "sealed" | "open";
}

export interface LayoutEntry {
    name: string;
    title: string;
    origin: ItemOrigin;
    /** A changed copy exists in the app state folder. */
    changed: boolean;
    /** A changed copy exists AND the source changed after the copy was made. */
    sourceChanged: boolean;
    theme: string | null;
    requires: string[];
    valid: boolean;
    error: string | null;
    warnings: string[];
    /** The absolute path of the source file. null for a built-in layout. */
    path: string | null;
    errorFile: string | null;
}

/** A size of a child node (contract 7.2). */
export type LayoutSize = { px: number } | { weight: number };

/** The common fields of a node that is a child (contract 7.2). */
export interface LayoutCommon {
    size?: LayoutSize;
    min?: number;
    max?: number;
}

export interface LayoutSplit extends LayoutCommon {
    type: "row" | "column";
    children: LayoutNode[];
}

export interface LayoutStack extends LayoutCommon {
    type: "stack";
    children: LayoutLeaf[];
    active?: number;
    collapsed?: boolean;
}

export interface LayoutPanel extends LayoutCommon {
    type: "panel";
    /** A full panel id, for example "builtin/agents". */
    panel: string;
    props?: Record<string, unknown>;
    id?: string;
}

export interface LayoutTerminal extends LayoutCommon {
    core: "terminal";
}

export type LayoutLeaf = LayoutPanel | LayoutTerminal;
export type LayoutNode = LayoutSplit | LayoutStack | LayoutLeaf;

/** The layout file of contract 7. The app keeps a field that it does not know. */
export interface LayoutFile {
    layout: 1;
    name: string;
    title?: string;
    theme?: string;
    requires?: string[];
    root: LayoutNode;
    [field: string]: unknown;
}

export interface ModsChangedItem {
    kind: "mod" | "layout" | "theme" | "user_css";
    /** The mod id, the layout or theme name, or "user.css". */
    id: string;
    change: "added" | "changed" | "removed";
    /** true: a command of the app made this change. */
    byApp: boolean;
    capabilitiesChanged?: boolean;
    sourceChanged?: boolean;
    /** false also for change "removed". */
    valid: boolean;
    error?: string;
}

/** Payload of the event `mods-changed`. */
export interface ModsChangedPayload {
    items: ModsChangedItem[];
}
