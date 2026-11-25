# Design note: operator questions, CLI and model, Floor Manager, Efficiency Officer, project tabs

Author: Ines (Product Designer). Date: 2026-11-24. Task T-32. Parent: T-25 (the issue list of the operator, word for word). Light path: this note is the input for the builds of Maya's team.

The data is Viktor's (T-18, `docs/spec.md` section 12 at commit `9738d28` of the branch of T-18: 12.2 projects, 12.6 default roles, 12.7 questions, 12.8 CLI and model). This note uses his names and states. Where this note and his spec disagree on a name or a state, his spec wins. Where they disagree on a text, a size or a behaviour on the screen, this note wins.

Labels: **DECISION (default, operator can change at gate 1)** for a choice that the operator did not make. **NOT TRACED** for a fact that I did not verify. **OPEN WITH VIKTOR** for a point that I sent him with no answer yet (section 6).

Each `path:line` is for `main` at `694a414`, except the spec of Viktor (`9738d28`).

## 1. The operator question dialog

**Purpose.** An agent that needs the operator calls `ask_operator`. The app keeps each question, shows them in a dialog with their context, and sends the choice or the text of the operator to the agent. It replaces the amber request row of the app bar (`ui/src/lib/components/TopStrip.svelte:94-112`) and its "Done" button.

**Data (Viktor, 12.7).** A question has `subject` (80 characters), `question` (2000), `context` (4000, optional), `options` (2 to 5, 80 characters each, optional), `task` (optional), `asked_at`, `status` (`open`, `answered`, `withdrawn`). An employee can have several open questions. A second call with the same subject updates the first. The queue is stored: a restart keeps it. The agent can withdraw its question.

### 1.1 The announcement

The dialog does not open by itself. **DECISION (default, operator can change at gate 1).** Reason: a dialog that opens while the operator types in a terminal takes the keys, and `Enter` can send a wrong answer.

A new question gives:

- In the app bar (today the top strip), an amber button: "1 question: <name> (<role>)", or "<n> questions". Background `--st-question`, text `--accent-ink`, 12 px bold, height 22 px, padding 0 10 px. It pulses for 3 s (the `ask-pulse` animation, `ui/src/lib/components/Tabs.svelte:198`, `:202-212`), then stays amber. The whole bar stays amber while a question is open, as today.
- A toast "<name> (<role>) asks: <subject>" with the button `Answer`. An information toast, 10 s.
- The tab of the employee shows "needs you", as today (`Tabs.svelte:49-51`).
- The desktop notification of today when the window has no focus (`docs/ipc-final.md:480-482`).

A click on the button, `Answer` in the toast, or `Ctrl+Shift+Q` (caught in the capture phase, as `Ctrl+Shift+D` at `ui/src/routes/+page.svelte:68`) opens the dialog.

### 1.2 The dialog

A modal with the rules of `ui/src/lib/modal.ts` (focus stays inside, the page behind is inert, `Esc` closes). Size 760 × 520 px; in a smaller window, the window less 48 px on each side. The list at the left is 240 px wide.

```
+------------------------------------------------------------------------------+
| QUESTIONS FOR YOU  3                                                      x  |
+--------------------------+---------------------------------------------------+
| > Ada (CEO)        12:41 | Demo Tower · Billing · T-4                        |
|   Pick the colour of the | Ada (CEO) asked at 12:41                          |
|   login button           |                                                   |
|                          | PICK THE COLOUR OF THE LOGIN BUTTON               |
|   Lin (Engineer)   12:38 | Which colour do you want for the login button?    |
|   Run sudo apt install   |                                                   |
|                          | v Context                                         |
|   Maya (PM)        12:30 |   The design note gives two colours. Blue matches |
|   Second Floor · main    |   the logo. Green matches the "start" buttons.    |
|   Merge T-12 now?        |                                                   |
|                          |  [ Blue ]  [ Green ]  [ Keep the old colour ]     |
|                          |  Or type your answer                              |
|                          |  [                                             ]  |
|                          |                                                   |
|                          | [Talk about it]             [Close it]  [Send]    |
+--------------------------+---------------------------------------------------+
```

The list:

- One row for each open question of all floors and projects, oldest first.
- Row: name and role (12 px bold) and the time (11 px `--dim`, at the right); the floor and the project, only when they are not the open ones (11 px `--dim`); the subject (12 px, 2 lines at most, then an ellipsis).
- The selected row: left border 2 px `--st-question`, background `--panel-2`. `↑` and `↓` move. The dialog opens on the oldest row.

The detail:

- Line 1, 11 px `--dim`: floor · project · task. The task ID shows with its project, because task IDs are for each project (Viktor, 12.2). A click on the task opens it.
- Line 2, 11 px `--dim`: "<name> (<role>) asked at <time>".
- The subject: 14 px bold `--text`.
- The question: 13 px, line height 1.5, `--text`.
- The context: under a toggle "Context", open by default, 12 px `--dim`, `--mono` for code. The detail scrolls when it is long.
- The options: one button for each, 32 px high, padding 0 12 px, in a row that wraps. A click selects it (border 2 px `--accent`). A second click removes the selection. With no option, the text field has the placeholder "Type your answer".
- The text field: 3 rows, it grows to 8 rows. With options, the label "Or type your answer" is above it.
- The operator can select an option and type a text. Both go: `<option>. <text>`.

The buttons:

| Button | Action |
|--------|--------|
| `Send` | Primary. Disabled until an option is selected or the text is not empty. `Ctrl+Enter` does the same. `Enter` in the field adds a line. The answer goes to the agent as `[answer from the operator] <subject>: <answer>` (Viktor, 12.7). The question becomes `answered`. |
| `Talk about it` | 1.3. |
| `Close it` | Closes the question with no answer, after the "Sure?" step (`ui/src/lib/components/ConfirmButton.svelte`). OPEN WITH VIKTOR (point 1): the status, and the message to the agent "The operator closed your question "<subject>" with no answer." Today "Done" does not tell the employee (`TopStrip.svelte:110`), and the employee waits. |
| `x`, `Esc`, backdrop | Close the dialog. The questions stay. |

After `Send`: "Sent to <name>." in `--st-done` for 1 s, then the next question shows. With no question left: "No question waits." for 1.5 s, then the dialog closes.

When the answer cannot go at once (the agent works, or has no live session), the detail says it, because a message that waits must be visible (Viktor): "The answer waits until <name> ends its turn." or "<name> has no live session. The answer waits until it starts." with `Start <name>`. The tab of the employee shows the mark of a waiting message (`msg`, `Tabs.svelte:60-69`).

### 1.3 Talk about it

1. The operator clicks `Talk about it`.
2. The dialog closes. The tab of the employee opens.
3. The app sends `Let's talk about <subject>, explain.` to the agent as an operator message (Viktor, 12.7). If the agent is `idle`, it arrives at once. If it is `working`, it arrives at the next tool boundary or at the end of the turn. The app never types into a tab that is in `question`.
4. The question stays `open`. The operator answers it later in the dialog, or the agent asks again with the same subject (the row updates).

While the message waits, the tab shows `msg`, and a toast says "Your message waits until <name> ends its turn." It is a message, not keys: a draft in the terminal holds it, as each message (`docs/spec.md` 4.5 rule 4).

### 1.4 States

| State | What the operator sees |
|-------|------------------------|
| Empty | No button in the app bar. `Ctrl+Shift+Q` opens the dialog with "No question waits." and `Close`. |
| Loading | The list shows the stored questions at once; no spinner. |
| Error | `Send` fails: "The answer did not go: <reason>." in `--danger` under the buttons; the text stays in the field. |
| `question` | A CLI in `question` (a permission prompt in its terminal) is not in this queue: it keeps its "asks" mark and its amber row of today. The app never answers it. |
| `stopped` | The asker has no live session: the text of 1.2 and `Start <name>`. |
| Withdrawn | The agent withdrew the question while the dialog shows it: the detail shows "<name> withdrew this question." for 2 s, then the next one. |

### 1.5 Acceptance test

1. An agent calls `ask_operator` with a subject, a question, a context and 3 options. The app bar shows "1 question: <name> (<role>)" in amber, and the button pulses. A toast shows. No dialog opens.
2. Type in the terminal of another agent while the question comes. The keys go to that terminal.
3. Click the button. The dialog shows the subject, the question, the context and the 3 options.
4. Click option 2 and type "and keep the border". Press `Ctrl+Enter`. "Sent to <name>." shows. The agent gets `[answer from the operator] <subject>: <option 2>. and keep the border` and acts on it.
5. Let 2 agents of 2 floors ask. The button says "2 questions". The row of the other floor shows its floor and project.
6. Restart the app. The open questions are still in the dialog.
7. Click `Talk about it` on a question of an idle agent. Its tab opens, and the agent gets "Let's talk about <subject>, explain." and answers in the terminal. The question is still in the dialog.
8. Do the same for a working agent. The tab shows `msg` and the toast says that the message waits. After the turn, the agent gets it.
9. The agent withdraws a question. It leaves the dialog.
10. `Close it` → `Sure?`. The question leaves the dialog.

## 2. The CLI and the model of each employee

**Purpose.** The operator sees the CLI and the model of each employee with no click. Today only the bar of the selected employee shows them (`ui/src/lib/components/EmployeeBar.svelte:59-62`).

**Data (Viktor, 12.8).** The CLI (`claude`, `codex`, `opencode`) and the model of the employee file, or "default" when it is null. When the CLI reports its model after the start, the app shows that model in place of "default".

**The text.** `<CLI> · <model>`: "Claude · default", "Codex · gpt-6-luna", "OpenCode · zai/glm-5". The CLI name has the colour of today: Claude `#ff9a62`, Codex `#7dbcff`, OpenCode `#c3a3ff` (`EmployeeBar.svelte:195-205`). The model is `--dim`. The effort, when there is one, follows the model: "Claude · opus · high".

- Today `modelDisplay` gives "<model> (floor default)" and "CLI default" (`ui/src/lib/models.ts:127-134`). **DECISION (default, operator can change at gate 1):** keep "(floor default)" when the floor default fills the model, because it tells the operator where the value comes from. Use "default" (Viktor) in place of "CLI default".
- A model that the CLI reported and that differs from the file: show the reported one, and the tooltip says "Configured: <model>."

**Where.**

| Place | What shows | Size |
|-------|-----------|------|
| Session tab (`Tabs.svelte:45-46`) | Under the name, a second line `<CLI> · <model>`. | 10 px, `--dim`, max width of the tab, ellipsis. The tab row is 33 px high (`Tabs.svelte:105`): the two lines fit at 12 px + 10 px. NOT TRACED: measured in the real app. |
| Org chart card (`ui/src/lib/components/HierarchyChart.svelte:60-72`) | A new line between the role and the status line: `<CLI> · <model>`. | 11 px, ellipsis inside the card of 160 px (`HierarchyChart.svelte:245`). |
| Office (the room) | The hover title of each character: "<name>, <role>, <status>. <CLI> · <model>" (today "<name>, <role>, <status>", `ui/src/lib/components/OfficeRoom.svelte:194`). The name tag does not change: it stays short. | — |
| Roster row (`ui/src/lib/components/Roster.svelte:37-43`) | After the name, a short CLI chip (`CL`, `CX`, `OC`, 10 px, border 1 px in the CLI colour), then the model in 11 px `--dim`. The model hides when the row is narrower than 260 px; the chip stays. | — |
| Employee bar | No change. | — |

**States.** Empty: an employee with no model shows "default". `stopped`: the CLI and the model of the file. A live session: the reported model when there is one.

**Acceptance test.**

1. Open a floor with a Claude employee with no model and a Codex employee with the model `gpt-6-luna`.
2. The session tabs, the org chart cards and the roster show "Claude · default" and "Codex · gpt-6-luna".
3. Hover the character of the Codex employee in the room. The title has "Codex · gpt-6-luna".
4. Start the Claude employee. After its first turn, its tab shows the model that Claude reported, if the probe P5 of Viktor finds the field (NOT TRACED).
5. Change the Claude employee to Codex in its form and start it. Its tab shows "Codex", and a new session starts.

## 3. The Floor Manager

**Purpose.** A helper that changes the floor itself (the look, the employees), at any time. It is outside the hierarchy. It does not touch the project (T-25).

**Data (Viktor, 12.6).** The Floor Manager is the setup agent, made permanent. One session for the floor, not for each project. Not in `org_chart`, no manager, no reports. Only the operator talks to it. It can resume. It cannot read the project.

**How the operator opens it.** Three ways, with the same result:

1. The button `Floor manager` in the floor header. It takes the place of the setup button of today (the setup agent becomes the Floor Manager; `ui/src/lib/components/OfficeHeader.svelte:35-47`). A ghost button, 12 px. When the floor has no team yet, the button is the green primary button, with the text `Set up the floor`.
2. The item `Floor manager…` in the floor menu of the app bar (the "Floors" list of today), so that the operator can open it in each layout.
3. `Ctrl+Shift+M` (caught in the capture phase).

A click opens its tab. If it has no live session, the click starts it (or resumes it), with the floor default CLI.

**The tab.** The first tab of the session row, left of the employee tabs, with a gap of 8 px and a line of 1 px `--line` after it. Text "Floor manager". It replaces the label "Setup" of today (`Tabs.svelte:19`). It shows the status dot, "asks" and "draft" as each tab. It is the same tab in each project of the floor.

Above its terminal, one line of 24 px, 12 px `--dim`: "The Floor Manager changes the floor: its look and its employees. It does not touch the project."

It is not in the roster, not in the org chart, and not in the room.

**States.**

| State | What the operator sees |
|-------|------------------------|
| Empty (new floor) | The only tab is "Floor manager". The floor header shows `Set up the floor`. |
| Loading | `starting` in its tab. |
| Error | A failed start: the toast of today for a failed start. |
| `question` | Its tab is amber with "asks". |
| `stopped` | Its tab shows `x`, as a stopped tab today (`Tabs.svelte:81-90`). The button `Floor manager` resumes it. |

**Acceptance test.**

1. In a floor with a team, click `Floor manager` in the floor header. Its tab opens at the left of the session row, and its session starts.
2. Ask it: "Add a QA Engineer under the PM." The roster and the org chart show the new employee.
3. Ask it to read `src/main.rs`. It says that it cannot.
4. Open the floor menu: the item `Floor manager…` is there. Press `Ctrl+Shift+M`: its tab is active.
5. Switch to another project of the floor. The same Floor Manager tab is there.
6. The Floor Manager is in no org chart card, no roster row and not in the room.
7. Stop it, restart the app, click `Floor manager`. It resumes its session.

## 4. The Efficiency Officer

**Purpose.** A default employee of each new floor. It reports to the CEO, and it checks that the work goes on without waste and that nobody is stuck (T-25).

**Data (Viktor, 12.6).** Slug `efficiency-officer`, manager `ceo`, policy `read_only`. The setup makes its file. The operator can edit it as each employee. The app gives it review tasks when a task is stuck.

**In the org chart.** It is a staff position of the CEO, not a line report.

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

- Its card is at the right of the CEO card, on the same row, with a gap of 32 px. A dashed line (1 px `--line`, dash 4 px, gap 4 px) links the middles of the two cards.
- The card has the size of the other cards (160 px, `HierarchyChart.svelte:245`) and the chip `staff` (the `n-chip` style, `HierarchyChart.svelte:67-71`), in `--dim`.
- The rule: the employee with the slug `efficiency-officer` and the manager `ceo`. OPEN WITH VIKTOR (point 2): a field `staff = true` in the employee file is better than a rule on the slug.
- Role colour `#ff8fb1`. Add it to `roleColor` (`ui/src/lib/office-layout.ts:287-292`). It differs from the CEO `#ffd166`, the Project Manager `#7cc4ff`, the others `#9fb0cc` and each status colour (`office-layout.ts:21-28`).

**On the floor (the room).** A desk and a character as each employee, with the role colour on its tag. No new art.

**In the roster.** A row as each employee.

**A review task.** The review tasks that the app makes for it show on the task board as each task, with the title "Review the work of <Name> on T-<n>" (Viktor, 12.6). No new screen.

**Acceptance test.**

1. Make a new floor and let the setup run. The team has a CEO, a Project Manager and an Efficiency Officer.
2. Open the org chart. The Efficiency Officer card is at the right of the CEO card, linked by a dashed line, with the chip `staff`, and not in the row of the reports of the CEO.
3. The roster and the room show it, with the pink role colour.
4. A task stays `in_progress` past the (shortened) limit. A task "Review the work of …" for the Efficiency Officer shows on the board.

## 5. Project tabs and "New project"

**Purpose.** One floor holds several projects of the same repository. Each project has its own sessions, tasks, reports and questions, so new work starts with fresh sessions and a clean board (T-25).

**Data (Viktor, 12.2).** The team is the team of the floor. A project has a slug (`[a-z0-9][a-z0-9-]{0,39}`), a title, `created_at` and `archived`. The first project of each floor is `main`. A project is archived, never deleted. "New project" takes a title and starts no session: all employees show `stopped`. Task IDs are for each project.

### 5.1 The tabs

In the app bar, right of the floor name, because the project changes the whole screen under it: the session tabs, the roster status, the room, the org chart, the team activity and the task board.

```
+------------------------------------------------------------------------------------------+
| AGENT TOWER | Demo Tower v | main | Billing (*)1 | + New project |        [Settings]       |
+------------------------------------------------------------------------------------------+
```

| Part | Size and style |
|------|----------------|
| Tab | Height 22 px, padding 0 10 px, 12 px. Max width 180 px; the title is cut with an ellipsis; the tooltip has the full title and the folder `.swarm/projects/<slug>/`. Gap 2 px. |
| Active tab | Background `--panel-2`, bottom border 2 px `--accent`, bold. |
| Other tab | Transparent, `--dim`; hover `--text`. |
| Attention mark | On a tab that is not active, with an open question or a CLI in `question`: a dot of 6 px `--st-question` and the count, 11 px, left of the title. The active project shows its attention in the app bar. |
| `+ New project` | Ghost button, 22 px, 12 px `--dim`. |
| Too many tabs | The last tabs go into a menu `▸ <n> more`. The active tab always shows. |

- A click on a tab switches the project. `Ctrl+Shift+PageDown` and `Ctrl+Shift+PageUp` go to the next and the previous tab. The sessions of the other project keep running.
- The menu of a tab (right-click): `Rename`, `Open the folder`, `Archive`. `F2` renames the focused tab. `Archive` has the "Sure?" step. It is disabled while a session of the project is live ("Stop the sessions of this project first.") and for the last project of the floor.
- The app keeps the active project of each floor after a restart. OPEN WITH VIKTOR (point 3).
- Outside its project, a task ID shows with the project: "Billing · T-4" (toasts, the question dialog, the team activity of another project).

### 5.2 The dialog "New project"

A modal, 420 px wide.

```
+----------------------------------------------+
| New project in Demo Tower                    |
|                                              |
| Title                                        |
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

- The focus starts in the field. `Create project` is disabled while the title is empty.
- The folder line shows the slug while the operator types (11 px `--mono` `--dim`).
- Errors under the field, 12 px `--danger`: "A project with this name exists." and "Use at least one letter or digit."
- After `Create project`: the dialog closes, the new tab is active, the roster shows all employees `stopped`, the board is empty, and the terminal area shows "No live session" (`Tabs.svelte:94`).
- "Archived projects" shows only when there is one.

### 5.3 A new floor

The app makes the project `main`. The only tab of the session row is "Floor manager" (section 3). `+ New project` is disabled until the team exists; tooltip "Set up the floor first."

### 5.4 States

| State | What the operator sees |
|-------|------------------------|
| Empty | A floor always has one project. |
| Loading | After a switch, if the data takes more than 300 ms, a spinner of 12 px in the new tab. |
| Error | The project folder is missing: the tab shows `!` in `--danger`, and the work area says "The folder .swarm/projects/<slug>/ is missing." |
| `question` | The attention mark on the tab. |
| `stopped` | A project with no live session has no mark. |

### 5.5 Acceptance test

1. Open the floor of today. One tab "main" shows, with all the tasks and reports of before.
2. Click `+ New project`, type "Billing". The folder line says `.swarm/projects/billing/`. Click `Create project`.
3. The tab "Billing" is active. All employees show `stopped`. The board is empty.
4. Start the CEO and give it a request. A task shows in "Billing" and not in "main". Its report is in `.swarm/projects/billing/reports/`.
5. In "main", an agent asks a question while "Billing" is active. The tab "main" shows the dot and "1".
6. Press `Ctrl+Shift+PageUp`. "main" is active. The CEO of "Billing" still runs.
7. Restart the app. The active project is the same as before.
8. Stop the sessions of "Billing". `Archive` → `Sure?`. The tab goes away, and the folder stays. `+ New project` lists it under "Archived projects". `Restore` brings it back.

## 6. Open with Viktor

1. `Close it` in the question dialog: the status of a closed question (`withdrawn`, or a new `closed`), and the message to the agent.
2. The Efficiency Officer card: a field `staff = true` in the employee file, or the rule on the slug `efficiency-officer`.
3. The active project of each floor, kept after a restart: where it is stored.

## 7. Texts

Elise (tech-writer) owns the final wording. The texts above are working texts: the button and toast of 1.1, the dialog of 1.2 to 1.4, the text format of section 2, the line above the Floor Manager terminal, the chip `staff`, the project tab menu, the dialog "New project" and its errors.

## 8. NOT TRACED

- That the session tab of 33 px holds two lines (2).
- Which hook payload of each CLI gives the model (Viktor, probe P5).
- That the Floor Manager cannot read the project by an absolute path (Viktor, probe P6).
- The desk order of the room for the new employee (4).
