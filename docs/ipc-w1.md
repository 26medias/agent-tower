# W1 contract: the question queue, the CLI and the model, the Floor Manager, the loop notice

This file is the IPC contract of V1-W1 (`docs/plan-v1.md` section 8.1, task W1.1). It adds to `docs/ipc-m1.md`, `docs/ipc-m3.md` and `docs/ipc-final.md`. The conventions of those files stay: Tauri commands (`invoke`), snake_case command names, JSON with camelCase field and argument names, and a failed command returns a string that a person can read. The error text starts with a fixed code and a colon (as `NO_FLOOR:`).

Sources: the W spec (`docs/spec-projects-delivery.md`, A.4, A.5, A.8, C.2 to C.6) and the W note (`docs/design/operator-dialog-projects.md`, sections 1 to 4).

Status: the contract of W1.1. The UI side (`ui/src/lib/types.ts`, `ipc.ts`, the mock) has all of it. The shell has the new fields of the views, with fixed empty values until the core task that makes each one (column "Built in"). A new command lands in `src-tauri` with its core task, and that task adds it to `src-tauri/tests/ipc.rs`.

## 1. New fields

```ts
interface SessionView {                  // docs/ipc-m1.md, with six new fields
    // ... the fields of M1 ...
    cli?: CliKind | null;                // the CLI that the app started (W spec C.4). null: not stored (a row before W1.5)
    model?: string | null;               // the model that the app gave to the CLI. null: the default of the CLI
    effort?: string | null;              // the effort that the app gave. null: the default
    reportedModel?: string | null;       // the model that the CLI reported in a hook event (Claude SessionStart, Codex each event). null: none yet
    accountTools?: boolean | null;       // the value of the setting at the start of this session (C.6). null: not known (OpenCode)
    messageInInputBox?: boolean;         // a paste that the prompt gate stopped is in the input box, not sent (A.5 step 5)
}

interface Employee {                     // docs/ipc-m1.md, with two new fields
    // ... the fields of M1 and T-90 (codeMode) ...
    accountTools?: boolean;              // the online tools of the account (C.6). Missing in the file: false. OpenCode: saved as false
    staff?: boolean;                     // a staff employee, for example the Efficiency Officer (C.5). Missing: false
}
```

The new fields are optional in TypeScript so that older test data stays valid. The app always sends them. A missing value reads as `null` (session fields) or `false`.

`org_chart` (the MCP tool of the agents, not an IPC command) gets the same session fields for each row, in the snake case of its other keys: `cli`, `model`, `effort`, `reported_model`, `account_tools` (W spec C.4). With a live session they are the values of its start; with no live session they come from the employee file (the floor defaults of `floor.toml` are not applied there), and `reported_model` is `null`.

| Field | Built in |
|---|---|
| `SessionView.cli`, `model`, `effort`, `reportedModel`; the `org_chart` fields | W1.5 |
| `SessionView.accountTools`, `Employee.accountTools` | W1.4 |
| `SessionView.messageInInputBox` | W1.11 (the flag of W1.9) |
| `Employee.staff` | W1.14 |

## 2. The question queue (W spec C.3, W note 1)

```ts
type QuestionState = "open" | "discussing" | "answered" | "closed" | "withdrawn";

interface OperatorQuestion {
    id: number;                  // unique in the floor database
    path: string;                // the floor
    slug: string;                // the employee that asks
    name: string;                // its name and role, for the dialog
    role: string;
    subject: string;             // 1 to 80 characters, one line
    context: string;             // 0 to 2,000 characters
    choices: string[];           // 0 to 6, each 1 to 80 characters
    allowText: boolean;          // true when there is no choice
    taskId: number | null;
    askedAt: number;             // Unix milliseconds
    state: QuestionState;
    answer: string | null;       // the text that went to the agent, for "answered"
    answeredAt: number | null;
}
```

| Command | Arguments | Result | Notes |
|---|---|---|---|
| `questions_list` | `path` | `OperatorQuestion[]` | The questions in the state `open` or `discussing`, oldest first |
| `question_answer` | `path`, `id`, `choice` (string or null), `text` (string or null) | `OperatorQuestion` | The state becomes `answered`. The agent gets the operator message `Answer to your question "<subject>": <choice>. <text>` (a missing part is left out). `choice` must be one of `choices`; with no choice, `text` must have 1 to 2,000 characters. Errors: `NOT_FOUND:`, `NOT_OPEN:` (the state is not `open` or `discussing`), `BAD_ARGS:` |
| `question_close` | `path`, `id` | `OperatorQuestion` | The state becomes `closed`. The agent gets `The operator closed your question "<subject>" with no answer.` Errors: `NOT_FOUND:`, `NOT_OPEN:` |
| `question_talk` | `path`, `id` | `OperatorQuestion` | "Talk about it". The app sends `Let's talk about "<subject>". Explain it to me.` as operator input by the delivery of Part A, and the state becomes `discussing`. Errors: `NOT_FOUND:`, `NOT_OPEN:` |

| Event | Payload | When |
|---|---|---|
| `questions-changed` | `{ path: string }` | A question of the floor was added, changed, answered, closed or withdrawn. The UI reads `questions_list` again |

A CLI permission prompt (a session in `question`) is an item of the same queue in the UI (G6). It is not in `questions_list`: the UI makes it from `SessionView.status`, and it only opens the terminal.

`FloorView.requests`, the event `operator-request` and the command `operator_request_clear` (`docs/ipc-final.md`) are made from the open questions of the store since W1.6 (see the note in `docs/ipc-final.md`). Since W1.7 the UI reads the queue with `questions_list` and `questions-changed`, and shows it in the question dialog. The UI uses `operator-request` only for the row of "Team activity", and it does not use `FloorView.requests` or `operator_request_clear`. A later task removes them from the shell and the core.

Since W1.12 (proof Q-1), `question_talk` sends its text as a message from the operator by the delivery of Part A: a paste in `idle` and `done` and in `working` for Codex; the hook path for a working Claude at its next tool call; it waits in `question`, `starting` and with a draft. With no live session the app starts the employee, as for an answer. When the text waits, the UI shows the toast "Your message to <name>: <wait text>" (W note 1.2 and 1.3; `talkWaitText` in `ui/src/lib/messages.ts`).

An answer, a close and a talk reach the agent as a message with the header `[message from the operator]`. The body has `> ` before each line, as in every message. The last line tells the agent not to answer with `send` and to call `ask_operator` if it needs more. An employee with no live session is started for it; the start is not counted.

Built in: W1.6 (the store, the commands in `src-tauri`), W1.7 (the dialog), W1.12 (`question_talk`).

## 3. The CLI of the Floor Manager (W spec C.2, W note 3)

| Command | Arguments | Result | Notes |
|---|---|---|---|
| `floor_manager_cli_get` | `path` | `CliKind` or null | The CLI that the operator picked for this floor (`programs.toml`, one key for each floor path). null: not picked yet; the UI shows the picker |
| `floor_manager_cli_set` | `path`, `cli` | `CliKind` | Stores the choice. It applies at the next start of the Floor Manager. Errors: `NO_FLOOR:`, `BAD_ARGS:` (not `claude`, `codex` or `opencode`) |
| `floor_manager_start` | `path`, `rows`, `cols` | `SessionView` | Starts the Floor Manager (slug `floor-manager`) with the picked CLI, in its `bwrap` view when `bwrap` works. It resumes its last session when that session had a turn and has the same CLI; else it starts fresh. Errors: `NO_FLOOR:`, `REFUSED:` (no CLI picked), "already has a live session" |

The session of the Floor Manager is in `FloorView.sessions` with the slug `floor-manager`, as the setup session (`canResume` is true after a turn). It is not in `FloorView.employees`. The events of its session are the events of each session (`session-changed`). The picker of the UI uses `codex_sandbox_probe` (`docs/ipc-final.md`) to know if the view works: with `works`, each CLI starts in the view; with `fails` or `missing`, the Floor Manager starts with no view.

Built in: W1.15.

## 4. The notice `loop_suspected` (W spec A.8)

A new kind of the event `notice` (`docs/ipc-final.md`), with the same payload as `exchange_stopped`: `{ path, kind: "loop_suspected", text, slug }`. `slug` is the employee that sent the message over the limit. One notice for each pair and hour. The UI shows a toast that stays, with "Open" for the tab of `slug`, and one row in "Team activity".

Since W1.11 the app sends `loop_suspected` in place of the kind `exchange_stopped` of T-28, and the UI treats the two kinds the same. The text and the check task: `docs/ipc-final.md`, "The notice `loop_suspected`".

Built in: W1.11.

## 5. The proposals of the Floor Manager (W spec C.2, W note 3, test R-6)

The Floor Manager cannot apply a raise: a policy with fewer prompts, or `accountTools` from false to true. It also cannot apply a change of the manager or of the role text of an employee that exists (T-123). The app keeps the old value in the employee file and stores a proposal. The operator accepts or refuses it in the employee form. A lower policy or `accountTools` false applies at once and makes no proposal. A new employee gets its manager and its role text at once. The proposals are in memory only: a restart of the app drops them, and the employee keeps its old values. The Floor Manager cannot change or remove `ceo` and `pm` (the tools refuse); the operator changes these two in the employee form.

```ts
interface FloorView {                    // docs/ipc-m1.md, with one new field
    // ... the fields of M1 to W1 ...
    proposals?: Proposal[];              // the changes that wait for the operator, one for each employee at most
}

interface Proposal {
    slug: string;                        // the employee
    permission?: { from: PermissionPolicy; to: PermissionPolicy } | null;  // a policy raise. null: none
    accountTools: boolean;               // true: accountTools from false to true
    manager?: { from: string | null; to: string | null } | null;  // a new manager (slugs; null: no manager). null: no change. Since T-123
    roleText?: string | null;            // the new role text. null: no change. Since T-123
    at: number;                          // Unix ms of the last change
}
```

| Command | Arguments | Result | Notes |
|---|---|---|---|
| `proposal_accept` | `path`, `slug` | `FloorView` | Writes the proposed values into the employee file, then removes the proposal. It applies at the next start of the employee. Errors: `NO_FLOOR:`, `REFUSED:` (no proposal for that employee; the proposed manager is not in the team any more) |
| `proposal_refuse` | `path`, `slug` | `FloorView` | Removes the proposal. The employee file does not change. Errors: `NO_FLOOR:`, `REFUSED:` |

A change of the proposals sends the event `floor-changed`.

The MCP tools of the scope "floor" (not IPC commands): `floor_get`, `floor_configure`, `project_list`, `employee_list`, `employee_define`, `employee_remove`, `floor_look`, `floor_logo_set`, `floor_look_set`. The token of an employee does not list and cannot call the first six; the token of the Floor Manager cannot call the other tools (W spec C.2, test R-3). Before Part B, the argument `project` has one value, `main`.

Built in: W1.13. The toast "The Floor Manager proposes: ..." with `Review` (W note 3) comes with the start of the Floor Manager (W1.15).
