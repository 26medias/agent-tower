# Design note: operator questions, CLI and model, Floor Manager, Efficiency Officer, project tabs

Author: Ines (Product Designer). Dates: 2026-11-24 (first version), 2026-11-24 (after the operator decisions of the gate T-37). Task T-32. Parent: T-25 (the issue list of the operator, word for word). Status: accepted. The build starts (order of the operator, 2026-12-01; the build order is `docs/plan-v1.md` section 8.1).

The data is Viktor's: `docs/spec-projects-delivery.md` ("the W spec", written "T-31" below, the task that made it). It is on `main` now. This note cites it by section (for example "T-31 C.3"), not by line, because its lines move at each spec edit. This note uses his names and states. Where this note and T-31 disagree on a name or a state, T-31 wins. Where they disagree on a text, a size or a behaviour on the screen, this note wins.

Labels: **DECISION (operator, 2026-11-24)** for a choice that the operator made at the gate T-37 (word for word in a comment on T-36). **DECISION (operator, 2026-11-25)** for a choice of the operator's "accept all" (Ada's comment on T-25, 2026-11-25). **DECISION (default, operator can change at the gate)** for a choice that the operator did not make. **NOT TRACED** for a fact that I did not verify.

Each `path:line` of the UI is for `main` at `694a414`. The colour names (`--dim`, `--st-question`, ...) are the CSS names of today (`ui/src/app.css:3-28`).

## 1. The operator question dialog

**Purpose.** An agent that needs the operator calls `ask_operator`. The app keeps each question, shows them in a dialog with their context, and sends the choice or the text of the operator to the agent. It replaces the amber request row of the app bar (`ui/src/lib/components/TopStrip.svelte:94-112`) and its "Done" button.

**Data (T-31 C.3).** A question has `subject` (1 to 80 characters, one line), `context` (0 to 2,000 characters: paragraphs and `code`), `choices` (0 to 6, each 1 to 80 characters), `allow_text` (true when there is no choice), `task` (optional), `asked_at`, `state` (`open`, `discussing`, `answered`, `closed`, `withdrawn`; `closed` = the operator closed it with no answer, `withdrawn` = the agent closed it). An employee can have 3 open questions. A call with the subject of an open question updates it. The queue is stored: a restart keeps it. The agent can withdraw its question (`withdraw_question`). A CLI permission prompt (status `question`) is an item of the same queue that only opens its terminal and never answers: **DECISION (operator, 2026-11-24)**, G6 and Ines Q2.

**Delivery (T-31 A.4 to A.7).** A message to an agent goes in at once, also while it works (**DECISION (operator, 2026-11-24)**, G0), with one exception for Claude (T-31 A.4): Codex gets it in its terminal at once (the paste); a working Claude gets no paste, and the message goes into its turn at its next tool call (the hook path, A.7), or at the end of a turn with no tool call. A message waits only in `question`, `starting`, `stopped`, or while the operator has unsent text in that terminal (a draft; for a working Claude a draft does not hold the hook path). A CLI that fails probe P8 keeps the delivery at the end of the turn (G3). No limit holds a message (T-31 A.8). The screen texts of a message that waits are in 1.2.

### 1.1 The announcement

The dialog does not open by itself: **DECISION (operator, 2026-11-24)**, Ines Q1. Reason: a dialog that opens while the operator types in a terminal takes the keys, and `Enter` can send a wrong answer.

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

- Line 1, 11 px `--dim`: floor · project · task. The task ID shows with the project name, because task IDs are for each project (T-31 B.4). A click on the task opens it.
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

A message of the operator goes in at once (Codex: into the terminal; a working Claude: at its next tool call), except in these cases. Then the detail says why, and the tab of the employee shows the mark of a waiting message (`msg`, `Tabs.svelte:60-69`) with the same text in its tooltip:

| Case (T-31) | Text in the tooltip of `msg` (and in the detail, with the name) |
|-------------|----------------------------------------------------------------|
| A draft in that terminal, and the agent is not a working Claude (A.6) | "Waits: you have unsent text here." |
| A working Claude (A.4, A.7): the message goes in at its next tool call | "Waits for its next tool call." The mark goes when the hook delivered it. A turn with no tool call gives it at its end. |
| A CLI that has not passed probe P8 works (OpenCode today; A.7) | "Waits for the end of the turn." |
| The agent shows a prompt (`question`) or starts (`starting`) | "Waits: <name> shows a dialog." / "Waits: <name> is starting." |
| A long message that a dialog stopped while it was pasted (T-31 A.5 step 5): a part is in the input box and was not sent | "A message is in the input box; it was not sent." The `draft` mark is on as well. The app does not paste it again: the operator sends the text with Enter, or deletes it and clicks `draft`. |
| No live session (`stopped`) | "<name> has no live session. The answer waits until it starts." The detail adds `Start <name>`. |

### 1.3 Talk about it

1. The operator clicks `Talk about it`.
2. The dialog closes. The tab of the employee opens.
3. The app sends `Let's talk about "<subject>". Explain it to me.` as operator input, by the delivery of each message (T-31 C.3): to Codex by the paste, at once, also while it works; to a working Claude by the hook path, at its next tool call (no write into its terminal). It waits in the cases of 1.2.
4. The state becomes `discussing`. The question stays in the dialog, so the operator can answer it later. The agent can also ask again with the same subject.

When the text waits, a toast says why: the title "Your message to <name>" and, as its body, the text of the table of 1.2, for example "Waits: you have unsent text here." (the one wait text of T-31 A.6). The typed text of the operator stays in the box.

### 1.4 States

| State | What the operator sees |
|-------|------------------------|
| Empty | No button in the app bar. `Ctrl+Shift+Q` opens the dialog with "No question waits." and `Close`. |
| Loading | The list shows the stored items at once; no spinner. |
| Error | `Send` fails: "The answer did not go: <reason>." in `--danger` under the buttons; the text stays in the field. A 4th question of one employee is refused to the agent by the tool (T-31 C.3); the operator sees nothing. |
| `question` | A CLI prompt is a row with `CLI` and `Open the terminal`. |
| `stopped` | The asker has no live session: the text of 1.2 and `Start <name>`. |
| Withdrawn | The agent withdrew the question while the dialog shows it: the detail shows "<name> withdrew this question." for 2 s, then the next item. |

### 1.5 The loop signal

No limit holds a message (T-31 A.8). When two employees send each other more than 8 plain messages in 5 minutes, or one sends more than 30 in one hour to the other, the app sends the operator the notice `loop_suspected`, one time for each pair and hour:

- A toast that stays until a click or `×`: "<name A> and <name B> exchanged <n> messages in <m> minutes. The Efficiency Officer checks it." with `Open <name A>` and `Open <name B>`. It has the rank of an information toast: it never pushes a question toast out.
- One row in Team activity, in `--st-question`: "Possible loop: <name A> ↔ <name B>, <n> messages."

### 1.6 Acceptance test

1. An agent calls `ask_operator` with a subject, a context and 3 choices. The app bar shows "1 question: <name> (<role>)" in amber, and the button pulses. A toast shows. No dialog opens.
2. Type in the terminal of another agent while the question comes. The keys go to that terminal.
3. Click the button. The dialog shows the subject, the context and the 3 choices.
4. Click the second choice and type "and keep the border". Press `Ctrl+Enter`. "Sent to <name>." shows. The agent gets `Answer to your question "<subject>": <choice 2>. and keep the border` and acts on it: a Codex agent at once, also while it works; a working Claude agent at its next tool call.
5. Let 2 agents of 2 floors ask. The button says "2 questions". The row of the other floor shows its floor and project.
6. Restart the app. The open questions are still in the dialog.
7. Click `Talk about it` on a question of a working Codex agent. Its tab opens, and its terminal shows `Let's talk about "<subject>". Explain it to me.` at once. The row shows `discussing`. Do the same for a working Claude agent: its terminal shows nothing at once; the tab shows `msg` with "Waits for its next tool call.", and the agent gets the text at its next tool call.
8. Type a text in the terminal of an idle agent and do not press Enter. Click `Talk about it` on its question. The toast says that the message waits because of the unsent text; the tab shows `msg` with "Waits: you have unsent text here." Your typed text is still in the box. Press Enter on your text: the message goes in after it.
9. Make a CLI ask for a permission. The dialog has a row `CLI` with the last lines of its terminal. `Open the terminal` opens its tab. A message for that agent waits until you answer the prompt.
10. The agent withdraws a question. It leaves the dialog.
11. `Close it` → `Sure?`. The question leaves the dialog, and the agent gets "The operator closed your question … with no answer."
12. Let two test agents send each other 9 messages in a few minutes. Each message arrives. The loop toast and its Team activity row show one time.

## 2. The CLI and the model of each employee

**Purpose.** The operator sees the CLI and the model of each employee with no click. Today only the bar of the selected employee shows them (`ui/src/lib/components/EmployeeBar.svelte:59-62`).

**Data (T-31 C.4).** At each start the app stores the `cli`, `model` and `effort` that it gave to the CLI; `SessionView` and `org_chart` carry them. The UI shows the values of the session, or of the employee file when no session exists, with "default" for a null model. The model that a live session really runs is reported by Claude and Codex (T-31 C.4, PROBED in the TUI after P5): Claude gives `model` in `SessionStart`, Codex in each event. The app stores it as `reported_model` and shows it in place of "configured". OpenCode: NOT TRACED (probe P8 step 7).

**The text.** `<CLI> · <model>`: "Claude · default", "Codex · gpt-6-luna", "OpenCode · zai/glm-5". The CLI name has the colour of today: Claude `#ff9a62`, Codex `#7dbcff`, OpenCode `#c3a3ff` (`EmployeeBar.svelte:195-205`). The model is `--dim`. The effort, when there is one, follows the model: "Claude · opus · high".

- Which model shows (T-31 C.4):
    - A live session with a `reported_model` (Claude after `SessionStart`, Codex after its first event): that model, with no extra word. The tooltip says "Model reported by <CLI>." When it differs from the employee file, the tooltip adds "Configured: <model>."
    - No reported model (OpenCode, a session before its first event, or no live session): the model of the session or of the employee file, and the tooltip "Configured model. The CLI can use another one after /model." This is the word "configured" of T-31 C.4.
    - An operator `/model` in a Claude or Codex session: the line shows the new model at the next event that reports it (NOT TRACED: that `SessionStart` fires again after `/model` for Claude; P8 step 7).
- Today `modelDisplay` gives "<model> (floor default)" and "CLI default" (`ui/src/lib/models.ts:127-134`). Keep "(floor default)" when the floor default fills the model, because it tells the operator where the value comes from: **DECISION (operator, 2026-11-24)**, Ines Q3. Use "default" (T-31) in place of "CLI default".

**Where.** The second line in each session tab: **DECISION (operator, 2026-11-24)**, Ines Q4, with the check of 7 tabs at 1280 px (step 5 of the test).

| Place | What shows | Size |
|-------|-----------|------|
| Session tab (`Tabs.svelte:45-46`) | Under the name, a second line `<CLI> · <model>`. | 10 px, `--dim`, ellipsis inside the tab. The tab row is 33 px high (`Tabs.svelte:105`); 12 px + 10 px fit. NOT TRACED: measured in the real app. |
| Org chart card (`ui/src/lib/components/HierarchyChart.svelte:60-72`) | A new line between the role and the status line: `<CLI> · <model>`. | 11 px, ellipsis inside the card of 160 px (`HierarchyChart.svelte:245`). |
| Office (the room) | The hover title of each character: "<name>, <role>, <status>. <CLI> · <model>" (today "<name>, <role>, <status>", `ui/src/lib/components/OfficeRoom.svelte:194`). The name tag does not change: it stays short. | — |
| Roster row (`ui/src/lib/components/Roster.svelte:37-43`) | After the name, a short CLI chip (`CL`, `CX`, `OC`, 10 px, border 1 px in the CLI colour), then the model in 11 px `--dim`. The model hides when the row is narrower than 260 px; the chip stays. | — |
| Employee bar | No change. | — |

**States.** Empty: an employee with no model shows "default". `stopped`: the values of the employee file. A live session: the reported model when there is one, else the values that the app gave at its start.

**Acceptance test.**

1. Open a floor with a Claude employee with no model and a Codex employee with the model `gpt-6-luna`.
2. The session tabs, the org chart cards and the roster show "Claude · default" and "Codex · gpt-6-luna".
3. Hover the character of the Codex employee in the room. The title has "Codex · gpt-6-luna".
4. Start the Claude employee. After its session starts, its tab shows the model that Claude reported (for example "Claude · claude-haiku-5-5"), and the tooltip says "Model reported by Claude." Hover the tab of a stopped employee: the tooltip says "Configured model. The CLI can use another one after /model."
5. Make the window 1280 × 800 and open 7 session tabs. Each tab shows its name and the line `<CLI> · <model>`, cut with an ellipsis when it is long; the tab row stays 33 px high, and no text overlaps.
6. Change the Claude employee to Codex in its form and start it. Its tab shows "Codex", and a fresh session starts, not a resume (T-31 C.4).

### 2.1 The online tools of the account, for each employee (G13)

**Purpose.** A Codex employee can get the plugins and apps of the ChatGPT account, and a Claude employee the claude.ai connectors (T-31 G13). These tools act outside the floor (mail, documents, calendars), and the permission rules of the app do not know them. They are off for each employee by default, and the operator turns them on for one employee: **DECISION (operator, 2026-11-25)**, item 6, option B.

**Data** (W spec C.6; agreed with Viktor, 2026-11-25; the P6d result of T-85 is in C.6 after T-87). A field of the employee file, `account_tools` (`true` or `false`; missing = `false`). With `false`:

- Codex starts with `-c features.apps=false -c plugins._default.enabled=false` (PROBED, P6d). The MCP servers of the operator's Codex config stay. The limit: an operator plugin with no `enabled` line in its `config.toml` goes off too; a line `plugins.<name>.enabled = true` keeps it on. The setting text says it.
- Claude starts with the variable `ENABLE_CLAUDEAI_MCP_SERVERS=false` (PROBED, P6d). It turns off only the claude.ai connectors; the operator's own MCP servers, the plugin servers and the `.mcp.json` of the project stay.

With `true`, the start is as today. Web search is not an account tool and stays on (Viktor). A change applies at the next start; `SessionView` carries the value given at the start of the session, as `cli` and `model`. The Floor Manager has them off at all times, with no setting.

**Where the operator sets it: the employee form** (`ui/src/lib/components/EmployeeForm.svelte`), under the row "Model / Effort" (`:174-192`), because it belongs with the CLI.

```
| Model                     | Effort            |
| [ floor default        v] | [ default      v] |
|                                               |
| [ ] Online tools of your account              |
|     Lets <name> use the connectors of your    |
|     claude.ai account (mail, documents,       |
|     calendars). They act outside the floor,   |
|     and Agent Tower does not check them.      |
```

- A checkbox, default not checked, label "Online tools of your account" (13 px, `--text`).
- The help line under it (12 px `--dim`) follows the CLI of the form:
    - Claude: "Lets <name> use the connectors of your claude.ai account (mail, documents, calendars). They act outside the floor, and <NAME> does not check them."
    - Codex: "Lets <name> use the plugins and apps of your ChatGPT account. They act outside the floor, and <NAME> does not check them. While it is off, a plugin of your own Codex config stays on only with the line `enabled = true`."
    - OpenCode: the checkbox is disabled, with "Not checked yet for OpenCode." (NOT TRACED: probe P6d gets an OpenCode step after the Z.AI reset, Viktor). If that step finds no account tools, the text becomes "OpenCode has no online tools of an account."
- When the operator checks it, a box shows under the help line, border 1 px `--st-question`: "<name> can then send your floor's tasks and messages to these services." `Save` keeps the change; no other step.
- With a live session, one line under the box: "It applies at the next start of <name>."
- A change to true is a raise (G12, test R-6): the operator makes it in this form. A change to true by the Floor Manager is a proposal that the operator accepts in this form, as a policy raise (section 3, "A raise of a permission policy"). A change to false applies at once, with no question (agreed with Viktor).

**How the screen shows that it is on.** Only when it is on; off is the default and shows nothing.

| Place | Mark |
|-------|------|
| Session tab, second line (section 2) | `<CLI> · <model> · online`; the word `online` in `--st-question`. |
| Org chart card (`HierarchyChart.svelte:60-72`) | A chip `online` (the `n-chip` style, `:67-71`), in `--st-question`, on the line of the CLI and the model. |
| Roster row | No mark: the row has no room. The tooltip of the CLI chip says it. |
| Tooltip of each mark | "Online tools of your account are on for <name>." |

**States.** Empty: off, no mark. A stopped employee with the setting on: the marks show (the setting is of the employee). A session that started before the change: the tooltip adds "Since the last start of <name>." until the next start, because the session runs with the old value (`SessionView` carries the value of the start, Viktor).

**Acceptance test.**

1. Open the form of a Claude employee. "Online tools of your account" is not checked. Start it: `/mcp` in its terminal lists no claude.ai connector, and your own MCP servers are still there.
2. Check it. The box "… can then send your floor's tasks and messages to these services." shows. Save. The tab shows `· online`, and the org chart card shows the chip `online`.
3. Restart the employee: `/mcp` lists the claude.ai connectors too.
4. Open the form of an OpenCode employee: the checkbox is disabled, with its line.
5. Ask the Floor Manager to turn it on for another employee: a proposal shows (section 3), and nothing changes until you accept it.

## 3. The Floor Manager

**Purpose.** A helper that changes the floor itself (the look, the teams), at any time. It is outside the hierarchy. It does not touch the project (T-25).

**Data (T-31 C.2).** One session for the floor, not for each project. Slug `floor-manager` (reserved). Not an employee file, not in `org_chart`, no manager, no reports. Only the operator talks to it. It can resume. It edits the team of the active project tab (its tools take a project; the UI gives it the active one). The operator picks its CLI; the choice is saved in the config file of the app (`programs.toml` in `~/.config/dev.agenttower.app/`, one key for each floor, so an agent cannot change it) and can be changed: **DECISION (operator, 2026-11-24)**, G4. On a new floor, the setup agent makes the team first; after the setup, the Floor Manager takes its place (T-31 B.5).

**How the operator opens it.** Three ways, with the same result:

1. The button in the floor header. It takes the place of the setup button of today (`ui/src/lib/components/OfficeHeader.svelte:35-47`). On a floor with no team, it is the green primary button `Set up the floor`, and it starts the setup agent as today. After the setup, it is the ghost button `Floor manager`.
2. The item `Floor manager…` in the floor menu of the app bar (the "Floors" list of today), so that the operator can open it in each layout.
3. `Ctrl+Shift+M` (caught in the capture phase).

A click opens its tab. If it has no live session, the click starts it, or resumes it, with the saved CLI. With no saved CLI, the CLI picker opens first.

**The CLI picker.** A modal, 440 px wide, with the rules of `modal.ts`.

```
+--------------------------------------------------+
| Which CLI runs the Floor Manager?                |
|                                                  |
| (o) Claude                                       |
|     Claude: cannot read the project, and has no  |
|     tool to change files.                        |
| ( ) Codex                                        |
|     Codex: cannot read the project files or      |
|     change the rules of the app.                 |
| ( ) OpenCode                                     |
|     OpenCode: cannot read the project or change  |
|     the rules of the app.                        |
|                                                  |
| Saved for this floor. You can change it in the   |
| menu of its tab.                                 |
|                        [Cancel] [Start]          |
+--------------------------------------------------+
```

- The lines under each CLI are the lines of T-31 C.2 (the table "Line in the picker"), 12 px `--dim` (T-123: what each CLI can and cannot read):
    - Claude: "Claude: has no tool to read or change files. It cannot read the project or your home folder."
    - Codex: "Codex: has a shell and the network. It cannot read the project or your home folder. It can read the system folders (/usr, /etc)." (P6b and P6c passed for Codex, T-61, T-77: the Codex Floor Manager starts with the online tools of the ChatGPT account off.)
    - OpenCode: "OpenCode: has a shell and the network. It cannot read the project or your home folder. It can read the system folders (/usr, /etc)."
- When the file system view of the app does not work on this machine (`bwrap` fails or is missing), Codex and OpenCode are disabled with the line "Not available on this computer: it has a shell, and the file system view needs a working bwrap." in `--st-question`. DECISION (Maya for the operator, 2026-12-02): the app refuses their start too. Claude stays active.
- A CLI that is not installed (the programs check of Settings, `ui/src/lib/components/ProgramsPanel.svelte`) is disabled, with the line "Not installed."
- The first selection is the floor default CLI when there is one, else Claude.
- `Start` saves the choice and starts the session. `Cancel` closes the picker and starts nothing.
- The menu of its tab (right-click) has `Change the CLI…`. It opens the same picker with the button `Save`. The new CLI applies at the next start. If the session is live, the picker adds the line "It applies at the next start." and the button `Save and restart`, with the "Sure?" step.

**The tab.** The first tab of the session row, left of the employee tabs, with a gap of 8 px and a line of 1 px `--line` after it. Text "Floor manager" (during the setup of a new floor: "Setup", as today, `Tabs.svelte:19`). Its second line is its CLI (section 2). It shows the status dot, "asks" and "draft" as each tab. It is the same tab in each project of the floor.

Above its terminal, one line of 24 px, 12 px `--dim`: "The Floor Manager changes the floor and the team of <project>. It does not touch the project files." `<project>` is the name of the active project tab; a switch of the tab changes the name and the team that it edits.

**The first start of a Claude Floor Manager** (T-31 C.2, PROBED in T-61). Its private Claude config is new, so Claude asks its startup questions (the theme, the security notes, the trust of the start folder, the imports of `CLAUDE.md` files; at the next start one more). The app answers none of them (spec 4.2). So at the first start, the line above its terminal is "The first start of Claude asks a few questions. Answer them here." in `--st-question` in place of the line above. It goes back to the usual line after the first turn of the session. A Codex Floor Manager asks the trust of the hooks of the app one time in its tab, as each Codex session (spec 4.2); no new line.

It is not in the roster, not in the org chart, and not in the room.

**A raise of a permission policy.** The Floor Manager can propose a policy with fewer prompts for an employee (for example `read_only` to `edit_in_worktree`). The app stores it as a proposal (T-31 C.2). The operator sees:

- A toast "The Floor Manager proposes: <name> (<project>) gets "<new policy>" (now "<old policy>")." with `Review`. It stays until a click or `×`.
- `Review` opens the employee form of that employee, with a box at the top, border 1 px `--st-question`: "Proposed by the Floor Manager: <old policy> → <new policy>." and `Accept` and `Refuse`. `Accept` has the "Sure?" step.
- A lower policy applies with no question and no box.
- A change of the manager or of the role text of an employee that exists is a proposal too (T-123). The same box has one line for each part: "Proposed by the Floor Manager: manager <old name> → <new name>." ("no manager" when there is none), and "Proposed by the Floor Manager: role text changed." with a closed details block "The new role text" that shows the full new text. A new employee gets its manager and its role text at once.
- The Floor Manager cannot change or remove `ceo` and `pm`. The tools answer: "Refused: the Floor Manager cannot change or remove "ceo" and "pm". The operator changes these two in the employee form."

**States.**

| State | What the operator sees |
|-------|------------------------|
| Empty (new floor) | The only tab is "Setup". The floor header shows `Set up the floor`. |
| Loading | `starting` in its tab. |
| Error | A failed start: the toast of today for a failed start. |
| `question` | Its tab is amber with "asks", and the CLI prompt is a row of the question queue (1.2). It cannot call `ask_operator` (T-31 C.2). |
| `stopped` | Its tab shows `x`, as a stopped tab today (`Tabs.svelte:81-90`). The button `Floor manager` resumes it. |

**Acceptance test.**

1. In a floor with a team and no saved Floor Manager CLI, click `Floor manager` in the floor header. The CLI picker opens, with one line for each CLI. Choose Codex and click `Start`. Its tab opens at the left of the session row, and a Codex session starts.
1a. The picker line of Codex is "Codex: cannot read the project files or change the rules of the app.", with no warning about online tools; in the Codex Floor Manager, `/mcp` lists only `codex_tui` (the local tools of the Codex TUI) and `tower` (T-31 C.2). Choose Claude in a second floor: the line above its terminal says "The first start of Claude asks a few questions. Answer them here." Answer them; after the first turn the usual line is back.
2. Ask it: "Add a QA Engineer under the PM of this project." The roster and the org chart of the active project show the new employee. Another project does not.
3. Ask it to read `src/main.rs`. It cannot. No file is read.
4. Ask it to give the QA Engineer the policy `edit_in_worktree`. The toast of the proposal shows. `Review` → `Accept` → `Sure?`. The employee form shows the new policy.
5. Right-click its tab → `Change the CLI…`. Choose Claude → `Save and restart` → `Sure?`. A Claude session starts. Restart the app: `Floor manager` starts Claude with no picker.
6. Open the floor menu: the item `Floor manager…` is there. Press `Ctrl+Shift+M`: its tab is active.
7. Switch to another project of the floor. The same Floor Manager tab is there, and the line above its terminal names the other project. Ask it to list the team: it lists the team of that project.
8. The Floor Manager is in no org chart card, no roster row and not in the room.

## 4. The Efficiency Officer

**Purpose.** A default employee of each new team. It reports to the CEO, and it checks that the work goes on without waste and that nobody is stuck (T-25).

**Data (T-31 C.5).** Slug `efficiency-officer`, role "Efficiency Officer", manager `ceo`, policy `read_only`, and the field `staff = true` in its employee file. The setup agent puts it in each new team. It can be removed. An imported team keeps it if the source team has it. The app gives it a check task when a task has no event for `stuck_hours` (default 4), when a message waits more than `waiting_minutes` (default 20), at the 3rd repair round of a task, or at a loop signal (1.5). The numbers: **DECISION (operator, 2026-11-24)**, G5.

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
5. Make a new project with "Import the team of <first project>". Its team has the Efficiency Officer too.

## 5. Project tabs and "New project"

**Purpose.** One floor holds several projects of the same repository. Each project has its own team, sessions, tasks, reports, questions, worktree and branch, so new work starts with fresh sessions and a clean board (T-25).

**Data (T-31 B.3 to B.8).**

- Each project has its own team (its own employee files); "New project" can import the team of an earlier project: **DECISION (operator, 2026-11-24)**, G1.
- Each project has a worktree `.swarm/projects/<slug>/worktree/` and a branch `project/<slug>`, made from a `base_branch` (default: the branch of the main checkout). Its agents edit and commit there with no prompt: **DECISION (operator, 2026-11-24)**, G2.
- A project has `slug` (`[a-z0-9][a-z0-9-]{0,39}`), `name` (1 to 40 characters), `created_at`, `state` (`active` or `archived`), `branch`, `base_branch`. The first project of each floor has the slug `main` and the name of the floor.
- No delete in V1.0. "Archive" needs all sessions of the project stopped and no uncommitted change in its worktree. "Restore" brings it back. The last active project cannot be archived.
- `project_merge` merges the project branch into its `base_branch`; `project_update` merges the `base_branch` into the project branch. The PM, the CEO and the operator can run them.
- Task IDs are for each project. The app keeps the active project of each floor in its config file (`programs.toml`).
- A floor with no git (or a detached HEAD, or no commit): the projects have no worktree and no branch, and they share the floor folder.

### 5.1 The tabs

In the app bar, right of the floor name, because the project changes the whole screen under it: the session tabs, the roster, the room, the org chart, the team activity and the task board.

```
+------------------------------------------------------------------------------------------+
| AGENT TOWER | Demo Tower v | Demo Tower | Billing (*)1 | + New project |     [Settings]    |
+------------------------------------------------------------------------------------------+
```

| Part | Size and style |
|------|----------------|
| Tab | Height 22 px, padding 0 10 px, 12 px. Max width 180 px; the name is cut with an ellipsis. The tooltip has the full name, the branch `project/<slug>` and "merges into <base branch>" (no branch line on a floor with no git). Gap 2 px. |
| Active tab | Background `--panel-2`, bottom border 2 px `--accent`, bold. |
| Other tab | Transparent, `--dim`; hover `--text`. |
| Attention mark | On a tab that is not active, with an open question or a CLI in `question`: a dot of 6 px `--st-question` and the count, 11 px, left of the name. The active project shows its attention in the app bar. |
| `+ New project` | Ghost button, 22 px, 12 px `--dim`. |
| Too many tabs | The last tabs go into a menu `▸ <n> more`. The active tab always shows. |

- A click on a tab switches the project. `Ctrl+Shift+PageDown` and `Ctrl+Shift+PageUp` go to the next and the previous tab. The sessions of the other project keep running.
- After a restart, the active project of each floor is the one of before.
- Outside its project, a task ID shows with the project name: "Billing · T-4" (toasts, the question dialog, the team activity of another project).

The menu of a tab (right-click). `F2` renames the focused tab. `Merge into <base branch>` and `Update from <base branch>` are in this menu only; the task board has no button for them: **DECISION (operator, 2026-11-25)**, item 2.

| Item | Action and rules |
|------|------------------|
| `Rename` | An edit field in the tab: `Enter` saves, `Esc` cancels. The slug and the branch do not change. |
| `Merge into <base branch>` | Runs `project_merge` after the "Sure?" step. Success: the toast "Merged Billing into main." Refused: the toast stays and gives the reason of T-31 B.8 (uncommitted files with their list, the main checkout not on the base branch, changes in the main checkout, a conflict with its files, or changes under `.swarm/`) and `Copy the list`. For changes under `.swarm/` the text is "The branch changes files under .swarm/ (for example the team files). Only you and the Floor Manager change them." with the list of files (gate T-53 finding 2; T-31 B.8 step (c2)). Not on a floor with no git. |
| `Update from <base branch>` | Runs `project_update` after the "Sure?" step. Disabled while a session of the project is `working` ("Wait until no agent of this project works."). A conflict: the toast lists the files, and says "An agent of this project can do the merge in its worktree." Not on a floor with no git. |
| `Open the folder` | Opens the project worktree (or the floor folder with no git) in the file manager. |
| `Archive` | The "Sure?" step. Disabled while a session of the project is live ("Stop the sessions of this project first."), with uncommitted files in its worktree ("Commit or remove the changes in its worktree first."), and for the last active project ("A floor needs one active project."). |

The same refusal text for changes under `.swarm/` shows when the operator merges a task of the mode `own` on the task board (`task_merge`, T-31 B.8). The refusal of the agent tool `commit` is an answer to the agent, not a screen.

### 5.1a The worktree of a task, on the task board

The agent that makes a task chooses where it works (`worktree` of `task_create`: `project` or `own`, T-31 B.7). The operator sees the choice and does not change it: **DECISION (operator, 2026-11-25)**, item 1.

- `project` (the default: the task works in the project worktree): the card shows no mark. Most tasks are this case, so a mark would be noise.
- `own` (a task worktree and branch): the card shows the chip of today (`ui/src/lib/components/TaskBoard.svelte:241-243`, style `:566-575`), with the text `own` in place of `branch`. Its tooltip: "Own worktree and branch: <branch>. It merges into project/<slug>."
- The task detail (`TaskDetail.svelte`) shows one line under the title, 12 px `--dim`: "Worktree: the project worktree" or "Worktree: its own, on <branch>".
- An `own` task shows `Merge` on the task detail as today; its refusal texts are the ones of 5.1 (also for changes under `.swarm/`).

Acceptance test: (1) Ask the PM to make a small task and a risky task with its own worktree. The small task has no mark; the risky task has the chip `own`, and its tooltip names the branch. (2) Open each task: the line "Worktree: …" says the same. (3) The task detail has no control to change it.

### 5.2 The dialog "New project"

A modal, 440 px wide.

```
+--------------------------------------------------+
| New project in Demo Tower                        |
|                                                  |
| Name                                             |
| [ Billing                                      ] |
| Folder: .swarm/projects/billing/                 |
| Branch: project/billing, from main               |
|                                                  |
| Team                                             |
| (o) Import the team of [ Demo Tower        v ]   |
| ( ) Start with the setup agent                   |
|                                                  |
| New sessions. The board, the reports and the     |
| questions start empty. No session starts now.    |
|                                                  |
|                         [Cancel] [Create project] |
| ------------------------------------------------ |
| ARCHIVED PROJECTS                                |
|   Old login                           [Restore]  |
+--------------------------------------------------+
```

- The focus starts in the name field. `Create project` is disabled while the name is empty.
- The folder line and the branch line show the slug while the operator types (11 px `--mono` `--dim`). The slug is the name in lower case, with each run of other characters as `-`, at most 40 characters. The base branch is the branch of the main checkout now (T-31 B.5).
- A floor with no git: the branch line is replaced by one line in 11 px `--st-question`: "Projects share the folder: this floor has no git, so the agents of all projects edit the same files." (T-31 B.4; gate T-53, minor list).
- Errors under the name field, 12 px `--danger`: "A project with this name exists." (the same slug) and "Use at least one letter or digit."
- "Team": the list has each project of the floor, active and archived, the active project first and selected. The import copies the employee files of that project (roles, hierarchy, CLI, model, policy). It copies no session, task, message or report (T-31 B.5).
- "Start with the setup agent": the project starts with the setup agent only; it makes the team. The tab "Setup" shows, as on a new floor.
- After `Create project`: the dialog closes, and the new tab is active. With an import, the roster shows the imported team, all `stopped`, and the terminal area shows "No live session" (`Tabs.svelte:94`). With the setup agent, the floor header shows `Set up the floor`.
- "Archived projects" shows only when there is one.

### 5.3 An existing floor: the move to projects

The first open of a floor of today moves its files into the project `main` (T-31 B.10). It makes the branch `project/main` at the HEAD of the main checkout. So uncommitted changes of the operator in the main checkout are not in the new worktree, and they block each later merge (gate T-53 finding 5).

- With no uncommitted tracked change outside `.swarm/`: no dialog. One toast, 10 s: "<floor> now has projects. Your tasks and reports are in the project "<floor>"."
- With such changes: before the move, a modal, 480 px wide:

```
+------------------------------------------------------+
| Commit your changes first                            |
|                                                      |
| <NAME> gives this floor projects. The project        |
| "Demo Tower" starts from your last commit. These     |
| changes are not in a commit:                         |
|                                                      |
|   M src/main.rs                                      |
|   M ui/src/app.css                                   |
|   ... and 4 more                                     |
|                                                      |
| Commit or stash them, then click "Check again".      |
| If you continue, the agents do not see them.         |
|                                                      |
| [Copy the list]  [Continue without them]             |
|                                       [Check again]  |
+------------------------------------------------------+
```

- The list shows at most 8 lines, in 12 px `--mono`, then "... and <n> more". `Copy the list` copies all of them.
- The focus starts on `Check again`. It reads the changes again; with none left, the dialog closes and the move runs.
- `Continue without them` has the "Sure?" step. The move runs; the changes stay in the main checkout.
- `Esc` closes the dialog and the floor does not open. Its row in the floors list stays.
- The move waits for this dialog: nothing moves before it (T-31 B.10: `floor_open` returns the list; `Continue without them` opens with the flag `migrate_with_changes`).

### 5.4 A new floor

The app makes the project `main` with the name of the floor (and its branch and worktree, on a floor with git). The only tab of the session row is "Setup" (section 3). `+ New project` is disabled until the team exists; tooltip "Set up the floor first."

### 5.5 States

| State | What the operator sees |
|-------|------------------------|
| Empty | A floor always has one active project. A project that starts with the setup agent has no team yet: the roster shows "No team yet. The setup agent makes it." |
| Loading | After a switch, if the data takes more than 300 ms, a spinner of 12 px in the new tab. `Create project` shows "Creating…" while the app makes the branch and the worktree. |
| Error | The project folder or its worktree is missing: the tab shows `!` in `--danger`, and the work area says "The folder .swarm/projects/<slug>/ is missing." `Create project` fails (for example git refuses the branch): the error text under the buttons, and nothing is made. |
| `question` | The attention mark on the tab. |
| `stopped` | A project with no live session has no mark. |

### 5.6 Acceptance test

1. Open the floor of today. One tab with the name of the floor shows, with all the tasks and reports of before.
1a. Do the same with an uncommitted change in a tracked file of the floor. The dialog "Commit your changes first" lists the file. Commit it and click `Check again`: the move runs, and the toast says that the floor now has projects.
2. Click `+ New project`, type "Billing". The lines say `.swarm/projects/billing/` and `project/billing, from main`. Keep "Import the team of <first project>". Click `Create project`.
3. The tab "Billing" is active. The roster shows the same roles, all `stopped`. The board is empty.
4. In "Billing", change the role text of one employee. In the first project, that employee did not change.
5. Start the CEO of "Billing" and give it a request. A fresh session starts in the worktree of "Billing". A task shows in "Billing" and not in the first project. Its report is in `.swarm/projects/billing/reports/`.
6. In the first project, an agent asks a question while "Billing" is active. The first tab shows the dot and "1".
7. Press `Ctrl+Shift+PageUp`. The first project is active. The CEO of "Billing" still runs.
8. Right-click "Billing" → `Merge into main` → `Sure?`. The toast says "Merged Billing into main." Right-click the first tab → `Update from main` → `Sure?`: the work of "Billing" is in the first project.
9. Restart the app. The active project is the same as before.
10. Make a second new project with "Start with the setup agent". Its only tab is "Setup", and the roster says "No team yet. The setup agent makes it."
11. Stop the sessions of "Billing" and commit its changes. `Archive` → `Sure?`. The tab goes away, and the folder and the branch stay. `+ New project` lists it under "Archived projects". `Restore` brings it back.
12. On a floor with no git, `+ New project` shows "Projects share the folder: this floor has no git, so the agents of all projects edit the same files." and no branch line. The tab menu has no `Merge` and no `Update`.

## 6. Agreed with Viktor

All names, states and texts of this note are the ones of the W spec on `main` (after T-87), or Viktor sent them to me (messages of 2026-11-24 and 2026-11-25):

- The one wait text "Waits: you have unsent text here." for the tab and the toast (A.6), "Waits for the end of the turn." (A.7), and "Waits for its next tool call." for a working Claude (A.4, A.7; the same text in T-31 A.7, after the check T-72).
- "A message is in the input box; it was not sent." for a paste that the prompt gate stopped (A.5 step 5).
- `loop_suspected` (A.8).
- The team choice of "New project" and its two texts; `project/<slug>`; "Merge into <base branch>" (`project_merge`) and "Update from <base branch>" (`project_update`); the refusal of a branch that changes files under `.swarm/` (B.8 (c2)); the line for a floor with no git (B.4).
- The dialog "Commit your changes first" before the move of an existing floor (B.10).
- The setting `account_tools` and its effect for Codex and Claude (C.6, after P6d, T-85 and T-87).
- The first-start line of a Claude Floor Manager "The first start of Claude asks a few questions. Answer them here." (C.2).
- The CLI picker of the Floor Manager and its 4 lines (the Codex line with no warning about online tools: P6c passed, T-77) (C.2, the table "Line in the picker"), the CLI saved in `programs.toml`, and the team of the active project tab.
- From earlier rounds: `closed` for `Close it` (C.3), `staff = true` (C.5), the active project in `programs.toml` (B.4).

## 7. Texts

`senior-engineer` writes the final wording in the build task that shows each text (`docs/plan-v1.md` section 8.1), in the style of `docs/guide/v1-texts.md`; Maya reviews it with the task. The texts above are working texts: the button and toasts of 1.1 to 1.5, the dialog of 1.2 to 1.4, the text format and tooltip of section 2, the button, the picker, the line and the proposal box of section 3, the chip `staff`, the project tab menu and its toasts, the dialog "New project" and its errors. New in T-82: the label, the help lines, the box and the line of "Online tools of your account" (2.1), the mark `online` and its tooltip, the chip `own` and its tooltip, and the line "Worktree: …" of the task detail (5.1a). The texts that go to an agent (the answer, the close, "Let's talk about …") and the lines of the CLI picker are fixed in T-31; a change of wording there is a change of T-31.

## 8. NOT TRACED

- That the session tab of 33 px holds two lines (2).
- The model of a live OpenCode session (T-31, probe P8 step 7), and a new report after `/model` in Claude (2).
- The desk order of the room for the new employee (4).
- The programs check of Settings as the source of "Not installed" in the CLI picker (3).
- How the UI knows that `bwrap` fails (the Codex sandbox probe of today, T-31 C.2) for the picker line (3).
