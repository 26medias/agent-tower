# Design note: operator questions, CLI and model, Floor Manager, Efficiency Officer, project tabs

Author: Ines (Product Designer). Date: 2026-11-24. Task T-32. Parent: T-25 (the issue list of the operator, word for word). This note goes to the same gate as Viktor's spec T-31 (the operator keeps "specs only").

The data is Viktor's: `docs/spec-projects-delivery.md` of task T-31, at commit `f22d3a8` of its branch (written "T-31" below). This note uses his names and states. Where this note and T-31 disagree on a name or a state, T-31 wins. Where they disagree on a text, a size or a behaviour on the screen, this note wins.

Labels: **DECISION (default, operator can change at the gate)** for a choice that the operator did not make. **NOT TRACED** for a fact that I did not verify.

Each `path:line` of the UI is for `main` at `694a414`. The colour names (`--dim`, `--st-question`, ...) are the CSS names of today (`ui/src/app.css:3-28`).

## 1. The operator question dialog

**Purpose.** An agent that needs the operator calls `ask_operator`. The app keeps each question, shows them in a dialog with their context, and sends the choice or the text of the operator to the agent. It replaces the amber request row of the app bar (`ui/src/lib/components/TopStrip.svelte:94-112`) and its "Done" button.

**Data (T-31 C.3, lines 273-287).** A question has `subject` (1 to 80 characters, one line), `context` (0 to 2,000 characters: paragraphs and `code`), `choices` (0 to 6, each 1 to 80 characters), `allow_text` (true when there is no choice), `task` (optional), `asked_at`, `state` (`open`, `discussing`, `answered`, `closed`, `withdrawn`; `closed` = the operator closed it with no answer, `withdrawn` = the agent closed it). An employee can have 3 open questions. A call with the subject of an open question updates it. The queue is stored: a restart keeps it. The agent can withdraw its question (`withdraw_question`). A CLI permission prompt (status `question`) is an item of the same queue, with no answer field. This is gate question G6 of T-31 (default: yes, an item that only opens its terminal).

### 1.1 The announcement

The dialog does not open by itself. **DECISION (default, operator can change at the gate).** Reason: a dialog that opens while the operator types in a terminal takes the keys, and `Enter` can send a wrong answer.

A new item gives:

- In the app bar (today the top strip), an amber button: "1 question: <name> (<role>)", or "<n> questions". Background `--st-question`, text `--accent-ink`, 12 px bold, height 22 px, padding 0 10 px. It pulses for 3 s (the `ask-pulse` animation, `ui/src/lib/components/Tabs.svelte:198`, `:202-212`), then stays amber. The whole bar stays amber while an item is open, as today.
- A toast "<name> (<role>) asks: <subject>" with the button `Answer`. An information toast, 10 s. A CLI prompt gives no new toast: it has its toast of today.
- The tab of the employee shows "needs you" or "asks", as today (`Tabs.svelte:46-52`).
- The desktop notification of today when the window has no focus (`docs/ipc-final.md:480-482`).

A click on the button, `Answer` in the toast, or `Ctrl+Shift+Q` (caught in the capture phase, as `Ctrl+Shift+D` at `ui/src/routes/+page.svelte:68`) opens the dialog. When the only item is a CLI prompt, the click opens the terminal of that employee, as `Open` does today.

### 1.2 The dialog

A modal with the rules of `ui/src/lib/modal.ts` (focus stays inside, the page behind is inert, `Esc` closes). Size 760 × 520 px; in a smaller window, the window less 48 px on each side. The list at the left is 240 px wide.

```
+------------------------------------------------------------------------------+
| QUESTIONS FOR YOU  4                                                      x  |
+--------------------------+---------------------------------------------------+
| > Ada (CEO)        12:41 | Demo Tower · Billing · T-4                        |
|   Pick the colour of the | Ada (CEO) asked at 12:41                          |
|   login button           |                                                   |
|                          | PICK THE COLOUR OF THE LOGIN BUTTON               |
|   Lin (Engineer)   12:38 |                                                   |
|   Run sudo apt install   | The design note gives two colours. Blue matches   |
|                          | the logo. Green matches the "start" buttons.      |
|   Maya (PM) discussing   | Mila waits for this to build the page.            |
|   Second Floor · main    |                                                   |
|   Merge T-12 now?        |  [ Blue ]  [ Green ]  [ Keep the old colour ]     |
|                          |  Or type your answer                              |
|   CLI  Sam (Engineer)    |  [                                             ]  |
|   asks in the terminal   |                                                   |
|                          | [Talk about it]             [Close it]  [Send]    |
+--------------------------+---------------------------------------------------+
```

The list:

- One row for each item in the state `open` or `discussing`, of all floors and projects, oldest first.
- Row: name and role (12 px bold) and the time (11 px `--dim`, at the right); the floor and the project, only when they are not the open ones (11 px `--dim`); the subject (12 px, 2 lines at most, then an ellipsis).
- An item in `discussing` has the badge `discussing` (11 px, border 1 px `--st-working`).
- A CLI prompt row starts with the chip `CLI` (10 px, border 1 px `--dim`) and has the text "asks in the terminal".
- The selected row: left border 2 px `--st-question`, background `--panel-2`. `↑` and `↓` move. The dialog opens on the oldest row.

The detail of a question:

- Line 1, 11 px `--dim`: floor · project · task. The task ID shows with the project name, because task IDs are for each project (T-31 B.4, line 150). A click on the task opens it.
- Line 2, 11 px `--dim`: "<name> (<role>) asked at <time>".
- The subject: 14 px bold `--text`.
- The context: 13 px, line height 1.5, `--text`; `code` in `--mono`. The detail scrolls when it is long.
- The choices: one button for each, 32 px high, padding 0 12 px, in a row that wraps. A click selects it (border 2 px `--accent`). A second click removes the selection.
- The text field (when `allow_text` is true, or under the choices): 3 rows, it grows to 8 rows. With no choice, the placeholder is "Type your answer". With choices, the label "Or type your answer" is above it.
- The operator can select a choice and type a text. Both go.

The detail of a CLI prompt: the subject "<name> (<role>) asks in the terminal"; the last 6 lines of its terminal in `--mono` 12 px, taken from the xterm buffer of the session in the UI (T-31 C.3); one button `Open the terminal`. It closes the dialog and opens the tab. The app never answers a CLI prompt.

The buttons of a question:

| Button | Action |
|--------|--------|
| `Send` | Primary. Disabled until a choice is selected or the text is not empty. `Ctrl+Enter` does the same. `Enter` in the field adds a line. The answer goes to the agent as an operator message: `Answer to your question "<subject>": <choice>. <text>` (T-31 C.3). The state becomes `answered`. |
| `Talk about it` | 1.3. |
| `Close it` | Closes the question with no answer, after the "Sure?" step (`ui/src/lib/components/ConfirmButton.svelte`). The agent gets `The operator closed your question "<subject>" with no answer.` (T-31 C.3). The state becomes `closed`. |
| `x`, `Esc`, backdrop | Close the dialog. The items stay. |

After `Send` or `Close it`: "Sent to <name>." in `--st-done` for 1 s, then the next item shows. With no item left: "No question waits." for 1.5 s, then the dialog closes.

An operator message is never limited (T-31 A.6, lines 88-106: "limited" is the word for a message over a limit). It can still wait:

- The agent works, and its CLI did not pass probe P5: "The answer waits until <name> ends its turn." (T-31 A.5: such a message must show as waiting for the end of the turn.)
- The agent has no live session: "<name> has no live session. The answer waits until it starts." and `Start <name>`.

The tab of the employee shows the mark of a waiting message (`msg`, `Tabs.svelte:60-69`) in both cases. For a CLI that passed P5, the answer arrives at the next tool call, with no text in the dialog.

### 1.3 Talk about it

1. The operator clicks `Talk about it`.
2. The dialog closes. The tab of the employee opens.
3. The app sends `Let's talk about "<subject>". Explain it to me.` (T-31 C.3):
    - The agent is `idle` or `done` and its draft flag is off: the app writes the text and Enter into its terminal, as input of the operator, with the paste rules of spec 4.5. The terminal shows it as a sent prompt.
    - In each other state: the text goes as an operator message, during the turn (P5 passed) or at the end of the turn. The app never writes into a terminal in `question`.
4. The state becomes `discussing`. The question stays in the dialog, so the operator can answer it later. The agent can also ask again with the same subject.

When the text goes as a message that waits, a toast says "Your message to <name> waits until its turn ends." When the draft flag blocked the terminal write, the toast says "You have unsent text in <name>'s terminal. The app sent "Let's talk about…" as a message." The typed text of the operator stays in the box (T-31 A.5).

### 1.4 States

| State | What the operator sees |
|-------|------------------------|
| Empty | No button in the app bar. `Ctrl+Shift+Q` opens the dialog with "No question waits." and `Close`. |
| Loading | The list shows the stored items at once; no spinner. |
| Error | `Send` fails: "The answer did not go: <reason>." in `--danger` under the buttons; the text stays in the field. A 4th question of one employee is refused to the agent by the tool (T-31 C.3); the operator sees nothing. |
| `question` | A CLI prompt is a row with `CLI` and `Open the terminal`. |
| `stopped` | The asker has no live session: the text of 1.2 and `Start <name>`. |
| Withdrawn | The agent withdrew the question while the dialog shows it: the detail shows "<name> withdrew this question." for 2 s, then the next item. |

### 1.5 Acceptance test

1. An agent calls `ask_operator` with a subject, a context and 3 choices. The app bar shows "1 question: <name> (<role>)" in amber, and the button pulses. A toast shows. No dialog opens.
2. Type in the terminal of another agent while the question comes. The keys go to that terminal.
3. Click the button. The dialog shows the subject, the context and the 3 choices.
4. Click the second choice and type "and keep the border". Press `Ctrl+Enter`. "Sent to <name>." shows. The agent gets `Answer to your question "<subject>": <choice 2>. and keep the border` and acts on it.
5. Let 2 agents of 2 floors ask. The button says "2 questions". The row of the other floor shows its floor and project.
6. Restart the app. The open questions are still in the dialog.
7. Click `Talk about it` on a question of an idle agent with an empty input box. Its tab opens, and the terminal shows `Let's talk about "<subject>". Explain it to me.` as a sent prompt. The row shows `discussing`.
8. Type a text in the terminal of an idle agent and do not press Enter. Click `Talk about it` on its question. The toast says that the text went as a message. Your typed text is still in the box.
9. Make a CLI ask for a permission. The dialog has a row `CLI` with the last lines of its terminal. `Open the terminal` opens its tab.
10. The agent withdraws a question. It leaves the dialog.
11. `Close it` → `Sure?`. The question leaves the dialog, and the agent gets "The operator closed your question … with no answer."

## 2. The CLI and the model of each employee

**Purpose.** The operator sees the CLI and the model of each employee with no click. Today only the bar of the selected employee shows them (`ui/src/lib/components/EmployeeBar.svelte:59-62`).

**Data (T-31 C.4, lines 288-299).** At each start the app stores the `cli`, `model` and `effort` that it gave to the CLI; `SessionView` and `org_chart` carry them. The UI shows the values of the session, or of the employee file when no session exists, with "default" for a null model. The model that a live session really runs (after `/model` in the CLI) is not available for Claude (PROBED by Viktor: no `model` field in its hook payloads). Codex and OpenCode: NOT TRACED (probe P5 step 6).

**The text.** `<CLI> · <model>`: "Claude · default", "Codex · gpt-6-luna", "OpenCode · zai/glm-5". The CLI name has the colour of today: Claude `#ff9a62`, Codex `#7dbcff`, OpenCode `#c3a3ff` (`EmployeeBar.svelte:195-205`). The model is `--dim`. The effort, when there is one, follows the model: "Claude · opus · high".

- The tooltip of each place says: "Configured model. The CLI can use another one after /model." This is the word "configured" of T-31 C.4.
- Today `modelDisplay` gives "<model> (floor default)" and "CLI default" (`ui/src/lib/models.ts:127-134`). **DECISION (default, operator can change at the gate):** keep "(floor default)" when the floor default fills the model, because it tells the operator where the value comes from. Use "default" (T-31) in place of "CLI default".

**Where.**

| Place | What shows | Size |
|-------|-----------|------|
| Session tab (`Tabs.svelte:45-46`) | Under the name, a second line `<CLI> · <model>`. | 10 px, `--dim`, ellipsis inside the tab. The tab row is 33 px high (`Tabs.svelte:105`); 12 px + 10 px fit. NOT TRACED: measured in the real app. |
| Org chart card (`ui/src/lib/components/HierarchyChart.svelte:60-72`) | A new line between the role and the status line: `<CLI> · <model>`. | 11 px, ellipsis inside the card of 160 px (`HierarchyChart.svelte:245`). |
| Office (the room) | The hover title of each character: "<name>, <role>, <status>. <CLI> · <model>" (today "<name>, <role>, <status>", `ui/src/lib/components/OfficeRoom.svelte:194`). The name tag does not change: it stays short. | — |
| Roster row (`ui/src/lib/components/Roster.svelte:37-43`) | After the name, a short CLI chip (`CL`, `CX`, `OC`, 10 px, border 1 px in the CLI colour), then the model in 11 px `--dim`. The model hides when the row is narrower than 260 px; the chip stays. | — |
| Employee bar | No change. | — |

**States.** Empty: an employee with no model shows "default". `stopped`: the values of the employee file. A live session: the values that the app gave at its start.

**Acceptance test.**

1. Open a floor with a Claude employee with no model and a Codex employee with the model `gpt-6-luna`.
2. The session tabs, the org chart cards and the roster show "Claude · default" and "Codex · gpt-6-luna".
3. Hover the character of the Codex employee in the room. The title has "Codex · gpt-6-luna".
4. Hover a tab. The tooltip says "Configured model. The CLI can use another one after /model."
5. Make the window 1280 × 800 and open 7 session tabs. Each tab shows its name and the line `<CLI> · <model>`, cut with an ellipsis when it is long; the tab row stays 33 px high, and no text overlaps (gate T-37, Ines Q4).
6. Change the Claude employee to Codex in its form and start it. Its tab shows "Codex", and a fresh session starts, not a resume (T-31 C.4).

## 3. The Floor Manager

**Purpose.** A helper that changes the floor itself (the look, the employees), at any time. It is outside the hierarchy. It does not touch the project (T-25).

**Data (T-31 C.2, lines 248-272).** One session for the floor, not for each project. Slug `floor-manager` (reserved). Not an employee file, not in `org_chart`, no manager, no reports. Only the operator talks to it. It can resume. It runs on Claude only in V1.0, with no built-in tool: only the floor tools of the app. On a new floor, the setup agent makes the team first; after the setup, the Floor Manager takes its place (T-31 B.5).

**How the operator opens it.** Three ways, with the same result:

1. The button in the floor header. It takes the place of the setup button of today (`ui/src/lib/components/OfficeHeader.svelte:35-47`). On a floor with no team, it is the green primary button `Set up the floor`, and it starts the setup agent as today. After the setup, it is the ghost button `Floor manager`.
2. The item `Floor manager…` in the floor menu of the app bar (the "Floors" list of today), so that the operator can open it in each layout.
3. `Ctrl+Shift+M` (caught in the capture phase).

A click opens its tab. If it has no live session, the click starts it, or resumes it. It always starts with Claude, whatever the floor default CLI is. When Claude is not installed (the programs check of Settings), the button is disabled with the tooltip "The Floor Manager needs Claude."

**The tab.** The first tab of the session row, left of the employee tabs, with a gap of 8 px and a line of 1 px `--line` after it. Text "Floor manager" (during the setup of a new floor: "Setup", as today, `Tabs.svelte:19`). It shows the status dot, "asks" and "draft" as each tab. It is the same tab in each project of the floor.

Above its terminal, one line of 24 px, 12 px `--dim`: "The Floor Manager changes the floor: its look and its employees. It cannot read the project."

It is not in the roster, not in the org chart, and not in the room.

**A raise of a permission policy.** The Floor Manager can propose a policy with fewer prompts for an employee (for example `read_only` to `edit_in_worktree`). The app stores it as a proposal (T-31 C.2). The operator sees:

- A toast "The Floor Manager proposes: <name> gets "<new policy>" (now "<old policy>")." with `Review`. It stays until a click or `×`.
- `Review` opens the employee form of that employee, with a box at the top, border 1 px `--st-question`: "Proposed by the Floor Manager: <old policy> → <new policy>." and `Accept` and `Refuse`. `Accept` has the "Sure?" step.
- A lower policy applies with no question and no box.

**States.**

| State | What the operator sees |
|-------|------------------------|
| Empty (new floor) | The only tab is "Setup". The floor header shows `Set up the floor`. |
| Loading | `starting` in its tab. |
| Error | A failed start: the toast of today for a failed start. |
| `question` | Its tab is amber with "asks", and the CLI prompt is a row of the question queue (1.2). It cannot call `ask_operator` (T-31 C.2). |
| `stopped` | Its tab shows `x`, as a stopped tab today (`Tabs.svelte:81-90`). The button `Floor manager` resumes it. |

**Acceptance test.**

1. In a floor with a team, click `Floor manager` in the floor header. Its tab opens at the left of the session row, and a Claude session starts.
2. Ask it: "Add a QA Engineer under the PM." The roster and the org chart show the new employee.
3. Ask it to read `src/main.rs`. It says that it cannot. No file is read.
4. Ask it to give the QA Engineer the policy `edit_in_worktree`. The toast of the proposal shows. `Review` → `Accept` → `Sure?`. The employee form shows the new policy.
5. Open the floor menu: the item `Floor manager…` is there. Press `Ctrl+Shift+M`: its tab is active.
6. Switch to another project of the floor. The same Floor Manager tab is there.
7. The Floor Manager is in no org chart card, no roster row and not in the room.
8. Stop it, restart the app, click `Floor manager`. It resumes its session.

## 4. The Efficiency Officer

**Purpose.** A default employee of each new floor. It reports to the CEO, and it checks that the work goes on without waste and that nobody is stuck (T-25).

**Data (T-31 C.5, lines 300-312).** Slug `efficiency-officer`, role "Efficiency Officer", manager `ceo`, policy `read_only`, and the field `staff = true` in its employee file. It can be removed; the setup agent always proposes it. The app gives it a check task when a task has no event for `stuck_hours` (default 4), when a message waits more than `waiting_minutes` (default 20), or at the 3rd repair round of a task.

**In the org chart.** An employee with `staff = true` is a staff position of its manager, not a line report.

```
                 +------------------+
                 | o Ada        CEO |- - - - +--------------------------+
                 +------------------+        | o Hermione       staff   |
                          |                  | Efficiency Officer       |
            +-------------+---------+        +--------------------------+
            |                       |
   +----------------+      +----------------+
   | o Maya      PM |      | o Viktor   TL  |
   +----------------+      +----------------+
```

- Its card is at the right of the card of its manager, on the same row, with a gap of 32 px. A dashed line (1 px `--line`, dash 4 px, gap 4 px) links the middles of the two cards.
- The card has the size of the other cards (160 px, `HierarchyChart.svelte:245`) and the chip `staff` (the `n-chip` style, `HierarchyChart.svelte:67-71`), in `--dim`.
- The rule is the field `staff = true`, not the slug (T-31 C.5). So the operator can make another staff role.
- Role colour `#ff8fb1`. Add it to `roleColor` (`ui/src/lib/office-layout.ts:287-292`). It differs from the CEO `#ffd166`, the Project Manager `#7cc4ff`, the others `#9fb0cc` and each status colour (`office-layout.ts:21-28`).

**On the floor (the room).** A desk and a character as each employee, with the role colour on its tag. No new art.

**In the roster.** A row as each employee.

**A check task.** The check tasks that the app makes for it show on the task board as each task. No new screen.

**Acceptance test.**

1. Make a new floor and let the setup run. The team has a CEO, a Project Manager and an Efficiency Officer.
2. Open the org chart. The Efficiency Officer card is at the right of the CEO card, linked by a dashed line, with the chip `staff`, and not in the row of the reports of the CEO.
3. The roster and the room show it, with the pink role colour.
4. Set `stuck_hours` to a short value. A task stays `in_progress` with no event past the limit. A check task for the Efficiency Officer shows on the board.

## 5. Project tabs and "New project"

**Purpose.** One floor holds several projects of the same repository. Each project has its own sessions, tasks, reports and questions, so new work starts with fresh sessions and a clean board (T-25).

**Data (T-31 B.4 and B.5, lines 130-160).** The team is the team of the floor. A project has `slug` (`[a-z0-9][a-z0-9-]{0,39}`), `name` (1 to 40 characters), `created_at` and `state` (`active` or `archived`). The first project of each floor has the slug `main` and the name of the floor. No delete in V1.0. "Archive" needs all sessions of the project stopped; "Restore" brings it back; the last active project cannot be archived. A session belongs to (floor, project, employee). Task IDs are for each project. "New project" takes a name and starts no session. The app keeps the active project of each floor in its config file.

### 5.1 The tabs

In the app bar, right of the floor name, because the project changes the whole screen under it: the session tabs, the roster status, the room, the org chart, the team activity and the task board.

```
+------------------------------------------------------------------------------------------+
| AGENT TOWER | Demo Tower v | Demo Tower | Billing (*)1 | + New project |     [Settings]    |
+------------------------------------------------------------------------------------------+
```

| Part | Size and style |
|------|----------------|
| Tab | Height 22 px, padding 0 10 px, 12 px. Max width 180 px; the name is cut with an ellipsis; the tooltip has the full name and the folder `.swarm/projects/<slug>/`. Gap 2 px. |
| Active tab | Background `--panel-2`, bottom border 2 px `--accent`, bold. |
| Other tab | Transparent, `--dim`; hover `--text`. |
| Attention mark | On a tab that is not active, with an open question or a CLI in `question`: a dot of 6 px `--st-question` and the count, 11 px, left of the name. The active project shows its attention in the app bar. |
| `+ New project` | Ghost button, 22 px, 12 px `--dim`. |
| Too many tabs | The last tabs go into a menu `▸ <n> more`. The active tab always shows. |

- A click on a tab switches the project. `Ctrl+Shift+PageDown` and `Ctrl+Shift+PageUp` go to the next and the previous tab. The sessions of the other project keep running.
- The menu of a tab (right-click): `Rename`, `Open the folder`, `Archive`. `F2` renames the focused tab. `Archive` has the "Sure?" step. It is disabled while a session of the project is live ("Stop the sessions of this project first.") and for the last active project of the floor ("A floor needs one active project.").
- After a restart, the active project of each floor is the one of before.
- Outside its project, a task ID shows with the project name: "Billing · T-4" (toasts, the question dialog, the team activity of another project).

### 5.2 The dialog "New project"

A modal, 420 px wide.

```
+----------------------------------------------+
| New project in Demo Tower                    |
|                                              |
| Name                                         |
| [ Billing                                  ] |
| Folder: .swarm/projects/billing/             |
|                                              |
| The same team, with new sessions. The board, |
| the reports and the questions start empty.   |
| No session starts now.                       |
|                                              |
|                     [Cancel] [Create project] |
| -------------------------------------------- |
| ARCHIVED PROJECTS                            |
|   Old login                       [Restore]  |
+----------------------------------------------+
```

- The focus starts in the field. `Create project` is disabled while the name is empty.
- The folder line shows the slug while the operator types (11 px `--mono` `--dim`). The slug is the name in lower case, with each run of other characters as `-`, at most 40 characters.
- Errors under the field, 12 px `--danger`: "A project with this name exists." (the same slug) and "Use at least one letter or digit."
- After `Create project`: the dialog closes, the new tab is active, the roster shows all employees `stopped`, the board is empty, and the terminal area shows "No live session" (`Tabs.svelte:94`).
- "Archived projects" shows only when there is one.

### 5.3 A new floor

The app makes the project `main` with the name of the floor. The only tab of the session row is "Setup" (section 3). `+ New project` is disabled until the team exists; tooltip "Set up the floor first."

### 5.4 States

| State | What the operator sees |
|-------|------------------------|
| Empty | A floor always has one active project. |
| Loading | After a switch, if the data takes more than 300 ms, a spinner of 12 px in the new tab. |
| Error | The project folder is missing: the tab shows `!` in `--danger`, and the work area says "The folder .swarm/projects/<slug>/ is missing." |
| `question` | The attention mark on the tab. |
| `stopped` | A project with no live session has no mark. |

### 5.5 Acceptance test

1. Open the floor of today. One tab with the name of the floor shows, with all the tasks and reports of before.
2. Click `+ New project`, type "Billing". The folder line says `.swarm/projects/billing/`. Click `Create project`.
3. The tab "Billing" is active. All employees show `stopped`. The board is empty.
4. Start the CEO and give it a request. A fresh session starts. A task shows in "Billing" and not in the first project. Its report is in `.swarm/projects/billing/reports/`.
5. In the first project, an agent asks a question while "Billing" is active. The first tab shows the dot and "1".
6. Press `Ctrl+Shift+PageUp`. The first project is active. The CEO of "Billing" still runs.
7. Restart the app. The active project is the same as before.
8. Stop the sessions of "Billing". `Archive` → `Sure?`. The tab goes away, and the folder stays. `+ New project` lists it under "Archived projects". `Restore` brings it back.

## 6. Agreed with Viktor

The 3 points of the first version of this note are closed (T-31, message of Viktor on 2026-11-24):

1. `Close it`: the texts of 1.2 are in T-31 C.3. The state after it is `closed` (T-31 C.3, line 280).
2. The staff card: the field `staff = true` (T-31 C.5).
3. The active project of each floor: in the config file of the app (`programs.toml` in `~/.config/dev.agenttower.app/`), one key for each floor path (T-31 B.4, line 153).

## 7. Texts

Elise (tech-writer) owns the final wording. The texts above are working texts: the button and toasts of 1.1 to 1.3, the dialog of 1.2 to 1.4, the text format and tooltip of section 2, the button, the line and the proposal box of section 3, the chip `staff`, the project tab menu, the dialog "New project" and its errors. The texts that go to an agent (the answer, the close, "Let's talk about …") are fixed in T-31 C.3; a change of wording there is a change of T-31.

## 8. NOT TRACED

- That the session tab of 33 px holds two lines (2).
- The model of a live Codex or OpenCode session (T-31, probe P5 step 6).
- The desk order of the room for the new employee (4).
- The programs check of Settings as the source of "Claude is not installed" (3).
