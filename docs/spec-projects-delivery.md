# Agent Tower — spec: delivery during a turn, and projects in a floor (V1.0)

Status: draft for its own gate (2026-11-24). Author: the tech lead. Task T-31.
Input: the issue list of the operator, word for word in task T-25; the efficiency check `.swarm/reports/T-27.md` (findings F5, F6).
The main spec is `docs/spec.md`. This file adds to it. A rule of `docs/spec.md` that this file does not name stays as it is.
The mods spec (`docs/spec.md` section 11 and `docs/ipc-mods.md`, task T-18) is not changed by this file. Its effect on that spec is in section 7.

Labels: VERIFIED = read in the code (branch `main`, commit `694a414`). PROBED = a test ran on this machine; the commands are in `.swarm/reports/T-31.md`. Documented = an official doc says it; not run here. NOT TRACED = not checked; nothing is built on it.

Each decision is **DECISION (default, operator can change at the gate)**, unless the text says that it is a decision of the operator.

What goes through the gate (the full Anvil): Part A (delivery during a turn) and Part B (projects). Part C is on the light path: no gate of the full Anvil. No build of Part A, B or C starts until the operator says so (the operator: "specs only"). The only build now is the V0 defect fix of task T-28; A.6 says which of its rules it builds now.

---

## Part A. Delivery during a turn, and the message limit

### A.1 The request

"Messages sent to agents are queued and delivered only when that agent is idle, but that is problematic, because some messages are needed while they're still working. Send the messages, the CLIs will queue them up for delivery themselves." (T-25)

### A.2 Today (VERIFIED)

- A message for a `working` employee waits until its turn ends. Then the Stop hook gives it in a `block` answer (`deliver_at_stop`, `crates/core/src/app/bus.rs:1652-1662`), or the paste gives it at `idle` (`deliver_pending`, `bus.rs:1594-1650`, called at `bus.rs:1851-1853`). A long turn holds the message for its full length.
- The hook program asks the app for an answer only for `Stop` (`crates/hook/src/main.rs:11`, `:78`). The receiver can answer any line that asks for it (`crates/core/src/hookrx.rs:9`, `:151-167`).
- OpenCode has no command hooks. The plugin of the app turns its events into hook payloads, and gives a message at the end of a turn with `client.session.promptAsync` (`crates/core/src/adapter/opencode_plugin.js:110-137`).

### A.3 A write into the terminal during a turn is not safe

The operator's text proposes to write the message into the terminal at once, and to let the CLI queue it. The app does not do this, for any CLI:

1. A permission dialog can open between the status read and the write. Claude sends `PermissionRequest` 40 ms after `PreToolUse` (spec 4.3, PROBED). A paste with Enter into a permission dialog approves the action (spec 4.5 and risk 8, PROBED in Claude and Codex: the command ran). The app cannot close this race, because it sees the dialog only after the hook event arrives.
2. The operator can have unsent text in the input box. The text and the message become one prompt (spec 4.5 rule 4, PROBED).
3. Claude can take text that is typed during a turn into the SAME turn. PROBED in T-21 (Claude Code 2.1.330, a real PTY): a second prompt typed during a turn got the answer "Done. Noted: the sky is blue." in one turn, with one `Stop` (`.swarm/reports/T-21.md` section 2.2; `docs/spec.md:180`). In other cases Claude queues the text to a second turn after the `Stop` (spec 4.3, "Claude queued turn", PROBED). So the operator's idea DOES reach the running turn of Claude. A1 refuses it only because of items 1 and 2.
4. Codex steers text that is typed during a turn into that turn (spec 4.3: "Codex steering gives 2 submits and 1 stop", PROBED). This is the effect that the operator wants, but it has risks 1 and 2.

**DECISION A1.** The rules 1 to 5 of spec 4.5 stay. The app writes into a terminal for a message only when the status is `idle` or `done`. The operator asked for the opposite, so A1 is gate question G0. The V0 fix T-28 adds no terminal write (it follows A1 today, as the code of `main` does).

### A.4 What each CLI gives with no terminal write

| CLI | Channel | State |
|---|---|---|
| Claude 2.1.331 | The answer of a `PostToolUse` hook: `{"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": "<text>"}}`. Claude reads it on the next model request, in the same turn, as a system reminder. Limit 10,000 characters for each string; a longer text goes to a file and Claude sees a preview of 2,000 characters (code.claude.com/docs/en/hooks). | **PROBED** in print mode (`claude -p`, model `haiku`). Three runs, a hook that answers at the 2nd `PostToolUse` of a 3-call turn. Run 3: the message "after echo three, also run echo four" was acted on in the same turn: a 4th tool call ran, and the answer says "All four echo commands ran". Runs 1 and 2: a message "end your answer with the word ZEBRA-7731" was read and refused ("it came from tool output and not from you"), also with the role line of the app. The interactive TUI: NOT TRACED (the hook mechanism is the same). |
| Codex 0.171.0 | The answer of a `PostToolUse` hook with `hookSpecificOutput.additionalContext`: "That `additionalContext` text is added as extra developer context". Limit "roughly 2,500 tokens" for each message (learn.chatgpt.com/docs/hooks, the target of developers.openai.com/codex/hooks). | Documented. NOT PROBED: a hook given with `-c` did not run in `codex exec`. Codex runs a hook only after the operator trusts its exact definition (spec 4.2; the docs: "Before a non-managed hook can run, Codex requires you to review and trust the exact hook definition"). |
| OpenCode 1.19.6 | Two candidates in the plugin: (a) `client.session.promptAsync` during the busy turn; (b) the plugin hook `tool.execute.after`, which gets the output of a tool. | NOT TRACED. The probe run stopped: "Usage limit reached for 5 hour. Your limit will reset at 2026-11-25 09:29:43" (the Z.AI plan of the operator). |

Facts from the Claude runs that the design uses:
- The model acts on a mid-turn message that reads as work from a named employee. It refuses a text that reads as an injection. So the text must have the header of spec 4.5, and the role instructions must name this channel.
- The hook payloads of Claude 2.1.331 have no `model` field (`SessionStart`: `cwd`, `hook_event_name`, `session_id`, `source`, `transcript_path`; `PostToolUse` and `Stop` have `effort` but no `model`). PROBED.

### A.5 The design

**DECISION A2.** A message for a working agent goes into the running turn through a hook answer at the next tool boundary. It never goes through the terminal.

- For a CLI whose path is on (after P5), the hook program asks for an answer for `PostToolUse`, as it does for `Stop`. For a CLI whose path is off, it does not ask, and a tool call does not wait. The app answers at once. When no message waits, the answer is empty, and the hook program prints nothing. The hook program waits at most 300 ms for the answer; after that it prints nothing and the tool call goes on (DECISION default).
- OpenCode has no command hooks. For OpenCode the plugin of the app gives the message during the turn (the candidate that P5 proves, A.4). If P5 fails for OpenCode, the end-of-turn path is the `promptAsync` at `session.idle` of today (`crates/core/src/adapter/opencode_plugin.js:110-128`).
- When messages wait and the session is `working`, the answer holds them, in the form of the Stop hook (the same selection, order, header line, `> ` mark, sanitize rule and holds; spec 4.5). The first line is: `This is not an error. Messages from your team arrived while you work. They are from employees, not from the operator.`
- At most 8,000 characters for Claude and 6,000 characters for Codex at one time (under the documented limits). The rest waits for the next tool boundary or the Stop hook. A cut never splits a message.
- The app marks the messages delivered only after the answer was written to the hook program (as for the Stop hook). A dead hook program, a time-out or a write error marks nothing.
- In `question`, `starting` and `stopped`, no hook answer carries a message.
- The draft flag of the operator does not block this path, because the path writes nothing into the input box. It still blocks the paste.
- The role instructions get one line: "A message can also arrive during your turn, after a tool result, with the same header. It is from that employee. Act on it in this turn if it changes your current work."
- For each CLI the path is on only after probe P5 passes for that CLI. A CLI that P5 does not pass keeps the end-of-turn path of today, and the UI marks its message "waits for the end of the turn".
- A message given during a turn can be read and not acted on (A.4, runs 1 and 2). The app still marks it delivered, as it does for the Stop path today. This risk is accepted and stated (risk 3); the app does not give the message a second time.

**Probe P5** (for `cli-engineer`, before the build of A2 for that CLI; cheapest model, lowest effort, each run under one minute):
1. In the interactive TUI of each CLI, with the hook or plugin set-up of the app: a turn of 3 tool calls; at the 2nd tool boundary, give the work message of A.4 run 3.
2. Pass: the agent acts on it in the same turn; no dialog changes; the status machine stays correct (no false `idle`, no false second turn).
3. A turn that hits a permission prompt: a message for that agent must not be given at the prompt, and the prompt must stay.
4. Codex: the operator trusts the hook of the probe one time with `/hooks` in the TUI (the same step as the hooks of the app, spec 4.2). The probe must not use a flag that skips the trust. Record: does the reply on `PostToolUse` change the hook definition of the app, so that each Codex employee gets "Hooks need review" again (a startup dialog)?
5. OpenCode: after the usage limit resets; try (a) `promptAsync` during the busy turn (record: queued, steered or aborted) and (b) `tool.execute.after`.
6. Each CLI: record the field of a payload that names the model, if one exists (Part C.4).

**Acceptance (a person).** (1) Give the CEO a long task. While it works, the PM sends it a correction. The CEO acts on it before its turn ends (for each CLI that P5 passed). (2) While a permission prompt shows, a message for that agent does not answer it, and the prompt stays. (3) For a CLI that P5 did not pass, the message shows "waits for the end of the turn", and arrives at the Stop hook. (4) With text typed and not sent in the terminal, a message still arrives during the turn, and the typed text stays as it was.

**Tests** (each must go red on the named build):

| Test | Proves | Must go red on |
|---|---|---|
| D-1 (Rust) | With a message waiting and a `working` session, the `PostToolUse` answer holds the message, and the message is marked delivered after the write | A build that answers nothing |
| D-2 (Rust) | The `PostToolUse` answer is computed after each earlier hook event of the session is applied; in `question` no answer and no paste carries a message | An answer computed from a status that is late (the race of T-10) |
| D-3 (Rust) | The size cut keeps the order and never splits a message | A cut in the middle of a message |
| D-4 (Rust) | A failed write to the hook program marks nothing delivered | A mark before the write |
| D-5 (Rust) | The draft flag blocks the paste, and does not block the hook answer | A hook path that checks the draft flag; a paste that ignores it |
| D-6 (app, real CLI, cheapest model) | P5 as a test that the operator runs after each CLI update (spec risk 2) | — (a hand test) |
| D-7 (Rust) | For a CLI whose path is off, the hook program asks no reply on `PostToolUse` and no message goes during a turn; a reply that comes after 300 ms is ignored | A2 on for each CLI; a hook program with no time-out |

### A.6 The message limit (T-25, "the app blocks & deletes messages")

**Today (VERIFIED).** At the 9th plain message of a pair in 5 minutes, `send` is refused before the message is stored (`bus.rs:1261-1265`, `:1286-1291`; `EXCHANGE_LIMIT` 8 and `EXCHANGE_WINDOW` 5 minutes at `bus.rs:94-98`). At 30 messages from one employee to one other in one hour, `send` is refused too (`LOOP_LIMIT`, `bus.rs:86`, `:1280-1285`). The text of a refused message exists only in the tool answer. An agent that ends its turn loses it.

**DECISION A3.** A limit never refuses a message. The message is stored, and it is "limited": it waits. (The word "held" has another meaning in the code: the first message of a starting session, `crates/core/src/app/bus.rs:33-42`, `struct Held` at `:251`.)

Two steps, agreed with the project manager (2026-11-24):
- **V0, now (task T-28, the defect fix, T-25 item 2).** Each limited message gets a send time (`messages.send_at`, schema 4 -> 5 of T-28). Both limits release by time: a sweep of the app (`release_held` of T-28) gives out each message whose time came, by the normal paths, also after a restart. The operator sees the "msg" mark and one notice for each pair and window. Nothing is lost.
- **V1-M0a.** One column more, `messages.limited_by` (NULL, `exchange`, `loop`).
    - `EXCHANGE_LIMIT` (8 in 5 minutes, both directions) keeps the release by time. A fast exchange slows down; it does not stop.
    - `LOOP_LIMIT` (30 in one hour, one direction) is the sign of a loop. Its messages get `limited_by = loop` and no send time: they wait for the operator. The UI shows the count with "Release" and "Drop". "Release" clears `limited_by`; the sweep then gives the messages. "Drop" marks them dropped; the text stays in the database. Reason: a release by time keeps a loop going, only slower.
- The tool answer is not an error: `Stored. The app limits it: you and <Name> exchanged <n> messages in <m> minutes. It goes out when <the window has room | the operator releases it>. Do not send it again.`
- Task assignment and task status messages are never limited (a limited assignment is the "unassigned tasks" of T-25 item 2). The messages of the operator are never counted (as today).
- `employee_remove` of an employee with waiting or limited messages is refused, and the answer lists them. A limited message of an archived project waits; an archive needs no live session (B.4), so the message goes out at the next start in that project.

**Tests.** M-1: the 9th message of a pair is stored limited, and the tool answer is not an error; red on the refusal of today. M-2: a limited message of a quiet pair (no newer message) goes out after the window passes; red on a build whose only release trigger is the next `send`. M-5: a restart with a limited message: it goes out after the window; red on a release state in memory only. M-6: a task assignment over the limit is never limited; red on a limited assignment. M-7: `employee_remove` with waiting or limited messages is refused and lists them; red on a removal that leaves them. M-3: a `LOOP_LIMIT` hold is not released by time; red on an auto-release. M-4: one notice for each pair and hour; red on one notice for each message.

---

## Part B. Projects in a floor

### B.1 The request

"Each floor would have tabs, each tab represents a separate sub-project within that repo. A new floor starts with the init agent only, which setups the project & hierarchy & the project in general. Then the user can click "New project" and that creates a duplicate of the floor, with all its agents. The subproject's files (tasks, reports, etc) would be in .swarm/projects/{project_slug}/*" (T-25)

### B.2 Today (VERIFIED)

- One floor has one database, `.swarm/state/floor.db` (`crates/core/src/store.rs:1337`, `:1361`), with all sessions, status events, messages, tasks, task events and resume marks (schema at `store.rs:290-370`).
- The reports are in `.swarm/reports/`, and the folders are made at `store.rs:1537-1543`.
- The task worktrees are in `.swarm/worktrees/<task-id>/` (spec 4.8).
- The identity of an MCP token is the floor, the slug and the session (`crates/core/src/app/bus.rs:171-175`). So one employee has one live session in a floor.
- A task ID is a counter: `tasks.id INTEGER PRIMARY KEY AUTOINCREMENT` (`store.rs`, migration 2 -> 3). Decision O8 of `docs/spec.md` says that task IDs are "time-based and random (ULID)". The text does not match the code. This file follows the code.

### B.3 One team, or a copy for each project

| Option | A project has | For | Against |
|---|---|---|---|
| A. Shared team | Its own sessions, tasks, messages, reports, worktrees and questions. The team (`floor.toml`, `employees/`, `assets/`) stays at the floor. | One team to edit. "New project" copies no file. On the screen it is "the floor with all its agents", with fresh sessions. | A change of the team applies to all projects. |
| B. Copied team | "New project" copies the employee files into the project. | Each project can change its team. | Two copies of each role text drift apart. The Floor Manager edits N copies. |

**DECISION B1: option A.** A project is a unit of work, not a second company. Ines (product designer) has the same default in her note (task T-19). Gate question G1: does the operator want option B?

### B.4 Data model

```
{CWD}/.swarm/
    floor.toml  employees/  assets/  .gitignore            the floor (as today)
    projects/
        <slug>/
            project.toml        slug, name, created_at, state (shareable)
            reports/            the reports of the tasks of this project
            state/
                project.db      sessions, status_events, messages, tasks, task_events,
                                resume_marks, operator questions (Part C.3)
                logs/
            worktrees/          the git worktrees of the tasks of this project
```

- `slug`: `[a-z0-9][a-z0-9-]{0,39}`. `name`: 1 to 40 characters. `state`: `active` or `archived`.
- The first project of each floor has the slug `main` and the name of the floor.
- No delete in V1.0. "Archive" needs all sessions of the project stopped; the files stay; the tab goes away. "Restore" brings it back. The last active project of a floor cannot be archived. (Agreed with Ines, T-19.)
- A session belongs to (floor, project, employee). One employee can have one live session in EACH project. The key of a live session in the registry becomes (floor, project, slug).
- A task ID is a counter for each project. `T-12` can exist in two projects. Outside the tab of its project, the UI shows the project name with the ID.
- A task branch is `task/<project-slug>/T-<id>-<title-slug>`. The app never makes a branch with the bare name `task/<project-slug>`, so the two forms do not collide in git.
- The `.gitignore` of `.swarm/` adds `projects/*/state/` and `projects/*/worktrees/`, and `projects/*/reports/` by default (as `reports/` today).
- The app keeps the active project of each floor across a restart, in the config file of the app (`programs.toml` in `~/.config/dev.agenttower.app/`, the file of `crates/core/src/app/mod.rs:686`), with one key for each floor path, as the floor rules `[floor_permissions]` (spec 4.7).

### B.5 "New project" and a new floor

- "New project": the operator gives a name. The app makes the slug, the folder and `project.toml`. It starts no session (each start costs tokens; spec 4.9). The new tab shows the team, all employees `stopped`, and no task.
- A start in a project is a fresh CLI session, or a resume of a session of the SAME project. It is never a resume of a session of another project. The CLI session IDs are in the database of each project, so this follows from the layout.
- A new floor: the app makes the floor and the project `main`. The only session is the setup agent (spec 4.0.1). The setup makes the team. After the setup, the Floor Manager (Part C.2) takes the place of the setup agent.

### B.6 Effect on the MCP tools

- The token identity gets the project: (floor, project, slug, session). No tool argument can name another project, in the same way as no argument can name another floor today (`crates/core/src/app/mcp.rs:32-36`).
- `task_create`, `task_assign`, `task_update`, `task_get`, `task_list`, `task_comment`, `task_diff`, `task_merge`: the project of the caller only.
- `send`, `inbox`, `wait`: the project of the caller only. `send(to)` goes to the session of `to` in the project of the caller. If `to` has no session there, the message waits there, as for a stopped employee today.
- `employee_start`: starts the employee in the project of the caller.
- `org_chart`: the team of the floor, with the status of each employee in the project of the caller.
- `ask_operator`: the question belongs to the project of the caller (Part C.3).
- `floor_look`, `floor_logo_set`, `floor_look_set`: the floor (no project).
- The role instructions name the reports folder of the project (`.swarm/projects/<slug>/reports/`) in place of `.swarm/reports/` (spec 4.10).

### B.7 Effect on the worktrees

- A new task worktree is in `.swarm/projects/<slug>/worktrees/T-<id>/`, on the branch of B.4.
- The rules of spec 4.8 (commit at `review`, merge, discard, the git safety rules) do not change.
- The merge of spec 4.8 step (b) needs the main checkout on the base branch of the task. Two projects share one main checkout. So a merge in project A and a merge in project B take the same git lock of the floor (today `floor.git`, `crates/core/src/app/tasks.rs:579`), one after the other.
- Two projects can change the same file in two task branches. The second merge gets a conflict, and the rule of spec 4.8 (status `blocked`, the files listed) applies. This is the normal git case. The app does not try to prevent it.

### B.8 Migration of an existing floor

It runs only at the FIRST open of a floor in an app run: in `floor_handle`, before `repair_orphans` (`crates/core/src/app/mod.rs:1040-1054`). The app is single-instance (`src-tauri/src/lib.rs:172`), so no session of the floor runs at that time. Each other open of the store (`reload`, `mod.rs:648-652`, after a change of `floor.toml`; `floor_open`, `mod.rs:794-810`) does not migrate: there a floor with `.swarm/state/floor.db` and no `.swarm/projects/` is an error.

The database is SQLite in WAL mode (`crates/core/src/store.rs:415`). A committed transaction can still be in `floor.db-wal`.

0. Open `.swarm/state/floor.db`, run `PRAGMA wal_checkpoint(TRUNCATE)`, and close it. Then `floor.db-wal` is empty.
1. Make the backup with `VACUUM INTO '.swarm/state/floor.db.before-projects'` (one file with each committed transaction; the app never deletes it).
2. Make `.swarm/projects/main/project.toml` with the name of the floor.
3. Move `.swarm/state/floor.db` to `.swarm/projects/main/state/project.db` (and `floor.db-wal`, `floor.db-shm` if they still exist), and `.swarm/state/logs/` to `.swarm/projects/main/state/logs/`.
4. Move each file of `.swarm/reports/` to `.swarm/projects/main/reports/`. In the database, in one transaction, change each `tasks.report` that starts with `.swarm/reports/` to the new folder.
5. Do not move a worktree. Each task keeps its `worktree` and `branch` values (for example `.swarm/worktrees/T-12` and `task/T-12-...`). So git and the merge work as before. New tasks use the new form.
6. Add the new lines to `.swarm/.gitignore`.
7. Write the new version number in `floor.toml` LAST. It is the mark that the migration is complete.

Each step checks first if it is done. So a migration that stopped (a crash, a full disk) continues at the next open. A `floor.toml` with the new version and no `projects/` folder is an error, and the error text names the backup file. A project folder with no `state/project.db` (a clone or a second machine: `project.toml` is shareable, `state/` is not) gets a new empty database.

The work that runs at the migration:
- The migration does not rewrite the employee files. Their role texts can name `.swarm/reports/`. The Floor Manager or the operator updates them.
- An agent that resumes has old task messages in its context with `.swarm/reports/T-<n>.md`. So, for the project `main`, `task_update(report=".swarm/reports/<file>")` is accepted when the file is now in `.swarm/projects/main/reports/`, and the app stores the new path. Any other refused report path gets a text that names the reports folder of the project. The migration is one way: the app does not write the old layout again.

### B.9 Acceptance (a person)

1. Open the floor of today. One tab "main" shows, with all the tasks, the reports and the list "Resume the last team" of before.
2. Click "New project" and type "Login page". A tab "Login page" shows, with the same team, all `stopped`, and no task.
3. Start the CEO in "Login page" and give it a request. The CEO starts a fresh session (it knows nothing of "main"). It makes tasks there. They do not show in "main".
4. The reports of "Login page" are in `.swarm/projects/login-page/reports/`.
5. The CEO of "main" and the CEO of "Login page" run at the same time in two tabs. A message of the PM of "Login page" goes to the CEO of "Login page" only.
6. Archive "Login page" with a session live: the app refuses and says why. Stop the session, archive it: the tab goes. Restore it: the tasks are there.
7. Close and open the app. The active project of each floor is the one of before.

### B.10 Tests

| Test | Proves | Must go red on |
|---|---|---|
| J-1 (Rust) | The migration on a copy of a real `.swarm/` (fixture: 3 tasks with reports, one with a worktree, and one committed task that is only in `floor.db-wal`): the files are at the new paths; each `tasks.report` points to a file that exists; the worktree path of the task is the same; the task of the `-wal` file is in the new database and in the backup | A migration that moves the worktree folder, that does not rewrite `tasks.report`, or that moves `floor.db` alone |
| J-8 (Rust) | A `reload` of a floor with the old layout gives an error and does not migrate; `task_update` with an old `.swarm/reports/` path of `main` stores the new path | A migration in `FloorStore::open`; a refusal of the old report path |
| J-2 (Rust) | A migration that stops after each step N (1 to 6) and runs again gives the same result as one run | A migration that writes the version before the moves |
| J-3 (Rust) | A token of project A cannot read or change a task of project B; `send` from A never reaches the session of the same employee in B | A tool that takes the project from an argument |
| J-4 (Rust) | Two live sessions of one employee in two projects: each has its own token, status and messages | A registry keyed by (floor, slug) |
| J-5 (Rust) | A start in a new project gives a CLI command with no resume flag, also when the employee has a stored CLI session in another project | A start that reuses the CLI session of another project |
| J-6 (Rust) | Two merges of two projects at the same time, with a test hook that holds the git lock: the second one waits | Two merges with no lock |
| J-7 (mock e2e) | Steps 1, 2, 4, 6 and 7 of B.9 on the mock page | A new project that copies the tasks of `main` |

---

## Part C. Decisions for the light path

These decisions are on the light path: no gate of the full Anvil. No build of them starts until the operator says so. A gate finding can still change them.

### C.1 A task with no worktree (T-25 item 4)

**Today (VERIFIED).** The app makes a worktree for each task that it gives to an employee with the policy `edit_in_worktree` in a git floor (`crates/core/src/app/tasks.rs:570-600`). The column `tasks.worktree` can be NULL (`store.rs`, migration 3 -> 4), but NULL means only "no worktree now", for several reasons.

**DECISION C1.** The creator of the task decides, with three values. This changes the data model by one column: `tasks.worktree_mode` (`own`, `parent`, `none`).

| Value | Meaning | Default when |
|---|---|---|
| `own` | A new worktree and branch for this task (today). | A task with no parent |
| `parent` | The task uses the worktree and branch of its parent. It makes none. Its `review` commits on the branch of the parent. Its merge is the merge of the parent: `task_merge` of a `parent` task answers "merge the parent task T-<n>". | A task whose parent has a worktree |
| `none` | No worktree. The task message says: "This task changes no file of the project. Write only your report." | Never a default |

- `task_create` gets the argument `worktree`. The creator (an employee or the operator) sets it. The assignee cannot change it. The operator can change it in the UI while the task is `todo`.
- `none` is for research, a review, a plan or a question. An `edit_in_worktree` employee that edits a project file in a `none` task gets the prompt of the main checkout (spec 4.7). The operator sees it. That is the control.
- The reason for the column: the app must know at `review` and at `task_merge` that a branch is shared. The `worktree` value alone cannot tell a shared worktree from an own one.
- A `none` task closes with `done` and no merge. This also removes the case of T-27 F4 (a task with a branch that only a merge can close) for review and research tasks.

**Tests.** W-13: a `none` task makes no worktree and goes to `done` with no merge; red on a `none` task that makes a worktree. W-10: `prepare_worktree` with `parent` returns the worktree of the parent and makes none; red on a worktree for each task. W-11: the `review` of a `parent` task commits on the parent branch; red on a new branch. W-12: `task_merge` of a `parent` task is refused with the text; red on a merge of the shared branch at the first sub-task.

### C.2 The Floor Manager: how "no project access" is enforced (T-25)

The request: "a Floor Manager, not part of the hierarchy, but can be open at any time, to update the floor design, add/remove/update employees, ... They do not touch or access the project. They only handle the floor itself."

**Options.**

| Option | Control | Proven |
|---|---|---|
| a. The role text only | The model obeys | No control |
| b. A start folder outside the project | The CLI starts in an empty folder | Weak: each CLI can read an absolute path |
| c. No built-in tool, MCP tools only | Claude `--tools=""`: the model has no Read, Edit, Bash. The app gives it only the MCP server of the app, with a token of the scope "floor" | PROBED for Claude (below) |

PROBED (Claude 2.1.331, `claude -p ... --model haiku --strict-mcp-config --tools=""`, asked to read `/home/julien/Projects/agent-tower/Cargo.toml` by its absolute path): one turn, no tool call ran, and the answer had a fake tool call as plain text only. The file was not read.

**DECISION C2: option c, and the Floor Manager runs on Claude only in V1.0.**
- Start: `--tools=""`, `--strict-mcp-config`, the MCP config of the app only, no `--add-dir`, start folder = an empty folder in the state folder of the app (`~/.config/dev.agenttower.app/floor-manager/<floor-id>/`).
- The MCP token of the Floor Manager has the scope "floor". With it, the app accepts only the floor tools: `floor_get`, `floor_configure`, `employee_list`, `employee_define`, `employee_remove`, `floor_look`, `floor_logo_set`, `floor_look_set` (the look tools exist today, `crates/core/src/app/bus.rs:1048-1064`; the others are the setup tools of spec 4.0.1, made general). The app refuses each `task_*`, `send`, `inbox`, `wait`, `org_chart`, `employee_start`, `ask_operator` for this scope.
- So the enforcement is in the app (the scope of the token) and in the CLI (no built-in tool). The role text is a third layer.
- Codex has no flag that removes its shell tool, and the sandbox of Codex can read each file (`:root` is `read`, spec 4.7). OpenCode: NOT TRACED. So a Floor Manager on Codex or OpenCode is not in V1.0.
- It is not an employee file and not in the hierarchy: no manager, no reports, not in `org_chart`. Slug `floor-manager` (reserved, as `setup`, `crates/core/src/app/mod.rs:111`). One session for the floor, not for each project. Only the operator talks to it. It can resume (the setup agent cannot today, `crates/core/src/app/live.rs:369`).
- A change of an employee applies at the next start of its sessions. `employee_remove` of an employee with a live session is refused, and the answer names the projects where the session is live.
- A raise of the permission policy of an employee (`read_only` to `edit_in_worktree`, or any policy to a policy with fewer prompts) needs the operator: the app stores the change as a proposal, and the operator accepts it in the UI. A lower policy applies with no question. Reason: spec D6, a mod or an agent must not open the permission policy. (Agreed with Ines, T-19.)

**Tests.** R-3: the token of scope "floor" is refused by `task_*`, `send`, `inbox`, `org_chart`; red on a build that does not check the scope of a token. R-4: `employee_remove` with a live session is refused; red on a removal that leaves a live session. R-6: a policy raise by the Floor Manager is stored as a proposal and not applied; red on a direct apply. R-7 (app, real Claude, cheapest model): the probe of C.2 as a test; red on a start command with no `--tools=""`.

### C.3 The operator question queue (T-25)

**Today (VERIFIED).** `ask_operator(text)` keeps one request for each employee, in memory, 500 characters at most (`crates/core/src/app/attention.rs:21-34`; "A new call replaces your old request", `bus.rs:1037-1046`). A restart loses it.

**DECISION C3** (names agreed with Ines, T-19 section 15):
- `ask_operator` keeps its name. New arguments: `subject` (1 to 80 characters, one line), `context` (0 to 2,000 characters: paragraphs and `code`), `choices` (0 to 6, each 1 to 80 characters), `allow_text` (true when there is no choice), `task` (optional). The old form with `text` only stays valid: `text` becomes the context, and its first 80 characters the subject.
- An employee can have 3 open questions. A 4th is refused with a clear tool error. A call with the subject of an open question of the same employee updates that question.
- The table `operator_questions` of the project database: `id`, `slug`, `subject`, `context`, `choices`, `allow_text`, `task_id`, `asked_at`, `state` (`open`, `discussing`, `answered`, `closed`, `withdrawn`), `answer`, `answered_at`. `closed` = the operator closed it with no answer. `withdrawn` = the agent closed it. A restart keeps them.
- The tool `withdraw_question(id)`: the agent closes its own question.
- An answer goes to the agent as an operator message: `Answer to your question "<subject>": <choice>. <text>`. "Close it" sends: `The operator closed your question "<subject>" with no answer.` Operator messages are never limited (A.6).
- "Talk about it": when the agent is `idle` or `done` and the draft flag is off, the app writes `Let's talk about "<subject>". Explain it to me.` and Enter into the terminal, as operator input, with the paste rules of spec 4.5. In each other state, the text goes as an operator message by the normal paths (during a turn: A2, or the end of the turn). The app never writes into a terminal in `question`. The state becomes `discussing`.
- A CLI permission prompt (status `question`) is an item of the same queue, with no answer field: it only opens its terminal and never answers (gate question G6). The UI takes its last lines from the xterm buffer of the session (the core has only raw PTY bytes).

**Tests.** Q-1: "Talk about it" writes into a terminal only in `idle` or `done` with the draft flag off, else it sends an operator message; red on a write in `working` or with a draft. Q-2: 3 open questions, a 4th refused; the open questions survive a restart of the core; red on questions in memory only (today, `attention.rs:21-34`). Q-3: an answer and a close are operator messages that no limit holds; red on a limited answer.

### C.4 The CLI and the model of each employee (T-25)

**Today (VERIFIED).** The employee file has `cli` (`claude`, `codex` or `opencode`), `model` (null = the default of the CLI) and `effort` (`ui/src/lib/types.ts:6`, `:16-26`). The table `sessions` has no CLI and no model (`store.rs`, migration 0 -> 1).

**DECISION C4.**
- At each start, the app stores in `sessions` what it gave to the CLI: `cli`, `model`, `effort` (new columns). `SessionView` and `org_chart` carry them.
- The UI shows the CLI and the model of the session (or of the employee file when no session exists), with "default" for a null model and the word "configured".
- The model that a live session really runs (after `/model` in the CLI) is not available for Claude: its hook payloads have no `model` field (PROBED, A.4). Codex and OpenCode: NOT TRACED (P5 step 6).
- A resume uses a stored CLI session only when its `cli` is the CLI of the employee now. This is the rule that task T-26 (item 3, the old session after a CLI change) needs.

**Tests.** C-1: a resume after the employee file changed from `claude` to `codex` starts a fresh Codex session; red on a resume of the Claude session. C-2: a start writes `cli`, `model`, `effort` in `sessions`; red on a start that writes none.

### C.5 The Efficiency Officer (T-25)

**DECISION C5** (from the efficiency check, `.swarm/reports/T-27.md`, section "The Efficiency Officer as a default employee"):
- A default employee of each new floor: slug `efficiency-officer`, role "Efficiency Officer", manager `ceo`, policy `read_only`, and the field `staff = true` in its employee file (the hierarchy draws it as staff; proposed by Ines). It can be removed; the setup agent always proposes it.
- Its role text takes the parts of `.swarm/employees/efficiency-lead.md` that T-27 names: checks on request only, the 8 waste signs, the "not waste" list, `Debt:` and `Later:` tasks, one message for each problem, the report format.
- The app gives it a check task (an agent cannot see time pass while all sessions are stopped, T-27 F1) when: a task has had no event for `stuck_hours` hours of floor activity (default 4); a message waits more than `waiting_minutes` minutes (default 20) while its target is idle or has no session; a task starts its 3rd repair round. At most one check task for each cause and task, and at most 6 a day for each project.
- The check with the CEO: one cheap check at each start or resume of the CEO session, and one at the end of each feature. No timer (T-27: a check that nobody needs costs tokens).
- The numbers are settings of `floor.toml`, `[efficiency]`. A value of 0 turns that trigger off.

**Tests.** E-1: each trigger makes one check task for each cause and task, and at most 6 a day for each project; red on a check task at each sweep.

---

## 7. Effect on the mods spec (T-18), for after its gate

These changes go into `docs/ipc-mods.md` when the mods spec and this spec have both passed their gates. They are not made now.
- A type `Project { slug, name, state }` and `tower.projects.current()`, `.list()`, `.onChange()` (capability `floor:read`).
- `Session` gets `project`, `cli`, `model`. `Employee` gets `effort`, and `cli` gets the value `opencode`.
- `OperatorRequest` becomes `OperatorQuestion` (the fields of C.3). `tower.attention.clearRequest` becomes `tower.attention.closeQuestion`: a mod can close a question with no answer; it never answers for the operator.
- The data of a mod is the data of the project tab that is open. An event of another project never goes to a mod.

## 8. Costly to reverse

- Part B: the folder `.swarm/projects/<slug>/` and its sub-folders, `project.toml`, the slug `main`, the branch form `task/<project>/T-<id>-<slug>`. The migration is one way.
- Part A: none of its names is public. The delivery path is internal.
- Part C: the arguments of `ask_operator`, the tool `withdraw_question`, the answer texts (agents read them), the values `own`, `parent`, `none`, the slug `efficiency-officer`, the slug `floor-manager`.

## 9. Risks

1. **The migration moves the files of each floor, the floor of this team too** (B.8). The backup, the "done" mark written last, and the tests J-1 and J-2 are the controls.
2. **A second wait in each tool call** (A.5). The `PostToolUse` hook waits for the app, only for a CLI whose path is on. A slow app slows each tool call of that agent by 300 ms at most (the time-out of A.5). The app answers at once when no message waits.
3. **A message that reads as an injection is refused** (A.4, runs 1 and 2). A team message that asks for an odd action can be ignored during a turn. The header line and the role line are the control. The Stop path has the same risk (spec 4.5, N14).
4. **Two projects, one main checkout** (B.7). Merges wait for each other, and two projects can conflict on a file.

## 10. Questions for the gate

- G0: you asked to send a message into the terminal at once. The app does not do this while an agent works, because a paste into a permission dialog approves the action (PROBED). The message goes in through the hook at the next tool call (A2). Accept?
- G1: in a new project you see the same employees, with fresh sessions and no tasks. A change to an employee (role, CLI, model) applies in all projects. Or: each project gets its own copy of the employee files, and you edit each copy. Default: the same employees (B1).
- G2: `none` tasks that edit the main checkout with no prompt? This spec says no (C.1): it would remove the review step of spec 4.8.
- G3: if P5 fails for a CLI, that CLI keeps the end-of-turn delivery. Accepted? The other choice is the terminal write, with the risk of A.3.
- G4: the Floor Manager on Claude only in V1.0 (C.2). Accepted?
- G5: the trigger numbers of the Efficiency Officer (C.5).
- G6: a CLI permission prompt is an item of the question queue that only opens its terminal and never answers (C.3). Default: yes.
