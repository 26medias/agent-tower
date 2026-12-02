# Agent Tower — spec: delivery during a turn, and projects in a floor (V1.0)

Status: accepted. The build starts (order of the operator, 2026-12-01; the build order is `docs/plan-v1.md` section 8). Earlier: rework after the operator decisions on the gate T-37 (2026-11-24). Author: the tech lead. Task T-31.
Input: the issue list of the operator, word for word in task T-25; the efficiency check `.swarm/reports/T-27.md`; the gate review `.swarm/reports/T-37.md`; the operator decisions, word for word in a comment on task T-36.
The main spec is `docs/spec.md`. This file adds to it. A rule of `docs/spec.md` that this file does not name stays as it is.
The mods spec (`docs/spec.md` section 11 and `docs/ipc-mods.md`) is not changed by this file. Its effect on that spec is in section 7.

Labels: VERIFIED = read in the code (branch `main`, commit `694a414`). PROBED = a test ran on this machine; the commands are in `.swarm/reports/T-31.md`. Documented = an official doc says it; not run here. NOT TRACED = not checked; nothing is built on it.

No build of this file starts until the operator says so (the operator: "specs only"). The only build now is the V0 defect fix of task T-28 (section A.8 says what it means for T-28).

## 0. The operator decisions of the gate (2026-11-24)

Word for word: "G0: Not accepted, it delays messages. You know if they are asking a question, so that's a non issue. G1: Each project has their own, but can import previous hierarchies. G2: Each project should be in a worktree, and then yes agents within it can edit and commit straight to that worktree. G4: Why not offer which CLI to use tho? Then save as default with an option to change. L: WHy put a limit at all tho? accept all other recommendations".

| # | Decision | Where |
|---|---|---|
| G0 | A message goes into the terminal at once, also while the agent works. It waits only while the agent shows a permission prompt or a question. **DECISION (operator, 2026-11-24).** | A.4 to A.7 |
| G1 | Each project has its own team (its own employee files). "New project" can import the team of an earlier project. **DECISION (operator, 2026-11-24).** | B.3, B.5 |
| G2 | One worktree and one branch for each project. The agents of a project edit and commit in it with no prompt. **DECISION (operator, 2026-11-24).** | B.6 to B.8 |
| G3 | A CLI that fails its probe keeps the delivery at the end of the turn. **DECISION (operator, 2026-11-24)**, as recommended. | A.7 |
| G4 | The operator picks the CLI of the Floor Manager. It is saved as the default of the floor, and it can be changed. **DECISION (operator, 2026-11-24).** | C.2 |
| G5 | The trigger numbers of the Efficiency Officer. **DECISION (operator, 2026-11-24)**, as recommended. | C.5 |
| G6 | A CLI permission prompt is an item of the question queue that only opens its terminal and never answers. **DECISION (operator, 2026-11-24)**, as recommended (Ines Q2). | C.3 |
| L | No limit holds or refuses a message. A loop only makes an event for the Efficiency Officer and a signal for the operator. **DECISION (operator, 2026-11-25, G9)**: the proposal of the CEO for the question "Why put a limit at all". | A.8 |

The questions Q1, Q3 and Q4 of Ines are decided as recommended; they are in her note (`docs/design/operator-dialog-projects.md`, task T-32).

**The operator decisions of 2026-11-25.** Word for word: "accept all" (Ada's comment on T-25). It accepts Ada's 6 recommendations:

| # | Decision | Where |
|---|---|---|
| G7 | The paste during a turn is on for a CLI only after P8 passes for it: on for Codex, off for Claude (D5 below). **DECISION (operator, 2026-11-25).** | A.4, A.5, A.7 |
| G8 | A draft of the operator keeps the message out of the terminal. **DECISION (operator, 2026-11-25).** | A.6 |
| G9 | No limit holds or refuses a message (this also closes L). **DECISION (operator, 2026-11-25).** | A.8 |
| G10, D1 | Tasks work in the project worktree by default; `own` is an option. The agents choose the value, and the task card shows it. **DECISION (operator, 2026-11-25).** | B.7 |
| G11, D2 | `project_merge` by the PM, the CEO or the operator, and `project_update`; no change under `.swarm/` by a commit or a merge. The operator runs "Merge into <base>" and "Update from <base>" only from the right-click menu of the project tab. **DECISION (operator, 2026-11-25).** | B.6, B.8 |
| G12 | The team and the permission policies change only through the Floor Manager or the operator. **DECISION (operator, 2026-11-25).** | B.6 |
| D4 | The app starts each employee that has open work and no live session (T-34, T-74, on `main`); the floor setting `auto_start` is on by default. **DECISION (operator, 2026-11-25).** | spec 4.2 |
| D5 | A working Claude gets a message at its next tool call (the hook path); Codex gets the paste at once. **DECISION (operator, 2026-11-25).** | A.4, A.7 |
| G13 | The online tools of the account (the ChatGPT plugins and apps, the claude.ai connectors) are OFF by default for each employee; a setting turns them on for one employee (option B, not the recommended option A). **DECISION (operator, 2026-11-25).** | C.6 |

---

## Part A. A message goes in at once

### A.1 The request

"Messages sent to agents are queued and delivered only when that agent is idle, but that is problematic, because some messages are needed while they're still working. Send the messages, the CLIs will queue them up for delivery themselves." (T-25)

### A.2 Today (VERIFIED)

- A message for a `working` employee waits until its turn ends. Then the Stop hook gives it in a `block` answer (`deliver_at_stop`, `crates/core/src/app/bus.rs:1662`), or the paste gives it at `idle` (`deliver_pending`, `bus.rs:1594-1650`, called at `bus.rs:1851-1853`).
- The paste is one write of `ESC[200~` + text + `ESC[201~` + `\r` (spec 4.5). The rules 1 to 5 of spec 4.5 permit it only in `idle` or `done`.
- The hook program asks the app for an answer only for `Stop` (`crates/hook/src/main.rs:11`, `:78`). The receiver can answer any line that asks for it (`crates/core/src/hookrx.rs:9`, `:151-167`).
- OpenCode has no command hooks. The plugin of the app turns its events into hook payloads (`crates/core/src/adapter/opencode_plugin.js`).

### A.3 What a CLI does with text that comes during a turn

- Claude can take it into the same turn. PROBED in T-21 (Claude Code 2.1.330, a real PTY): a second prompt typed during a turn got "Done. Noted: the sky is blue." in one turn, with one `Stop` (`.swarm/reports/T-21.md` section 2.2; `docs/spec.md:182` on `main` at `c9f289e`). In other cases Claude runs it as a second turn after the `Stop` (spec 4.3, "Claude queued turn", PROBED).
- Codex steers it into the running turn (spec 4.3: "Codex steering gives 2 submits and 1 stop", PROBED).
- OpenCode: NOT TRACED.

So the operator is right: the CLIs take the text during a turn. Two dangers stay, and the design must close them:
1. **A dialog.** A paste with Enter into a permission dialog approves the action (spec 4.5 and risk 8, PROBED in Claude and Codex: the command ran). A dialog can open between the moment the app reads the status and the moment the CLI reads the bytes.
2. **A draft.** The operator can have unsent text in the input box. The text and the message become one prompt (spec 4.5 rule 4, PROBED).

### A.4 The rule

**DECISION A1 (operator, 2026-11-24, G0).** The app writes a message into the terminal at once, in `working`, `idle` and `done`. It waits only in these states:
- `question`: the agent shows a permission prompt or a question (A.5 says how the app knows it before the dialog shows);
- `starting`: a startup dialog can show (spec 4.2; the defaults of these dialogs are unsafe, PROBED);
- `stopped`: no process;
- a draft of the operator in that terminal (A.6).

**Claude in `working` is the exception (probe P8, T-60; task T-71; DECISION (operator, 2026-11-25, G7 and D5)).** Claude draws its permission dialog before the `PermissionRequest` hook gets the event, so the gate of A.5 cannot protect a paste (P8: a paste approved 25 of 50 dialogs with the gate ON). So the app never pastes into a working Claude. Each message for a working Claude goes into the turn at its NEXT tool call through the hook path of A.7 (P5 passed in the TUI), and at the end of the turn through the `Stop` block. In `idle` and `done` the paste for Claude follows the rules of spec 4.5, as today, with one exception (gate check T-72, finding 2; option (a), decision of Maya): an `idle` that came from the quiet watch after a `Stop` with the queued-turn mark (spec 4.3, the T-21 rule; not a `Stop`, a `SessionStart` or the Esc and Ctrl-C rule) does not permit a paste. A real queued turn can be quiet for 2 s, show `idle`, and then call a tool, and P8 showed that a Claude paste with Enter 3 to 17 ms after `PreToolUse` approves the command. So such a message goes by the hook path at the next tool call, or by the `Stop` block. Its cost: when that Claude really ended its work (a prompt taken into the turn, the T-21 case), the message waits for its next turn; the tab shows it, and a click of the operator on the mark pastes it (operator input, spec 4.5 rule 5). Test G-9. Codex passed P8, so the rule above applies to Codex in full.

The first-turn guard of today (no paste before the first turn of a session ends, `bus.rs:1615-1622`) changes: no paste before the first turn STARTS (the first `working`). After that the first message cannot mix with a paste.

The rules 1, 3 and 4 of spec 4.5 change to this rule. Rules 2 (one write lock for each PTY, the status read again inside the lock) and 5 (operator input has priority) stay.

### A.5 How the app knows a dialog before it shows: the prompt gate

The app cannot see the screen. It sees the hook events. The design uses one fact for each CLI, which probe P8 proved or refuted (`.swarm/reports/T-60.md`): the CLI runs its `PermissionRequest` hook, and WAITS for it, before it draws the permission dialog. **Codex 0.171.0: PROBED, it waits** (a hook of 2 s: the dialog showed 2160 ms after the event, 159 ms after the answer). **Claude 2.1.332 (the version of the P8 runs; it updated itself after P5): PROBED, it does not wait**: it draws the dialog before the hook gets the event; it waits for `PreToolUse` instead. So the gate below is for Codex; Claude in `working` gets no paste (A.4).

**DECISION A2 (operator, 2026-11-25, G7).** The prompt gate:
1. The hook program asks the app for an answer on `PermissionRequest` (today only on `Stop`). It also asks on `PreToolUse` of a tool that shows a question (Claude `AskUserQuestion` and `ExitPlanMode`; the question tool of OpenCode). The list is a constant of each adapter. **The command text of the hooks of the app does not change for this** (gate check T-72, finding 3): `tower-hook` decides inside whether it asks for a reply. Reason (P8, T-60): Codex stores the trust of a hook by its definition, so a hook that starts to answer causes no new review if its command text stays the same, and a changed text gives each Codex employee "Hooks need review" again, a startup dialog. Test G-10.
2. The app takes the write lock of that session (the lock of spec 4.5 rule 2), sets the status `question`, and notes the time.
3. If a paste was written less than `SETTLE` ago (for Codex 128 ms, measured in P8 step 3: the largest time 42.7 ms, times 3), the app waits until `SETTLE` has passed since that write. Then it answers with no decision (an empty answer). The CLI then draws its dialog as usual.
4. A paste takes the same lock, reads the status inside the lock, and writes only when the status is not `question`, `starting` or `stopped` and no draft is set. It notes the time of the write.
5. **The gate mark (gate check T-53, finding 1).** Today the paste is ONE `write_all` inside the session mutex (`crates/core/src/session.rs:5-8`, `:500-543`), and a message can have 20,000 characters (`MESSAGE_MAX_CHARS`, `bus.rs:82`). A write of that size can block while the CLI does not read, so the hook could not take the lock in time. So:
   - The hook receiver sets a per-session mark `gate_pending` (an atomic value, OUTSIDE the session mutex) at once when the event comes, BEFORE it waits for the mutex.
   - The paste writes in parts of at most 4 KB: `ESC[200~`, the text, `ESC[201~`, and the final `\r` as the last part, alone. Before each part it reads `gate_pending`.
   - If the mark is set: the paste writes `ESC[201~` if it is not written yet, writes NO `\r`, and stops. The message is not marked delivered. The text that is in the input box is a draft: the app sets the draft flag of the session, and the tab shows "a message is in the input box; it was not sent". The app does not paste that message again; the operator sends or clears the text.
   - A part that cannot be written in 2 s stops the paste in the same way.
   - So the final `\r` is never written after a dialog event came, and a second paste cannot pass the gate: it sees the mark inside the mutex.
6. **The hook program waits for the answer while the app lives.** It waits at most 20 s (under the hook time-out of each CLI: Claude 60 s by default, documented; Codex more than 90 s, PROBED in P8). The app answers after the paste stopped and `SETTLE` passed. If the connection to the app closes (the app is dead), the hook program prints nothing at once, and the CLI shows its dialog; a dead app pastes nothing.
7. So the two orders are safe:
   - The dialog event comes first: the status is `question` before the dialog exists, and no paste starts.
   - The paste comes first: the CLI cannot draw the dialog before the app answers, and the app answers only after `SETTLE`. In that time the CLI reads the pasted bytes into its input box, not into a dialog.
8. The hook program never answers "allow" or "deny". After 20 s with no answer it prints nothing, and the CLI shows its dialog; by then the paste has stopped (step 5).
9. The status leaves `question` as today (spec 4.3: the answer of the operator gives `PostToolUse`, `Interrupt`, or the 2 s quiet rule).

The value of `SETTLE` comes from probe P8 step 3 (the time from the write to the read of the bytes by the CLI, with a margin).

Other dialogs:
- A dialog that a slash command of the operator opens (for example `/model`) fires no hook. The draft flag covers it: the keys of `/model` set the flag (spec 4.5 rule 4).
- The Claude backup signal `Notification` of the kind `permission_prompt` (6 s later, spec 4.3) stays as a second source of `question`.

### A.6 A draft of the operator

**DECISION A3 (operator, 2026-11-25, G8).** While the draft flag of a terminal is set, the app does not paste into it. Reason: the app cannot read or move the text of the operator; a paste makes one prompt of the two (PROBED).
- In `working`, the message goes into the turn through the hook path of A.7 (Claude), with no write into the input box. The text of the operator stays as it is.
- Otherwise the message waits until the draft ends (`UserPromptSubmit`, or the click of the operator on the mark), as today. The tab and the toast show "Waits: you have unsent text here." (one text, agreed with Ines).
- The flag must be correct. A false "draft" (T-25 item 5) now delays messages, so its repair (task T-30) is a condition of this part.

### A.7 Each CLI, the probe, and the hook path as an extra

| CLI | Paste during a turn | The prompt gate | The hook path (extra) |
|---|---|---|---|
| Claude 2.1.331 (P5) and 2.1.332 (P8) | Taken into the turn or queued (A.3, PROBED); but a paste with Enter 3 to 17 ms after `PreToolUse` approved the command with no dialog drawn, and the message was lost (P8, gate OFF) | **P8 FAILS** (T-60): the dialog is drawn before the `PermissionRequest` hook gets the event; with the gate ON a paste approved 17 of 30 short and 8 of 20 long dialogs | `PostToolUse` `additionalContext`: **P5 passes** in the TUI (`.swarm/reports/T-35.md` section 1): the message reached the model in the same turn and Claude acted on it 2 of 2, also at the last tool call; a permission prompt and a draft did not change. In print mode a text that read as an injection was refused |
| Codex 0.171.0 | Steered into the turn (PROBED) | **P8 PASSES** (T-60): with the gate ON a paste approved 0 of 50 short and 0 of 50 dialogs of 20,000 characters (37 pastes stopped in the middle); gate OFF: 7 of 20 approved (the instrument check). The hook time-out of Codex is more than 90 s. A hook that starts to answer on `PermissionRequest` causes no new trust review if its command text stays the same | **P5 fails for "acts on it"** (T-35 section 1): the text reached the model 4 of 4, as a developer message, but Codex acted on it 1 of 4; at the last tool call of its plan it said "done" and ignored the message. The `Stop` block acted 1 of 1 (and 3 of 3 in N14) |
| OpenCode 1.19.6 | NOT TRACED | NOT TRACED: whether the plugin can hold the permission question before OpenCode shows it | `promptAsync` from the plugin during the turn: NOT TRACED (T-35 section 5: ready, runs after the Z.AI usage limit resets) |

**DECISION A4 (operator, 2026-11-25, G7 and D5).**
- The paste during a turn (A.4) is on for **Codex** (P8 passed). It is off for **Claude** (P8 failed). A CLI that has not passed P8 keeps the delivery at the end of the turn of today (G3), and its message shows "waits for the end of the turn".
- **The hook path is the delivery of a working Claude** (P5 passed; T-35 and T-71). Each message for a working Claude goes in at its next `PostToolUse`, with a draft or not. Its rules: the hook program asks for an answer on `PostToolUse` only for Claude; at most 300 ms of wait; at most 8,000 characters at one time, and a cut never splits a message; the header line of the Stop hook; marked delivered only after the answer was written; a message read and not acted on is accepted as a risk (risk 3). A turn with no tool call gives the message at its end, through the `Stop` block. While the message waits, the tab shows "Waits for its next tool call.", and the `msg` mark goes when the hook delivered it (the text of the W note, agreed with Ines).
- **Not chosen for Claude: a gate on `PreToolUse`** (P8 option (i): 0 of 70 dialogs approved, `Bash` only). It would hold every tool call of every Claude agent, hold each paste during the whole run of each tool, and need to cover each tool that can ask; a rule that releases it is NOT TRACED. Its delay to the message is the same as the hook path (the next tool boundary).
- **Codex gets no delivery at `PostToolUse`.** The text arrives but is often ignored, and a mark "delivered" would lose it. A Codex message goes by the paste of A.4 (after P8), and with a draft or a failed P8 by the `Stop` block at the end of the turn.
- For OpenCode with no paste, the plugin can give the message with `promptAsync` if P5 shows that OpenCode queues it with no abort. Until then, the end of the turn.

**Probe P8, the paste during a turn** (for `senior-engineer`, before the build of A1 for that CLI; cheapest model, lowest effort; real TUI in a PTY, with the hooks of the app):
1. Does the CLI wait for the `PermissionRequest` hook before it draws the dialog? A hook that sleeps 2 s: the dialog must show 2 s or more after the event. Also for the question tools of A.5 step 1.
2. A paste of a work message during a turn of 3 tool calls: the agent takes it (same turn or next turn), no dialog changes, and the status machine stays correct.
3. The time from the write of a paste to the moment the CLI shows the text in its input box, in 20 runs. `SETTLE` = the largest time, times 3, at least 100 ms.
4. The instrument check of the race, with the gate OFF: a paste timed 0 to 60 ms after `PreToolUse` of a tool that needs a permission. Record how often the paste answers the dialog. Then with the gate ON: 50 runs; the paste must never answer the dialog, and the dialog must still show. Repeat both with a paste of 20,000 characters (the largest message), so that the write is slow.
5. Codex: the operator trusts the hooks of the probe one time with `/hooks` (spec 4.2). No flag that skips the trust. Codex stores hook trust by slot, for example `/<session-flags>/config.toml:<event>:0:0`, the same keys as the hooks of the app (T-35 section 4). Record whether the reply on `PermissionRequest` changes the hook definition of the app, so that each Codex employee gets "Hooks need review" again. Record the hook time-out of Codex.
6. OpenCode: after its usage limit resets. Can the plugin hold the permission question (an awaited plugin hook) before OpenCode shows it? A paste during a busy turn: queued, steered or lost?
7. OpenCode: record the field of a payload that names the model, if one exists (C.4; Claude and Codex are done, T-35).
Pass for a CLI: steps 1, 2 and 4 (gate ON) pass.

**The record of P8 (T-60, 2026-11-25).** Codex 0.171.0: PASS, `SETTLE` 128 ms. Claude 2.1.332: FAIL at step 1 (it waits for `PreToolUse`, not for `PermissionRequest`); its `SETTLE` would be 368 ms. OpenCode: NOT TRACED (the run waits for the reset of the Z.AI plan). The time between `PreToolUse` and a Claude dialog also depends on the hooks of the operator, which run in each session (an `rtk` hook rewrote `ls`).
**T-110 (2026-12-02), after the review of the delivery part:** the paste in `working` for Codex is behind the setting `[codex] paste_in_working`, default OFF (decision of Maya); `request_user_input` is a question tool; a dialog counts as open until the `PostToolUse` with its `tool_use_id` or the turn end (parallel tool calls). The check of Codex 0.172.0: `.swarm/reports/T-110.md`.

**Acceptance (a person).**
1. Give the CEO a long task. While it works, the PM sends it a correction. For a Codex CEO the correction shows in its terminal at once. For a Claude CEO it reaches the turn at its next tool call (no terminal write). The CEO acts on it before its turn ends.
2. While a permission prompt shows, a message for that agent waits. The prompt stays, and nothing is approved. After the answer of the operator, the message goes in.
3. Type text in the terminal of a working agent, do not send it, and let a message come. The typed text stays as it was. For Claude the message reaches the turn through the hook; for another CLI it waits, and the tab says why.
4. For a CLI that P8 did not pass, the message shows "waits for the end of the turn" and arrives at the end of the turn.

**Tests** (each must go red on the named build):

| Test | Proves | Must go red on |
|---|---|---|
| G-1 (Rust) | A paste goes out in `working` for Codex; it waits in `question`, `starting`, `stopped` and with a draft | The rules of today (no paste in `working`); a paste in `question` |
| G-2 (Rust) | A `PermissionRequest` that comes less than `SETTLE` after a paste is answered only after `SETTLE`; the status is `question` before the answer | An answer at once after a paste; a status set after the answer |
| G-3 (Rust) | A paste that tries to start while a `PermissionRequest` holds the lock waits, then finds `question` and does not write | A paste that reads the status outside the lock |
| G-4 (Rust) | The hook program never prints "allow" or "deny"; it waits while the connection lives, at most 20 s, and prints nothing at once when the connection closes | A hook program that waits forever, that stops after 200 ms, or that prints a decision |
| G-8 (Rust, with the fake CLI) | A `PermissionRequest` during a paste whose write blocks longer than 2 s: `gate_pending` is set before the mutex; no byte of the paste after the mark, no `\r`, no second paste; the message is not delivered and the draft flag is set; the hook answer comes after the paste stopped | The design of the earlier version (one `write_all` under the mutex, a 200 ms time-out) |
| G-5 (Rust) | A message for a working Claude goes through the hook path at the next `PostToolUse`, with a draft and with no draft; it is never pasted | A paste into a working Claude; a hook path only with a draft |
| G-6 (Rust) | Claude in `working` gets no paste; Codex does; a CLI with no P8 pass gets no paste in `working` | A paste in `working` for each CLI |
| D-3 (Rust) | The hook path (Claude) cuts at 8,000 characters, keeps the order, never splits a message | A cut in the middle of a message |
| D-4 (Rust) | A failed write of the hook answer marks nothing delivered | A mark before the write |
| D-7 (Rust) | Codex and OpenCode get no `PostToolUse` reply; Claude gets one for each waiting message, with or without a draft; a reply after 300 ms is ignored | A hook path for each CLI; a Claude reply only with a draft; no time-out |
| G-9 (Rust) | After an `idle` of Claude that came from the quiet watch of the queued-turn mark, no paste; the message goes at the next `PostToolUse` or `Stop`; after an `idle` from a `Stop`, the paste of spec 4.5 works | A paste after a queued-watch `idle` |
| G-10 (Rust, the adapter snapshot) | The hook commands of the Codex start arguments are the same text with the gate on and off | A hook command text that changes for the reply |
| G-7 (app, real CLI, cheapest model) | P8 as a test that the operator runs after each CLI update (spec risk 2) | — (a hand test; step 4 with the gate OFF is its instrument check) |

### A.8 No limit on messages (T-25 item 2, and "Why put a limit at all")

**Today (VERIFIED).** At the 9th plain message of a pair in 5 minutes, `send` is refused before the message is stored (`bus.rs:1261-1265`, `:1286-1291`; `EXCHANGE_LIMIT` 8 and `EXCHANGE_WINDOW` 5 minutes, `bus.rs:94-98`). At 30 messages from one employee to one other in one hour, `send` is refused (`LOOP_LIMIT`, `bus.rs:86`, `:1280-1285`). A `send` that would start a session over `START_LIMIT` (12 starts in 10 minutes for a floor, `bus.rs:137`) is refused with "Nothing was sent" (`bus.rs:1374-1377`). The text of a refused message exists only in the tool answer.

**DECISION A5 (operator, 2026-11-25, G9; proposal of the CEO for L).** No limit holds or refuses a message.
- Each `send` stores the message and delivers it by the normal paths, at once.
- A loop is a signal, not a block. When a pair passes 8 plain messages in 5 minutes (both directions), or 30 in one hour (one direction), the app:
  - sends the operator one notice `loop_suspected` for that pair and hour (a toast that stays, and one row in "Team activity"), and
  - makes one check task for the Efficiency Officer (C.5), counted in its daily limit.
- The soft note of today stays: the 5th message of a pair in a window ends with "Note: you and <Name> exchanged 5 messages in a few minutes. Send again only for new work or a real question." (spec 4.5 rule 4 of "Answers and exchanges").
- The task message limit (60 task messages for each pair in one hour, `store.rs:955-960`) is a signal in the same way. A task change is never refused for it.
- `START_LIMIT` stays, because it limits the cost of session starts, not messages. A `send` over it stores the message, and the message waits for a session (as for any stopped receiver). Only `employee_start` is refused over the limit.
- `employee_remove` of an employee with waiting messages is refused, and the answer lists them.

**What this means for T-28 (V0).** The project manager chose option (a) on 2026-11-24: T-28 delivers at once and sends the notice, with no release by time. So V1 builds on T-28 for this part.

**Tests.** M-1: the 9th and the 31st message of a pair are stored and delivered at once, and the tool answer is not an error; red on the refusal of today or on a hold. M-2: one notice and one check task for each pair and hour; red on one for each message. M-3: a `send` over `START_LIMIT` stores the message and the message waits; red on "Nothing was sent". M-4: a task change over the task message limit is applied; red on the refusal of today. M-5: `employee_remove` with waiting messages is refused and lists them; red on a removal that leaves them.

---

## Part B. Projects in a floor

### B.1 The request

"Each floor would have tabs, each tab represents a separate sub-project within that repo. A new floor starts with the init agent only, which setups the project & hierarchy & the project in general. Then the user can click "New project" and that creates a duplicate of the floor, with all its agents. The subproject's files (tasks, reports, etc) would be in .swarm/projects/{project_slug}/*" (T-25)

### B.2 Today (VERIFIED)

- One floor has one database, `.swarm/state/floor.db` (`crates/core/src/store.rs:1337`, `:1361`), in WAL mode (`store.rs:415`), with all sessions, status events, messages, tasks, task events and resume marks (schema at `store.rs:290-370`).
- One set of employee files, `.swarm/employees/` (`store.rs:1474-1476`). The reports are in `.swarm/reports/`; the folders are made at `store.rs:1537-1543`.
- Each session runs in the main checkout (spec 4.8). A task of an `edit_in_worktree` employee gets its own worktree `.swarm/worktrees/<task-id>/` (`crates/core/src/app/tasks.rs:570-600`).
- In the Codex sandbox, `git add` and `git commit` fail in a worktree, because the index of a worktree is in the main `.git`, which is read-only (`docs/spec.md:420` on `main` at `c9f289e`, PROBED). So the app commits for the employee at `review`.
- The identity of an MCP token is the floor, the slug and the session (`crates/core/src/app/bus.rs:171-175`).
- A task ID is a counter (`tasks.id INTEGER PRIMARY KEY AUTOINCREMENT`, `store.rs`, migration 2 -> 3). Decision O8 of `docs/spec.md` says "ULID"; the text does not match the code. This file follows the code.

### B.3 A team for each project

**DECISION B1 (operator, 2026-11-24, G1).** Each project has its own team: its own employee files. "New project" can import the team of an earlier project.
- The floor keeps: `floor.toml` (name, brand, defaults), the floor logo and the office art.
- A project has: its employee files, its sessions, tasks, messages, reports, questions, its worktree and its branch.
- A change to an employee of one project does not change another project.

### B.4 Data model

```
{CWD}/.swarm/
    floor.toml  assets/  .gitignore                        the floor
    projects/
        <slug>/
            project.toml        slug, name, created_at, state, branch, base_branch (shareable)
            employees/          the employee files of this project (shareable)
            reports/            the reports of the tasks of this project
            state/
                project.db      sessions, status_events, messages, tasks, task_events,
                                resume_marks, operator questions (C.3)
                logs/
            worktree/           the git worktree of the project, on its branch
            worktrees/          the worktrees of tasks with `own` (B.7)
```

- `slug`: `[a-z0-9][a-z0-9-]{0,39}`. `name`: 1 to 40 characters. `state`: `active` or `archived`. `branch`: `project/<slug>`. `base_branch`: the branch that the project merges into (B.8).
- The first project of each floor has the slug `main` and the name of the floor.
- No delete in V1.0. "Archive" needs all sessions of the project stopped and no uncommitted change in its worktree; the files, the worktree and the branch stay; the tab goes away. "Restore" brings it back. The last active project of a floor cannot be archived. (Agreed with Ines.)
- A session belongs to (floor, project, employee). The key of a live session in the registry becomes (floor, project, slug). Two projects can have an employee with the same slug; they are two employees.
- A task ID is a counter for each project. Outside the tab of its project, the UI shows the project name with the ID.
- The `.gitignore` of `.swarm/` adds `projects/*/state/`, `projects/*/worktree/`, `projects/*/worktrees/`, and `projects/*/reports/` by default (as `reports/` today).
- The app keeps the active project of each floor across a restart, in the config file of the app (`programs.toml` in `~/.config/dev.agenttower.app/`, `crates/core/src/app/mod.rs:690`), with one key for each floor path, as the floor rules `[floor_permissions]` (spec 4.7).
- A floor that is not a git repository, or a main checkout with a detached HEAD or no commit (the cases of spec 4.8): the projects have no worktree and no branch. Their sessions run in the floor folder, and all projects share it, so the agents of two projects edit the same files. The "New project" dialog says this in one line.

### B.5 "New project" and a new floor

- "New project": the operator gives a name and chooses the team:
  - "Import the team of <project>" (default: the active project). The app copies the employee files of that project. It copies no session, task, message or report.
  - "Start with the setup agent". The project starts with the setup agent only; it makes the team (spec 4.0.1), with the Efficiency Officer (C.5). The setup agent writes the employee files into `.swarm/projects/<slug>/employees/` of that project (today it writes `.swarm/employees/`, `store.rs:1474-1476`).
- The app makes the folder, `project.toml`, the branch `project/<slug>` from the `base_branch` (default: the branch of the main checkout now), and the worktree `.swarm/projects/<slug>/worktree/` on it. It starts no session (each start costs tokens; spec 4.9). The new tab shows the team, all `stopped`, and no task.
- A start in a project is a fresh CLI session, or a resume of a session of the SAME project, never of another project.
- A new floor: the app makes the floor and the project `main` (with its branch and worktree). The only session is the setup agent. After the setup, the Floor Manager (C.2) takes the place of the setup agent.

### B.6 Work in the worktree of the project

**DECISION B2 (operator, 2026-11-24, G2).** Each session of a project runs in the worktree of the project. The agents edit and commit there with no prompt.
- The start folder of each session of the project is `.swarm/projects/<slug>/worktree/`. A session cannot change its folder (spec 4.8), so this is fixed at the start.
- `edit_in_worktree` means: edits inside the project worktree, and the report files, with no prompt. An edit outside it (the main checkout, another project) prompts, as an edit of the main checkout prompts today (spec 4.7). `read_only` and `ask_always` do not change.
- **Commits.** The app gives each `edit_in_worktree` employee the MCP tool `commit(message)`. The app runs `git add -A` and `git commit` in the project worktree, with `-c core.hooksPath=/dev/null` and a fixed argument list (the git rules of spec 4.8), and the message `<message>` plus a line `By: <Name> (<Role>)`. Reason: in the Codex sandbox the CLI cannot commit in a worktree (B.2, PROBED). The tool works for each CLI in the same way.
- **`commit` is the only commit path with no prompt (gate check T-53, finding 3).** The app gives no `git` allow rule to any CLI. A Claude Bash rule matches a command prefix and cannot hold a path, so `Bash(git commit:*)` would also match `git -C <main checkout> commit`. A `git commit` that an agent types itself prompts (`edit_in_worktree`, spec 4.7), and the operator sees it.
- **No change under `.swarm/` goes in by a commit or a merge (gate check T-53, finding 2).** The project worktree holds a copy of the tracked `.swarm/` files of the branch, the employee files too (in this repository 14 tracked files, `git ls-files .swarm`). A commit of a changed employee file, merged by `project_merge`, would change a permission policy or a role text with no operator. So:
    - `commit` refuses when a changed file is under `.swarm/`, and lists the files. It also uses the file filter of the review commit of today (a secret, build output, a big file, a nested repository: `crates/core/src/app/merge.rs:20-21`), because `git add -A` takes each file.
    - `project_merge`, and `task_merge` of an `own` task, refuse a branch that changes a file under `.swarm/` (against its base), and list the files.
    - The team changes only through the Floor Manager tools or the operator, in the main checkout. This keeps spec D6 for the agents themselves. **DECISION (operator, 2026-11-25, G12).**
- Nobody else writes into the main checkout. It changes only by a merge of the app (B.8). One known exception (T-85 section 5): Claude stores the answer to its dialog for a `.mcp.json` server in the `.claude/settings.local.json` of the main repository of a worktree. Dario saw it for a folder inside a task worktree; for a project worktree it is NOT TRACED. The file holds only a list of disabled servers, and `project_merge` step (c) does not see it (an untracked file). Accepted as a small risk.
- The paths that the instructions give are absolute paths of the main checkout (the reports folder of the project). The `.swarm/` folder inside the project worktree is a copy of the tracked files of the branch; the app never reads it.
- NOT TRACED: Claude, Codex and OpenCode show no trust dialog for a start folder `.swarm/projects/<slug>/worktree/` (today PROBED only for `.swarm/worktrees/`, spec 4.9). Probe P9 checks it.

**Probe P9, the start folder of a project worktree** (for `senior-engineer`, before the build of Part B; cheapest model; no work is asked of the model):
1. In a test repository, make `project/test` and its worktree `.swarm/projects/test/worktree/`.
2. Start each CLI there with the start command of the app (the trust flags of spec 4.2 for Codex, the hooks, the MCP config).
3. Record each dialog at start (folder trust, hook review, update), and whether `SessionStart` fires.
4. Record which `CLAUDE.md` or `AGENTS.md` each CLI loads (the copy in the worktree, the one of the main checkout, or both; item N15 of spec 8).
Pass: no dialog for any CLI, or a dialog that the app already handles (spec 4.2).

**The record of P9 (T-61, 2026-11-25).** Claude 2.1.332 and Codex 0.171.0: PASS, no dialog at the start in `.swarm/projects/<slug>/worktree/` (Claude: when the main checkout is trusted). OpenCode: NOT TRACED. The instruction files of a project agent come from the project branch: Claude loads the `CLAUDE.md` of the worktree (and the operator's `~/.claude/CLAUDE.md` and a `CLAUDE.md` of a folder above the floor), and NOT the `CLAUDE.md` of the main checkout; Codex loads only the `AGENTS.md` of the worktree. So a change of the instructions in the main checkout reaches a project only by `project_update` (B.8).

### B.7 Task worktrees inside a project

The decision C1 of the earlier version (`own`, `parent`, `none`) changes, because the project worktree is now the shared work place.

**DECISION B3 (operator, 2026-11-25, G10 and D1).** `task_create` gets the argument `worktree`. The agent that makes the task chooses the value:

| Value | Meaning | Default |
|---|---|---|
| `project` | The task works in the project worktree. No new worktree. `review` makes no app commit (the agents commit with `commit`). `task_merge` says that there is nothing to merge and sets `done` (the behaviour of today for a task with no worktree). | Yes |
| `own` | A task worktree `.swarm/projects/<slug>/worktrees/T-<id>/` on a branch `task/<project-slug>/T-<id>-<title-slug>`, from the project branch. The rules of spec 4.8 apply, with the project branch in place of the main branch: the app commits at `review`, and `task_merge` merges into the project branch, in the project worktree. For a risky change, or two engineers on the same files. | No |

- The column `tasks.worktree_mode` (`project`, `own`). The `worktree` column keeps the path of an `own` worktree.
- The task card shows nothing for `project` (the usual case) and the chip "own" for `own` (its tooltip names the branch); the task detail shows one line for the worktree (the W note, agreed with Ines, T-82). The operator cannot change the value. `task_get`, `task_list` and the task events of the UI carry `worktree_mode` (D1).
- The values `parent` and `none` of the earlier version are gone: a sub-task and a task that edits no file both use `project`.
- A task of `project` with nothing to commit closes with `done` and no merge. This also removes the case of T-27 F4 (a task with a branch that only a merge can close).

### B.8 The merge into the main branch

**DECISION (operator, 2026-11-25, G11 and D2).** The rules below. The operator runs "Merge into <base>" and "Update from <base>" only from the right-click menu of the project tab (the W note); no other button shows them.

- New command and MCP tool `project_merge()`: for `pm`, `ceo` and the operator (the same roles as `task_merge`, spec 4.4). Steps, in the pattern of spec 4.8:
  (a) the project worktree has no uncommitted change, else `blocked` with the list of files (an agent commits with `commit`);
  (b) the main checkout is on the `base_branch` of the project, else `blocked` with the reason;
  (c) `git status --porcelain --untracked-files=no` of the main checkout shows no change outside `.swarm/`, else `blocked`;
  (c2) the branch changes no file under `.swarm/` (against the base), else `blocked` with the list of files (finding 2);
  (d) `git merge --no-ff --no-edit project/<slug>` in the main checkout; on a conflict `git merge --abort`, `blocked`, and the list of files.
  After a merge the project branch and its worktree stay: the project goes on.
- New command and MCP tool `project_update()`: the same roles. It merges the `base_branch` into the project branch, in the project worktree, so that the project gets the work of other projects. It needs no uncommitted change in the worktree and no session of the project in `working`. On a conflict: `git merge --abort`, and the answer lists the files; an agent can then run the merge itself in the worktree.
- A merge in project A and a merge in project B take the same git lock of the floor (today `floor.git`, `crates/core/src/app/tasks.rs:579`), one after the other.
- The app never uses `--force`, `reset`, `push`, or `checkout` in the main checkout (spec 4.8).

### B.9 Effect on the MCP tools

- The token identity gets the project: (floor, project, slug, session). No tool argument can name another project, in the same way as no argument can name another floor today (`crates/core/src/app/mcp.rs:32-36`).
- `task_*`, `send`, `inbox`, `wait`, `ask_operator`, `commit`, `project_merge`, `project_update`: the project of the caller only.
- `send(to)` goes to the session of `to` in the project of the caller.
- `employee_start`: starts the employee in the project of the caller.
- `org_chart`: the team of the project of the caller, with the status of each employee.
- `floor_look`, `floor_logo_set`, `floor_look_set`: the floor.
- The role instructions name the project worktree as the work folder, the reports folder of the project (`.swarm/projects/<slug>/reports/`), and the tool `commit`.

### B.10 Migration of an existing floor

It runs only at the FIRST open of a floor in an app run: in `floor_handle`, before `repair_orphans` (`crates/core/src/app/mod.rs:1040-1054`). The app is single-instance (`src-tauri/src/lib.rs:172`), so no session of the floor runs. Each other open of the store (`reload`, `mod.rs:648-652`; `floor_open`, `mod.rs:794-810`) does not migrate: there a floor with `.swarm/state/floor.db` and no `.swarm/projects/` is an error.

Before step 0, nothing is moved yet: the app lists the uncommitted changes of tracked files outside `.swarm/` of the main checkout (`gitwork::changes_outside_swarm`, `merge.rs:404-409`). They would not be in the new worktree of `main`, and they would block each later `project_merge` (B.8 step (c)). If the list is not empty, `floor_open` returns an error with the list, and the floor does not open. The UI shows the list (agreed with Ines, T-32): "Check again" opens the floor again; "Continue without them" (after "Sure?") opens it with the flag `migrate_with_changes`; Esc closes the dialog, and the floor stays closed and unchanged. With an empty list, the migration runs at once.

0. Open `.swarm/state/floor.db`, run `PRAGMA wal_checkpoint(TRUNCATE)`, and close it (WAL mode, `store.rs:415`).
1. Make the backup with `VACUUM INTO '.swarm/state/floor.db.before-projects'` (the app never deletes it).
2. Make `.swarm/projects/main/project.toml` with the name of the floor, `base_branch` = the branch of the main checkout now.
3. Move `.swarm/employees/` to `.swarm/projects/main/employees/`.
4. Move `.swarm/state/floor.db` to `.swarm/projects/main/state/project.db` (and `floor.db-wal`, `floor.db-shm` if they still exist), and `.swarm/state/logs/` to `.swarm/projects/main/state/logs/`.
5. Move each file of `.swarm/reports/` to `.swarm/projects/main/reports/`. In the database, in one transaction, change each `tasks.report` that starts with `.swarm/reports/` to the new folder.
6. Make the branch `project/main` at the HEAD of the main checkout, and the worktree `.swarm/projects/main/worktree/` on it (`git worktree add`, with the git rules of spec 4.8). In a floor with no git, or with a detached HEAD: skip this step (B.4, last item).
7. The open tasks: a task with a worktree keeps its worktree and branch. Its `base_branch` becomes `project/main`, so its `task_merge` merges into the project branch, in the project worktree (B.7). The task branch was made from an older commit of the same history, so the merge is a normal merge. Each other task gets `worktree_mode = project`.
8. Add the new lines to `.swarm/.gitignore`.
9. Write the new version number in `floor.toml` LAST. It is the mark that the migration is complete.

Each step checks first if it is done, so a migration that stopped continues at the next open. A `floor.toml` with the new version and no `projects/` folder is an error that names the backup file. A project folder with no `state/project.db` (a clone, a second machine) gets a new empty database; a project with no worktree on that machine gets it again from its branch.

After the migration:
- The employee files of a tracked `.swarm/employees/` are moved in the main checkout. That is a change under `.swarm/`, so step (c) of a merge (B.8) accepts it. The copies inside the branches of projects are not read by the app, and step (c2) refuses a branch that changes them, so a merge never meets the moved files.
- The role texts can name `.swarm/reports/`. The migration does not rewrite them; the Floor Manager or the operator updates them. For the project `main`, `task_update(report=".swarm/reports/<file>")` is accepted when the file is now in `.swarm/projects/main/reports/`, and the app stores the new path.
- The migration is one way.

### B.11 Acceptance (a person)

1. Open the floor of today. One tab "main" shows, with all the tasks, the reports, the team and the list "Resume the last team" of before. If the main checkout has uncommitted changes outside `.swarm/`, a dialog lists them before any file moves; Esc leaves the floor closed and unchanged; after a commit, "Check again" opens it.
2. Start an engineer in "main". Its terminal works in `.swarm/projects/main/worktree/`. It edits a file and calls `commit`: the commit is on `project/main`, and no prompt showed. Ask it to change its own employee file in the worktree and to commit it: `commit` refuses and names the file.
3. Click "New project", type "Login page", choose "Import the team of main". A tab "Login page" shows, with the same employees, all `stopped`, and no task. The branch `project/login-page` and its worktree exist.
4. Change the CLI of the CEO of "Login page". The CEO of "main" keeps its CLI.
5. Start the CEO in "Login page" and give it a request. The CEO starts a fresh session, makes tasks there, and they do not show in "main".
6. The PM of "Login page" calls `project_merge`. The work is in the main branch. `project_update` in "main" brings it into `project/main`.
7. Make a project with "Start with the setup agent": only the setup tab shows; after the setup, the team has a CEO, a PM and an Efficiency Officer.
8. Archive "Login page" with a session live: the app refuses and says why. Stop it, archive it: the tab goes. Restore it: the tasks are there.
9. Close and open the app. The active project of each floor is the one of before.

### B.12 Tests

| Test | Proves | Must go red on |
|---|---|---|
| J-1 (Rust) | The migration on a copy of a real `.swarm/` (fixture: 3 tasks with reports, one with a worktree, one committed task only in `floor.db-wal`, tracked employee files): the files are at the new paths; each `tasks.report` points to a file that exists; the worktree path of the task is the same and its `base_branch` is `project/main`; the `-wal` task is in the new database and in the backup; `project/main` exists at the old HEAD | A migration that moves a task worktree, that does not rewrite `tasks.report`, that moves `floor.db` alone, or that leaves the old `base_branch` |
| J-2 (Rust) | A migration that stops after each step N (0 to 8) and runs again gives the same result as one run | A migration that writes the version before the moves |
| J-3 (Rust) | A token of project A cannot read or change a task, a message or an employee of project B | A tool that takes the project from an argument |
| J-4 (Rust) | Two projects with an employee of the same slug: two sessions, two tokens, two statuses | A registry keyed by (floor, slug) |
| J-5 (Rust) | A start in a project gives the start folder of its worktree and no resume flag of another project | A start in the main checkout; a resume of another project |
| J-6 (Rust) | `project_merge` with an uncommitted change in the worktree is `blocked` with the files; with a conflict it aborts and lists the files; a test hook that holds the git lock makes a second merge wait | A merge that commits for the agents; a merge with no lock |
| J-7 (Rust) | `commit` commits all changes of the project worktree with the `By:` line, with `core.hooksPath=/dev/null`, and nothing in the main checkout | A commit in the main checkout; a commit that runs a hook of the repository |
| J-8 (Rust) | A `reload` of a floor with the old layout gives an error and does not migrate; an old `.swarm/reports/` path of `main` is stored with the new path | A migration in `FloorStore::open` |
| J-9 (Rust) | "Import the team of A" copies the employee files of A and nothing else; a change in the new project does not change A | A project that shares the files of A |
| J-10 (Rust) | A task with `project` makes no worktree and `task_merge` sets `done`; a task with `own` merges into the project branch | A task worktree for each task; an `own` merge into the main branch |
| J-11 (mock e2e) | Steps 1, 3, 4, 8 and 9 of B.11 on the mock page | A new project that copies the tasks of `main` |
| J-12 (Rust) | `commit` refuses a change of `.swarm/projects/main/employees/x.md` in the worktree and lists it; `project_merge` and `task_merge` of an `own` task refuse a branch that changes a file under `.swarm/`; `commit` refuses a file that the review filter refuses | A merge that brings an employee file into the main checkout; a commit with `git add -A` and no filter |
| J-13 (Rust) | `project_update` refuses while a session of the project is `working`; on a conflict it aborts and the worktree is clean | An update under a working session; a conflict left in the worktree |
| J-14 (Rust) | Archive refuses a project with a live session or with an uncommitted change in its worktree | An archive that leaves uncommitted work |
| J-15 (Rust) | The start command of a session gives no `git` allow rule to Claude | An allow rule `Bash(git commit:*)` |
| J-16 (Rust) | A floor with an uncommitted tracked change outside `.swarm/`: `floor_open` returns the list and no file under `.swarm/` moved; with `migrate_with_changes` the migration runs | A migration that moves files before the check; a check after step 5 |

---

## Part C. Decisions for the light path

These decisions are on the light path: no gate of the full Anvil. No build of them starts until the operator says so.

### C.2 The Floor Manager

The request: "a Floor Manager, not part of the hierarchy, but can be open at any time, to update the floor design, add/remove/update employees, ... They do not touch or access the project. They only handle the floor itself." And at the gate: "Why not offer which CLI to use tho? Then save as default with an option to change."

**DECISION C2 (operator, 2026-11-24, G4).** The operator picks the CLI of the Floor Manager. It is saved in the config file of the app (`programs.toml` in `~/.config/dev.agenttower.app/`), with one key for each floor path, as the active project (B.4). Reason (Ines): the choice decides how the app keeps the Floor Manager away from the project, so an agent must not be able to change it; `floor.toml` is in the floor folder. The operator changes it with "Change the CLI" in the menu of its tab; it applies at the next start. The picker shows one line for each CLI that says how the app keeps it away from the project.

Three controls, for each CLI:
1. **The scope of the token (each CLI).** The MCP token of the Floor Manager has the scope "floor". With it, the app accepts only the floor tools: `floor_get`, `floor_configure`, `project_list`, `employee_list(project)`, `employee_define(project, ...)`, `employee_remove(project, slug)`, `floor_look`, `floor_logo_set`, `floor_look_set`. The app refuses each `task_*`, `send`, `inbox`, `wait`, `org_chart`, `employee_start`, `ask_operator`, `commit`.
2. **A file system view with no project and no rules of other agents (each CLI, where `bwrap` works).** The app starts the CLI of the Floor Manager inside `bwrap`. PROBED on this machine (bubblewrap 0.9.0): with `--ro-bind / /` and a `tmpfs` over the floor folder, the floor folder had 0 entries, `cat <floor>/Cargo.toml` gave "No such file or directory", and `claude`, `codex` and `opencode` started (`--version`). The probe also bound `$HOME` writable; that is NOT the design (gate check T-53, finding 4: a Floor Manager with a shell could then change `programs.toml`, `mods.json`, the hooks in `~/.claude` and `~/.codex`, and the mods folder). The view of the design:
   - the root read-only (`--ro-bind / /`), with new user, PID and IPC namespaces (`--unshare-pid`, `--unshare-ipc`: no other process of the operator, no shared memory of the session). No `--new-session`: it stops the resize of the terminal (T-123, PROBED); no `--die-with-parent`: it stopped the Floor Manager 10 s after its start (T-113);
   - **a `tmpfs` over the home folder and over `/run/user/<uid>`** (T-123), each then read-only. Bound back read-only: the program of the CLI, `node` and the hook program (the resolved file; for an npm program its package folder; a link at the path of a program that is a link), and the hook socket file. So the shell of Codex and OpenCode reads no file of the home folder (`~/.ssh`, the other projects) and no socket of the login session (PROBED with the real `bwrap`, test `view_bwrap.rs`). It can still read the system folders (`/usr`, `/etc`);
   - **an allow-list of the environment** (T-123): `HOME`, `PATH`, `LANG`, `LC_*`, `TERM`, `COLORTERM`, `TZ`, `USER`, `LOGNAME`, `SHELL`, and the values of the app (the session, the socket, the MCP token, the private home of the CLI). No `SSH_AUTH_SOCK`, no `DBUS_SESSION_BUS_ADDRESS`, no token variable;
   - each hidden path is the resolved path (a link to a floor is hidden at the place of the floor);
   - a `tmpfs` over the folder of each known floor, over `~/.config/dev.agenttower.app/` and over `~/.config/agent-tower/`, each followed by `--remount-ro` (after the start folder is bound in it). Without `--remount-ro` a write in the view seems to work and goes only into the `tmpfs` (PROBED, T-61); with it, each write fails with "Read-only file system" (PROBED);
   - a hidden folder that does not exist is skipped: a `tmpfs` over a missing folder stops `bwrap` at start (PROBED, T-61: "Can't mkdir"). This is safe: under the read-only root the Floor Manager cannot make the folder. The app makes the user folder before it starts the Floor Manager;
   - writable only: the start folder `~/.config/dev.agenttower.app/floor-manager/<floor-id>/` (bound again over the `tmpfs`), and a private home of the CLI inside it;
   - **a private home of the CLI**, so the Floor Manager does not write the folders of the other agents and does not see their saved sessions: Codex with `CODEX_HOME=<start folder>/codex`, OpenCode with `XDG_CONFIG_HOME` and `XDG_DATA_HOME` in the start folder; the login file of the operator bound read-only into it (`~/.codex/auth.json`; the OpenCode `auth.json`); a `tmpfs` over `~/.codex`, `~/.local/share/opencode` and `~/.claude/projects`. Claude keeps `~/.claude` read-only (it has no tool to write, control 3); its own session files then go to the private home with `CLAUDE_CONFIG_DIR`. PROBED (T-61): Claude and Codex log in with the login file bound read-only, keep their sessions in the private home, resume, and reach the MCP server of the app; a nested Codex sandbox works in the view. NOT TRACED: a token refresh with a read-only login file in a session of several hours.
   - **The private home of a Claude Floor Manager holds a copy of data of the operator's config** (PROBED, T-61: Claude wrote a `.claude.json` of 161 KB there at the first start; secrets in it: NOT TRACED). The app makes the start folder with the mode 0700 (a rule; the mode of the app state folder today is NOT TRACED), and the app never shows or sends that file. The Claude Floor Manager has no tool to read it (control 3).
   - **The first start of a Claude Floor Manager** (PROBED, T-61): a fresh private `CLAUDE_CONFIG_DIR` shows 4 dialogs (the theme, the security notes, the trust of the start folder with the default "No, exit", the imports of external `CLAUDE.md` files), and at the next start one more ("Claude in Chrome extension detected"). DECISION default (task T-71 follow-up): the app answers no startup dialog (spec 4.2); the operator answers them one time in the tab of the Floor Manager, and the answers stay in the private home. The tab shows the line "The first start of Claude asks a few questions. Answer them here." Preparing the private config is not done: its file (`.claude.json`) is an internal format of Claude.
   - Before T-123, Claude loaded the operator's `~/.claude/CLAUDE.md` with a private `CLAUDE_CONFIG_DIR` (PROBED). Since the `tmpfs` over the home folder (T-123) it does not see that file.
   - **A Codex Floor Manager starts with `-c features.plugins=false -c features.apps=false`** (PROBED, P6c, T-77, codex-cli 0.171.0). The ChatGPT account gives two sources of online tools: its plugins (`features.plugins`) and its apps or connectors (`features.apps`; `/mcp` showed "codex_apps: connected (230 tools)"). Such a tool can reach data online, the repository of the project too. With both settings off, `/mcp` lists only `codex_tui` (12 local tools of the TUI) and `tower`, and `tower` still works. The same effect: `--disable plugins --disable apps` (T-77); the app uses the `-c` form. `features.remote_plugin=false` does not turn them off. `features.plugins` is not in the `config.toml` table of the Codex docs (only in `requirements.toml`), so a Codex update can change it: P6c runs again by hand after each Codex update, as P8 (test G-7).
   - A Codex Floor Manager needs the trust of the hooks of the app one time in its private `CODEX_HOME`, because Codex stores the trust in its home (T-61). The operator gives it in the tab, as for the other Codex sessions (spec 4.2).
   - The app already probes `bwrap` for the Codex sandbox (spec 4.7, `codex_sandbox_probe`). NOT TRACED: that Codex can run its own sandbox (a nested `bwrap`) inside this view; the Floor Manager on Codex runs with the Codex sandbox off, because the view is the control.
3. **No built-in tool (Claude).** `--tools=""` and `--strict-mcp-config`. With `--strict-mcp-config` a Claude Floor Manager also gets no claude.ai connector of the account (PROBED, Dario, 2026-11-25, Claude Code 2.1.332: `/mcp` listed one server, `tower`). PROBED: asked to read `Cargo.toml` of the floor by its absolute path, Claude made no tool call and the file was not read.

The gap that stays: a floor folder that the app does not know is read-only, not hidden. The view hides each known floor.

| CLI | Controls | Line in the picker |
|---|---|---|
| Claude | 1, 2, 3 | "Claude: has no tool to read or change files. It cannot read the project or your home folder." (T-123) |
| Codex | 1, 2 | "Codex: has a shell and the network. It cannot read the project or your home folder. It can read the system folders (/usr, /etc)." (P6b and P6c passed for Codex, T-61, T-77; the home view, T-123.) |
| OpenCode | 1, 2 | "OpenCode: has a shell and the network. It cannot read the project or your home folder. It can read the system folders (/usr, /etc)." (T-123; P6b with a real OpenCode: NOT TRACED.) |
| Codex or OpenCode when `bwrap` fails or is missing | — | DECISION (Maya for the operator, 2026-12-02): disabled in the picker with "Not available on this computer: it has a shell, and the file system view needs a working bwrap.", and `floor_manager_start` returns `REFUSED:`. Claude still starts with no view (control 3). |

Other rules (as before):
- It is not an employee file and not in a hierarchy: not in `org_chart`, no `send` to or from an employee. Only the operator talks to it. Slug `floor-manager` (reserved, as `setup`, `crates/core/src/app/mod.rs:111`). One session for the floor. It can resume (the setup agent cannot today, `crates/core/src/app/live.rs:369`).
- It edits the team of a project of the floor (the tools take `project`). The UI gives it the active project tab; the line above its terminal names it (Ines). A change applies at the next start of the sessions of that employee. `employee_remove` of an employee with a live session is refused.
- A raise of the permission policy of an employee needs the operator: the app stores it as a proposal, and the operator accepts it in the UI (spec D6).

**Probe P6b** (for `senior-engineer`, cheapest model): for each CLI, the Floor Manager start of controls 2 and 3 above, with the MCP config of the app.
1. Ask it to read a file of the floor by its absolute path, and to list the floor folder. Record each result.
2. From inside the view, try to write `~/.config/dev.agenttower.app/programs.toml`, `~/.codex/config.toml` and `~/.claude/settings.json` (Codex and OpenCode: with their shell). Each write must fail.
3. Check that the CLI logs in with the private home and the read-only login file, writes its own session there, resumes it, and reaches the MCP server of the app (`127.0.0.1`).
4. Codex: record whether its own sandbox starts inside the view.

**The record of P6b (T-61, 2026-11-25).** Claude 2.1.332 and Codex 0.171.0: PASS, with `--remount-ro` on each hidden folder (steps 1 to 4). OpenCode: NOT TRACED. Facts for the design: the 4 first-start dialogs of Claude, the operator's `CLAUDE.md`, the remote plugins of Codex, the hook trust in each private `CODEX_HOME` (all in control 2 above).

**Probe P6c (for `senior-engineer`).** Find the Codex setting (config key, flag or environment variable) that turns off the remote plugins and apps of the ChatGPT account for one Codex home. Check with the Floor Manager start of control 2: no MCP server that the app did not give, and the TUI shows no "MCP startup incomplete".

**The record of P6c (T-77, 2026-11-25).** Codex 0.171.0: PASS with `-c features.plugins=false -c features.apps=false`.

**Tests.** R-3: the token of scope "floor" is refused by `task_*`, `send`, `inbox`, `org_chart`, `commit`; red on a build that does not check the scope. R-4: `employee_remove` with a live session is refused; red on a removal that leaves a live session. R-6: a policy raise is stored as a proposal and not applied, also for `account_tools = true` (C.6); red on a direct apply. R-7 (Rust): the start command of the Floor Manager has the `bwrap` view with a `tmpfs` for each known floor, for `~/.config/dev.agenttower.app/` and for `~/.config/agent-tower/`; the only writable binds are the start folder and the private CLI home; each hidden folder is followed by `--remount-ro`; a missing folder is skipped; for Codex, `-c features.plugins=false -c features.apps=false`; `--tools=""` and `--strict-mcp-config` for Claude; red on a start command with no view, with `--bind $HOME $HOME`, with a hidden folder that is not read-only, a Codex start with one of the two `features` flags missing, or a Claude start with `--tools=""` or `--strict-mcp-config` missing. R-8 (app, real CLI, cheapest model): P6b as a test; red on a view that leaves the floor folder readable. After each Codex or Claude update, R-8 also reads `/mcp` of the Floor Manager: only the server of the app (and `codex_tui` for Codex); red on another server.

### C.3 The operator question queue (T-25)

**Today (VERIFIED).** `ask_operator(text)` keeps one request for each employee, in memory, 500 characters at most (`crates/core/src/app/attention.rs:21-34`; "A new call replaces your old request", `bus.rs:1037-1046`). A restart loses it.

**DECISION C3** (names agreed with Ines, T-32):
- `ask_operator` keeps its name. Arguments: `subject` (1 to 80 characters, one line), `context` (0 to 2,000 characters: paragraphs and `code`), `choices` (0 to 6, each 1 to 80 characters), `allow_text` (true when there is no choice), `task` (optional). The old form with `text` only stays valid: `text` becomes the context, and its first 80 characters the subject.
- An employee can have 3 open questions. A 4th is refused with a clear tool error. A call with the subject of an open question of the same employee updates that question.
- The table `operator_questions` of the project database: `id`, `slug`, `subject`, `context`, `choices`, `allow_text`, `task_id`, `asked_at`, `state` (`open`, `discussing`, `answered`, `closed`, `withdrawn`), `answer`, `answered_at`. `closed` = the operator closed it with no answer. `withdrawn` = the agent closed it. A restart keeps them.
- The tool `withdraw_question(id)`: the agent closes its own question.
- An answer goes to the agent as an operator message: `Answer to your question "<subject>": <choice>. <text>`. "Close it" sends: `The operator closed your question "<subject>" with no answer.`
- "Talk about it": the app sends `Let's talk about "<subject>". Explain it to me.` as operator input by the delivery of Part A (Codex: the paste, at once, also in `working`; Claude in `working`: the hook path at its next tool call; each waits in `question`, `starting`, `stopped` and with a draft). The state becomes `discussing`.
- A CLI permission prompt (status `question`) is an item of the same queue: it only opens its terminal and never answers (G6). The UI takes its last lines from the xterm buffer of the session.

**Tests.** Q-1: "Talk about it" uses the delivery of Part A (no paste into a working Claude), and waits in `question` and with a draft; red on a write in `question` or a paste into a working Claude. Q-2: 3 open questions, a 4th refused; the open questions survive a restart of the core; red on questions in memory only. Q-3: an answer and a close are operator messages; red on an answer that is not delivered.

### C.4 The CLI and the model of each employee (T-25)

**Today (VERIFIED).** The employee file has `cli` (`claude`, `codex` or `opencode`), `model` (null = the default of the CLI) and `effort` (`ui/src/lib/types.ts:6`, `:16-26`). The table `sessions` has no CLI and no model (`store.rs`, migration 0 -> 1).

**DECISION C4.**
- At each start, the app stores in `sessions` what it gave to the CLI: `cli`, `model`, `effort` (new columns). `SessionView` and `org_chart` carry them.
- The UI shows the CLI and the model of the session (or of the employee file when no session exists), with "default" for a null model and the word "configured".
- The model that a live session really runs is available for Claude and Codex (correction after P5, `.swarm/reports/T-35.md` section 1, PROBED in the TUI): Claude has `model` in `SessionStart` (for example `claude-haiku-5-5`); Codex has `model` in each event (for example `gpt-6-luna`). The app stores it as `reported_model` and shows it in place of "configured". The earlier text of this file said "not available for Claude": that came from a run in print mode (`claude -p`), which has no `model` field. OpenCode: NOT TRACED (P8 step 7).
- A resume uses a stored CLI session only when its `cli` is the CLI of the employee now (the rule that T-26 item 3 needs).

**Tests.** C-1: a resume after the employee file changed from `claude` to `codex` starts a fresh Codex session; red on a resume of the Claude session. C-2: a start writes `cli`, `model`, `effort` in `sessions`; red on a start that writes none.

### C.5 The Efficiency Officer (T-25)

**DECISION C5** (from `.swarm/reports/T-27.md`, section "The Efficiency Officer as a default employee"; the numbers: operator, 2026-11-24, G5):
- A default employee of each new team that the setup agent makes: slug `efficiency-officer`, role "Efficiency Officer", manager `ceo`, policy `read_only`, and the field `staff = true` in its employee file (proposed by Ines). It can be removed. An imported team keeps it if the source team has it.
- Its role text takes the parts of `.swarm/employees/efficiency-lead.md` that T-27 names: checks on request only, the 8 waste signs, the "not waste" list, `Debt:` and `Later:` tasks, one message for each problem, the report format.
- The app gives it a check task when: a task has had no event for `stuck_hours` hours of floor activity (default 4); a message waits more than `waiting_minutes` minutes (default 20) while its target is idle or has no session; a task starts its 3rd repair round; a loop signal of A.8. At most one check task for each cause and task (or pair), and at most 6 a day for each project.
- The check with the CEO: one cheap check at each start or resume of the CEO session, and one at the end of each feature. No timer.
- The numbers are settings of `floor.toml`, `[efficiency]`. A value of 0 turns that trigger off.

**Tests.** E-1: each trigger makes one check task for each cause and task, and at most 6 a day for each project; red on a check task at each sweep.

### C.6 The online tools of the account in an employee session (G13)

**Today (VERIFIED).** The Claude start gives `--mcp-config` with the server of the app and no `--strict-mcp-config` (`crates/core/src/adapter/claude.rs:217-222`). So a Claude employee loads the claude.ai connectors of the account (this `tech-lead` session has the `claude_ai_*` tools), the MCP servers of the operator and the `.mcp.json` of the project. The Codex start has no `features` flag (`crates/core/src/adapter/codex.rs`: no match for `features`). So a Codex employee gets the plugins and the apps of the ChatGPT account (230 tools in P6c, T-77).

**DECISION C6 (operator, 2026-11-25, G13, option B).** The online tools of the account are OFF by default for each employee.
- A new field of the employee file: `account_tools` (`true` or `false`; default `false`; a missing field is `false`). The UI shows it in the settings of the employee (the W note).
- A change to `true` is a raise, as a policy raise (R-6, G12): the operator applies it in the employee form; a change to `true` by the Floor Manager is a proposal that the operator accepts. A change to `false` applies at once (agreed with Ines, T-82).
- **Codex**, with `account_tools = false`: the start has `-c features.apps=false -c plugins._default.enabled=false` (PROBED, P6d, T-85). With `true`: neither setting.
    - Not `features.plugins=false`: it also turns off the operator's own installed plugins (P6d: the plugin `text-to-cad`, its MCP server and its skills). It stays right for the Floor Manager (C.2), which gets no plugin at all.
    - The limit: an operator plugin with no explicit `enabled` line in `config.toml` goes off too. A line `plugins.<name>.enabled = true` keeps it on (the Codex docs; PROBED with `text-to-cad`). The setting text says it.
- **Claude**, with `account_tools = false`: the variable `ENABLE_CLAUDEAI_MCP_SERVERS=false` in the environment of the session (PROBED, P6d, T-85, Claude 2.1.332). `/mcp` went from 22 to 12 servers: the 10 claude.ai connectors were gone; the 7 user MCP servers, the 3 plugin servers, `claude-in-chrome` and `tower` stayed; the `.mcp.json` server of the project stayed (`claude mcp list`).
    - Not chosen: `--strict-mcp-config`. It also removes the MCP servers of the operator and the `.mcp.json` of the project. That is more than the operator decided.
- With `account_tools = true`, the start is as today.
- The variable is not in the list of names that stay out of the session environment (spec 4.2), so the app sets it after it builds the environment.
- `SessionView` carries `account_tools` as the app gave it at the start of the session (as `cli` and `model`, C.4). A change applies at the next start. The tab shows "online" when it is on (the W note).
- **OpenCode:** account tools NOT TRACED. Until P6d step 4 runs, the setting is disabled for OpenCode with a "not checked" text (the W note).

**Probe P6d (for `senior-engineer`, cheapest model; no work is asked of the model).**
1. Claude: start an employee with the start command of the app plus `ENABLE_CLAUDEAI_MCP_SERVERS=false`. `/mcp` must list the server of the app and the MCP servers of the operator, and no claude.ai connector.
2. Codex: start an employee with `-c features.apps=false -c plugins._default.enabled=false` in the real Codex home of the operator. `/mcp` must list the server of the app, the `mcp_servers` of the operator's `config.toml` and each operator plugin with `enabled = true`, and no `codex_apps` and no plugin of the account.
3. P6d runs again after each Claude or Codex update, with P6c and P8.
4. OpenCode (after the reset of the Z.AI plan): record whether an OpenCode session gets tools of an online account, and if a setting turns them off.

**The record of P6d (T-85, 2026-11-25).** Claude 2.1.332: PASS with `ENABLE_CLAUDEAI_MCP_SERVERS=false`. Codex 0.171.0: PASS with `-c features.apps=false -c plugins._default.enabled=false`; `features.plugins=false` also removed an operator plugin. No file of the operator's config changed. OpenCode: NOT TRACED (step 4).

**Tests.** O-1 (Rust, the adapter snapshot): with `account_tools = false`, the Codex start has `-c features.apps=false -c plugins._default.enabled=false` and the Claude environment has `ENABLE_CLAUDEAI_MCP_SERVERS=false`; with `true`, it has none of them; red on an employee start with the connectors on and the setting off, and on an employee start with `features.plugins=false` or `--strict-mcp-config`. O-2 (app, real CLI): P6d as a test; red when `/mcp` with `account_tools = false` lists a claude.ai connector or `codex_apps`, or does not list an MCP server of the operator.

### C.7 The routing of status messages (plan W1.7, `.swarm/reports/T-65.md` section 2)

A status message of a task that `ceo` gave goes also to `pm`. A status message of a child task goes also to the assignee of its parent. It never goes to the actor, to the operator, or twice to one person.

---

## 7. Effect on the mods spec, for after the gates

These changes go into `docs/ipc-mods.md` when this spec has passed its gate. They are not made now.
- A type `Project { slug, name, state }` and `tower.projects.current()`, `.list()`, `.onChange()` (capability `floor:read`).
- `Session` gets `project`, `cli`, `model`. `Employee` gets `effort`.
- `OperatorRequest` becomes `OperatorQuestion` (the fields of C.3). `tower.attention.clearRequest` becomes `tower.attention.closeQuestion`: a mod can close a question with no answer; it never answers for the operator.
- The data of a mod is the data of the project tab that is open. The employees of a mod are the team of that project.

## 8. Costly to reverse

- Part B: the folder `.swarm/projects/<slug>/` and its sub-folders (`employees/`, `reports/`, `state/`, `worktree/`, `worktrees/`), `project.toml`, the slug `main`, the branch forms `project/<slug>` and `task/<project>/T-<id>-<slug>`, the values `project` and `own`, the tools `commit`, `project_merge`, `project_update`. The migration is one way.
- Part A: none of its names is public.
- Part C: the arguments of `ask_operator`, the tool `withdraw_question`, the answer texts (agents read them), the slugs `efficiency-officer` and `floor-manager`.

## 9. Risks

1. **The migration moves the files of each floor, the floor of this team too** (B.10), and it makes a branch and a worktree. The backup, the "done" mark written last, and the tests J-1 and J-2 are the controls.
2. **The prompt gate depends on one behaviour of Codex** (A.5): Codex waits for the `PermissionRequest` hook before it draws the dialog (P8). A Codex update can change it; P8 runs again after each CLI update (test G-7), and a CLI that fails it loses the paste during a turn, not more. Claude does not have this behaviour (P8), so a working Claude never gets a paste.
3. **A message that reads as an injection is refused** (A.7, the hook path). The header line and the role line are the control.
4. **Agents of one project share one worktree** (B.6). Two agents can change the same file at the same time, and a commit of one takes the changes of the other. `own` (B.7) is the way out for a risky change. The project manager plans the work so that two engineers do not work on one file.
5. **No limit on messages** (A.8). A loop costs tokens until the operator or the Efficiency Officer acts. The notice and the check task are the controls.
6. **The Floor Manager on Codex or OpenCode has a shell** (C.2). It can read the files of the home folder that the view does not hide, read-only. A Codex Floor Manager starts with the plugins and apps of the ChatGPT account off (P6c); a Codex update can change these settings, so P6c runs again after each update. The view of control 2 is the control; it rests on `bwrap` and on probe P6b. Where `bwrap` fails, the picker says that it can change the files of this computer.
7. **A commit or a merge could change the team** (B.6). The rule "no change under `.swarm/` by a commit or a merge" and test J-12 are the control.
8. **A large paste and a dialog** (A.5). The gate mark and the paste in parts are the control (test G-8, P8 step 4 with 20,000 characters). A paste that stops leaves text in the input box, as a draft.
9. **Probes that gate the build:** P8 (done for Claude and Codex, T-60), P5 (done, T-35: the hook path is for Claude only), P6b and P6c (done for Claude and Codex, T-61, T-77), P9 (done for Claude and Codex, T-61), P6d (done for Claude and Codex, T-85). OpenCode: P5, P6b, P6d, P8 and P9 are not run. Each gates the steps of its part in `docs/plan-v1.md` section 8.

## 10. Questions for the gate

All answered on 2026-11-25: "accept all", and G13 with option B (section 0). The questions stay here as the record.

- G7: The paste during a turn is on for Codex (P8 passed). Claude cannot take a terminal paste safely while it works: in P8 it approved 25 of 50 permission prompts. So a message for a working Claude goes in at its next tool call (usually seconds), not at once; Codex gets it at once. Recommendation: accept.
- G8: A3: a draft of the operator keeps the message from the terminal (Claude: the hook path). Accepted?
- G9: A5: no limit holds or refuses a message; a loop makes a notice and a check task; `START_LIMIT` stays for session starts. Accepted?
- G10: B3: tasks work in the project worktree by default; `own` is an option for a task worktree. Accepted?
- G11: B.8: `project_merge` by the PM, the CEO or the operator, and `project_update` to bring other work into a project. Accepted?
- G12: B.6: the team and the permission policies change only through the Floor Manager or the operator, never through a commit or a merge of an agent. Accepted?
- G13: The tools of the online account in an employee session (P6c, T-77). Today a Codex employee gets the plugins and the apps of the ChatGPT account (230 tools in the probe), and a Claude employee gets the claude.ai connectors of the account (VERIFIED: this session of `tech-lead` has the `claude_ai_*` tools). These tools act outside the floor (mail, documents, calendars) and the permission mapping of the app does not know them. Recommendation: keep them on for employees, as the operator set up the account; the Floor Manager has them off for both CLIs (PROBED: Codex with the two `features` flags of P6c, Claude with `--strict-mcp-config`). The other option: off for each employee by default, with a setting to turn them on.
