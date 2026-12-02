# V1.0 design note: custom layout, panels, mods and theme

Author: Ines (Product Designer). Date: 2026-11-23. Step: "spec" of the full Anvil, UX part. Input for gate 1.

The architecture part is the work of Viktor (T-18): the changes to `docs/spec.md` and the contract `docs/ipc-mods.md`. This note says what the operator sees and does. Where the two texts disagree on a name or a file format, `docs/ipc-mods.md` wins. Where they disagree on a text, a size or a behaviour on the screen, this note wins.

Sources: `.swarm/reports/T-3.md` (UX brainstorm), `.swarm/reports/T-2.md` (architecture brainstorm), the probes `.swarm/reports/T-5.md` to `T-8.md`.

Labels:

- **DECISION (operator, 2026-11-24)**: the operator decided it at gate 1 ("accept all recommendations" of `.swarm/reports/T-24.md`, recorded on T-23).
- **NOT TRACED**: not verified. Do not build on it.
- **AGREED WITH VIKTOR**: Viktor answered the point (T-18). Section 13 gives his answer.

Colour, font and shape names such as `--dim`, `--panel-2`, `--accent`, `--accent-ink`, `--danger`, `--st-question`, `--mono` and `--display` are the CSS names of today (`ui/src/app.css:3-28`). From M2 each one is the token of the contract 8.3 with the prefix: `--dim` is `--tower-dim`, `--st-question` is `--tower-st-question`, `--mono` is `--tower-font-mono`, `--display` is `--tower-font-display` (gate 1, T-24, minor list).

IPC names: the note uses the IPC field names of `docs/ipc-mods.md` section 9 (camelCase, as in each IPC file since T-40): `sourceChanged`, `byApp`, `approvedVersion`, `capabilitiesChanged`, `keepOn`, `newName` (`docs/ipc-mods.md:638`). The record file `mods.json` keeps its snake_case keys.

A citation `.swarm/worktrees/T-18/docs/ipc-mods.md:N` is a line of the contract at commit `72ce7f6` (the branch of T-18; its worktree is removed). Read it with `git show 72ce7f6:docs/ipc-mods.md`. The contract on `main` changed after it (T-40); its section 9.4 maps each screen of this note to its fields and commands (`docs/ipc-mods.md:787-804`).

Each `path:line` is for the branch `main` at commit `3915a25`. The files in `ui/src` are the same as at `3bb1fc0` (`git diff --stat 3bb1fc0 HEAD -- ui/src` gives no line).

## 0. Decisions

All rows are **DECISION (operator, 2026-11-24)**, except D2, which the operator decided on 2026-11-23.

| # | Decision | Section |
|---|----------|---------|
| D1 | The name is "Agent Tower" and the folder is `~/.config/agent-tower/`. A rename must be one edit: each text of this note that holds the name or the path is in the list of section 12.2, item E1. | 12 |
| D2 | Order: M1 (layout host, with the new default layout), M2 (themes), M3 (third-party mods, read-only), M4 (mods that act). There is no "Day 1" layout fixed in code: the operator decided this on 2026-11-23 (it is not a default). | 10 |
| D3 | A built-in panel is a compiled Svelte component. The operator can move it, remove it and replace it. The operator cannot edit its files. | 2 |
| D4 | A third-party mod runs in a sandboxed frame. It has no shell, no file system and no terminal access in V1.0. | 6 |
| D5 | A new mod is off until the operator approves its capabilities. A local mod stays on when its files change, if its capabilities do not change. | 6.4 |
| D6 | The attention strip is core: a fixed app bar. No layout and no mod can remove it. | 3 |
| D7 | Structure changes of the layout need the edit mode. Resize always works. | 4 |
| D8 | One global set of named layouts. Not one for each floor. | 4.6 |
| D9 | The operator can remove the building panel. The app bar has a floor menu at all times. | 3.2 |
| D10 | A theme sets `--tower-*` tokens. An optional `user.css` has no guarantee. Safe mode exists. | 7 |
| D11 | The pixel art keeps its night palette, in a scene frame. Art packs come later. | 7.5 |
| D12 | No pop-out window and no floating panel in V1.0. | 2 |
| D13 | Linux only for V1.0. | — |

The operator decisions of gate 1 (T-24, "Operator decisions") that touch this note: 4 `tasks:write` level 3 (6.3); 8 D1, D3 to D13 (this table); 9 "Focus" as the second built-in layout (4.4); 10 safe mode key `Ctrl+Shift+0` (7.6); 11 a low-contrast theme gets a warning only (7.4); 12 one fixed button name `Mods` from M1 (3.1); 13 after `Remove` of a mod its leaves leave the active layout and the changed copies, and a source file keeps the leaf (6.2). Each one is **DECISION (operator, 2026-11-24)**.

The 9 questions of T-3 section 10 map to these decisions: 1 → D6, 2 → D7, 3 → D8, 4 → D5, 5 → D9, 6 → D11, 7 → D10, 8 → D12, 9 → answered by the operator: no Day 1 (D2).

## 1. What the screen is today (verified)

- The page is a grid of 3 columns: building column, work area, task board (`ui/src/routes/+page.svelte:82-104`, `:126`).
- The work area has 5 rows: top strip, office, tabs, terminal area, debug bar (`+page.svelte:94-102`, `:132`).
- The office has an info panel at the left and the room at the right (`ui/src/lib/components/Office.svelte:73-108`). The info panel holds `OfficeHeader`, `EmployeeBar`, `Roster` and `TeamActivity` (`Office.svelte:74-81`).
- The room has 2 tabs, "Floor" and "Hierarchy" (`Office.svelte:44-47`).
- The building column holds the logo, the "Settings" button, the building, the "Open folder" form and the floors list (`ui/src/lib/components/BuildingColumn.svelte:56-185`).
- The operator can resize 4 things. No panel can move (`ui/src/lib/layout.svelte.ts:96-114`).

Measured in the mock page (T-3, section 1.2):

| Window | Column | Empty band above the building | Team activity |
|--------|--------|-------------------------------|---------------|
| 1280 × 800 | 320 × 800 px | about 300 px | hidden (`Office.svelte:21-27`, `:79-81`) |
| 1920 × 1080 | 360 × 1080 px | about 360 px | 470 × 316 px, in the info panel |

At 1280 × 800 the info panel is 300 px wide, and the header, the employee bar and the roster with 4 employees are 225 px high together (measured: from y = 30 to y = 255).

## 2. The model that the operator works with

Agreed with Viktor (T-2 sections 3, 6 and 10). Probe P4 chose a hand-written tree (T-8 section 0).

- The layout is a tree. `row` and `column` are splits. `stack` is a set of tabs. `panel` is a leaf.
- One leaf is the terminal (`{"core": "terminal"}`): the session tabs and the terminal. Each layout has it exactly one time. It can move. The operator cannot remove it.
- A size of a child is in pixels or a weight. The minimum size of a panel comes from the panel, not from the layout.
- No floating panel, no pop-out window, no grid.

The 8 built-in panels, with their minimum sizes. The values come from the limits of today where one exists.

| Panel id | Title on screen | Content of today | Min w × h (px) | Source of the minimum |
|----------|-----------------|------------------|----------------|-----------------------|
| `builtin/office-header` | Floor | `OfficeHeader` | 200 × 72 | `INFO_MIN`, `sizes.ts:11` |
| `builtin/agents` | Agents | `Roster` + `EmployeeBar` | 200 × 120 | `INFO_MIN`, `sizes.ts:11` |
| `builtin/team-activity` | Team activity | `TeamActivity` | 200 × 96 | new |
| `builtin/building` | Building | `Building` | 200 × 200 | `BUILDING_MIN_W`, `sizes.ts:25` |
| `builtin/floors` | Floors | the toolbar of `BuildingColumn.svelte:90-183` | 200 × 120 | new |
| `builtin/office-room` | Floor view | `OfficeRoom`, `EmptyOffice` | 240 × 120 | `OFFICE_MIN`, `sizes.ts:8` |
| `builtin/hierarchy` | Hierarchy | `HierarchyChart` | 240 × 120 | `OFFICE_MIN`, `sizes.ts:8` |
| `builtin/task-board` | Tasks | `TaskBoard` + `TaskDetail` | 200 × 160 | `BOARD_MIN`, `sizes.ts:13` |
| (core) terminal | Terminal | `Tabs` + `TerminalArea` | 320 × 160 | `TERMINAL_MIN`, `sizes.ts:10` |

Each built-in panel has `single: true`: the layout holds it one time at the most.

The tab title of `builtin/office-room` is "Floor view", not "Floor", because the panel `builtin/office-header` has the title "Floor". Inside the default stack the two tabs read "Floor view" and "Hierarchy". This replaces the labels of `Office.svelte:44-47`.

## 3. The app bar (from M1)

### 3.1 Layout

One row, full window width, 30 px high (`--strip-h`, `ui/src/app.css:24`), above the layout host. Background `--panel`, bottom border 1 px `--line`.

```
+------------------------------------------------------------------------------------------+
| AGENT TOWER | [D] Demo Tower v  /home/demo/tower                 [Layout v] [Mods] [Settings] |
+------------------------------------------------------------------------------------------+
  12 px pad     floor menu          path, --dim                     8 px gaps, 12 px pad right
```

| Part | Content | Size and style |
|------|---------|----------------|
| Logo | Text "AGENT TOWER" | Font `--display`, 14 px, colour `--accent` (as `BuildingColumn.svelte:57`, `:206-209`). The badge "mock" stays beside it (`BuildingColumn.svelte:59-61`). |
| Floor menu | Floor logo 18 × 18 px, floor name, `▾` | A ghost button. Section 3.2. |
| Path | The path of the open floor | Colour `--dim`, cut with an ellipsis. It is the first part that hides when the bar is narrow. |
| Attention block | The amber and red states of `TopStrip` | Section 3.3. |
| `Layout ▾` | Menu | Section 4.6. |
| `Mods` | Opens the Mods window | A dot of 8 px in `--accent` with a count, when a mod waits for a review. The dot comes with M3. The text is `Mods` from M1, with no change at M3 (operator decision 12 of T-24; the name of `docs/spec.md:687` of T-18). In M1 the built-in panels are mods too (`builtin/...`). |
| `Settings` | The button of today (`BuildingColumn.svelte:62-80`) | The same icon and text. |

When the window is narrower than 900 px, `Layout`, `Mods` and `Settings` show their icon only, with the text in the tooltip.

### 3.2 The floor menu (D9)

A click on the floor name opens a menu, 320 px wide. It is there in each layout, also when the building panel is in the layout. So the rule is the same at all times.

```
+----------------------------------------+
| [D] Demo Tower              1 live     |
|     /home/demo/tower                   |
| [S] Second Floor     2 live, 1 asks    |
|     /home/demo/second                  |
| [G] gone                    missing    |
| -------------------------------------- |
|     Open a folder...                   |
+----------------------------------------+
```

- A row has the name, the path and the count line of the floors list of today (`BuildingColumn.svelte:162-168`). The open floor has a left border of 2 px in `--accent`.
- A missing floor is dimmed and cannot open (as `BuildingColumn.svelte:157`).
- "Open a folder..." opens the system folder dialog (the one that `BrowseButton.svelte` uses), then opens the floor. If the folder has no floor, the "Create one?" form of `BuildingColumn.svelte:125-143` shows as a dialog.
- "forget" is not in this menu. It stays in the panel `builtin/floors`.
- Keys: `↑` `↓` move, `Enter` opens, `Esc` closes.

### 3.3 The attention block

The states and the texts of `TopStrip` do not change (`ui/src/lib/components/TopStrip.svelte:2-18`). Only the place changes.

| State | Bar |
|-------|-----|
| Nothing needs attention | As in 3.1. |
| One or more questions, or one or more requests | The whole bar turns amber, as the strip does today. The amber rows of today sit between the path and `Layout ▾`. The path hides first. |
| The folder of the open floor is gone | The whole bar turns red, with "Forget this floor" and "Check again". A question is an amber box in it. |
| Edit mode, preview, safe mode | The bar shows the mode (sections 5.3, 7.3, 7.6). The attention block stays, left of the buttons of the mode. A question always shows. |

## 4. The default layouts

### 4.1 The layout "Default" (M1)

The operator decided on 2026-11-23: there is no "Day 1" layout that is fixed in code. The new default layout ships in M1, with the layout host.

```
1280 x 800

+------------------------------------------------------------------------------------------+
| AGENT TOWER | [D] Demo Tower v  /home/demo/tower               [Layout v] [Mods]    [Settings] |  30
+----------------------+--------------------------------------------+----------------------+
| [D] A demo project   | (Floor view) (Hierarchy)                   | TASKS  4 open  [+New] |
| with a CEO, a ...    |                                            | [Everyone v] [Search] |
| [Run setup] [More v] |          room, 700 px wide                 |                      |
+----------------------+          (400 px today)                    | v In progress      1 |
| AGENTS  4      1 asks|                              [+] [-] [fit] | | T-2 Write the login|
| Ada, CEO  [start][..]+============================================+                      |
| o Ada   CEO     ASKS | o Ada   o Lin                    (tabs)    | v Review           1 |
| o Maya  Project Man. +--------------------------------------------+ | T-3 Check the build|
| o Lin   Engineer     |                                            |                      |
| o Sam   Engineer     |   terminal of the active tab               | v Blocked          1 |
| [+ employee]         |   (core, not a mod)                        | | T-4 Pick the colour|
+----------------------+                                            |                      |
| TEAM ACTIVITY        |                                            | v To do            1 |
| 12:41 Ada asks: ...  |                                            | | T-5 Plan the relea.|
| 12:40 Maya -> Lin: . |                                            |                      |
+----------------------+                                            | v Done             1 |
| (Building) (Floors)  |                                            | | T-1 Add a hello pa.|
|    building art      |                                            |                      |
+----------------------+--------------------------------------------+----------------------+
```

```
row
 ├─ column                                  320 px   (min 240, max 640 px)
 │   ├─ panel  builtin/office-header        104 px
 │   ├─ panel  builtin/agents               weight 3
 │   ├─ panel  builtin/team-activity        weight 2
 │   └─ stack  [ builtin/building | builtin/floors ]   weight 3
 ├─ column                                  weight 1 (min 480 px: WORK_MIN, sizes.ts:17)
 │   ├─ stack  [ builtin/office-room | builtin/hierarchy ]   weight 42
 │   └─ core: terminal                                       weight 58
 └─ stack  [ builtin/task-board ]           260 px   (BOARD_DEFAULT, sizes.ts:15)
```

- The left column is 320 px in the file. The rule "25 % of the window, from 260 to 360 px" of today (`ui/src/lib/sizes.ts:50-53`) goes away: a layout file holds pixels or weights.
- `builtin/office-header` is 104 px high. The description of the floor is cut after 2 lines, with the full text in the tooltip.
- The 3 weighted children of the left column share the height that the floor header leaves: 666 px at 1280 × 800 (800 less the app bar of 30 px and the 104 px). That gives about 250 px for the agents, 166 px for the team activity and 250 px for the building.
- The team activity always shows. The rule that hides it today (`Office.svelte:21-27`) goes away.
- The room has the full centre width: 700 px at 1280 × 800, in place of 400 px. The info panel of the office and its handle go away (`Office.svelte:73-82`, `:109-118`).
- The stack with the task board can collapse to a strip of 36 px (`BOARD_STRIP`, `sizes.ts:19`), with the button `»` of today.
- The building has its first floor at the bottom (`BuildingColumn.svelte:33-39`), so it sits at the bottom of the column.

### 4.2 The panel `builtin/floors`

It holds the "Open folder" form and the floors list of today (`BuildingColumn.svelte:90-183`). The list is always open: the `details` element of `BuildingColumn.svelte:145` goes away. When `store.pendingCreate` is set (`BuildingColumn.svelte:125`), the host makes the tab "Floors" the active tab of its stack, so the "Create one?" form shows. If the panel is not in the layout, the form shows as a dialog (section 3.2).

### 4.3 The panel `builtin/agents` from M1

```
+--------------------------------+
| AGENTS  14              2 ask  |  24 px title row (in the panel, not the edit header)
| Ada, CEO          [start] [...] |  employee bar: the selected employee, fixed height 56 px
| -------------------------------|
| o Ada    CEO              ASKS |
| o Maya   Project Manager       |  roster, scrolls
| ...                            |
| [+ employee]                   |
+--------------------------------+
```

- The title row is new: 24 px high, padding 0 8 px. Left: "AGENTS" and the number of employees, in the style of the `h3` "Team activity" (`TeamActivity.svelte:32`).
- Right, only when one or more employees ask or need the operator: `<n> asks` in `--st-question`. A click scrolls the list to the first such row and selects it. Text for one: "1 asks". For more: "3 ask".
- The employee bar has a fixed height of 56 px. With no selection it shows its hint of today ("Click a character or a tab to select an employee.").
- The roster of today is under it, with no change (`Roster.svelte:19-`). In a column of 320 px it has one column of rows (the columns are 240 px wide at the least when there is room, `Roster.svelte:60`). The roster scrolls. The title row and the employee bar do not scroll.

**Change against T-3.** In T-3 the employee bar was under the roster. Here it is above the roster, at a fixed place. Reason: under the roster, the bar moves when the number of employees changes, and the list jumps when the selection changes.

### 4.4 The layout "Focus" (M1)

A second built-in layout, for work in the terminal. It has no building and no floor header. The floor menu of the app bar changes the floor (D9).

```
+------------------------------------------------------------------------------------------+
| AGENT TOWER | [D] Demo Tower v  /home/demo/tower                 [Layout v] [Mods]    [Settings] |
+------------------+---------------------------------------------------+-------------------+
| AGENTS  4        | o Ada   o Lin                          (tabs)     | (Tasks)(Floor view)(Hierarchy)
| ...              +---------------------------------------------------+                   |
|                  |                                                   |                   |
+------------------+   terminal, full height                           |                   |
| TEAM ACTIVITY    |                                                   |                   |
| ...              |                                                   |                   |
+------------------+---------------------------------------------------+-------------------+
```

```
row
 ├─ column                                  280 px   (min 200)
 │   ├─ panel  builtin/agents               weight 3
 │   └─ panel  builtin/team-activity        weight 2
 ├─ core: terminal                          weight 1 (min 480 px)
 └─ stack  [ builtin/task-board | builtin/office-room | builtin/hierarchy ]   320 px
```

### 4.5 A window that is too small

- Each read of a size clamps it to the minimums, as today (`layout.svelte.ts:5-6`).
- When the minimum widths of a row do not fit, a stack that touches the right window edge collapses to its strip of 36 px. If that is not sufficient, a stack at the left edge collapses.
- When the minimum heights of a column do not fit, the column scrolls.
- The terminal never collapses.
- A collapsed strip shows the icon of the active panel (16 × 16 px) and, if the panel gives one, a badge. The task board gives its count of open tasks, as today.

### 4.6 The layout menu, save and reset (D8)

`Layout ▾` in the app bar, 260 px wide:

```
+-------------------------------+
| ● Default             changed |
|   Focus                       |
|   Pixel HQ                    |
| ----------------------------- |
|   Edit layout    Ctrl+Shift+L |
|   Save as a new layout...     |
|   Reset "Default"             |
| ----------------------------- |
|   Manage layouts...           |
+-------------------------------+
```

- The app saves each change to the active layout at once. There is no "Save" button.
- A built-in layout or an installed layout is a source that the app never changes. The changes of the operator are a changed copy. The row shows `changed` in `--dim`. (AGREED WITH VIKTOR, point 2.) The app keeps the copy in its state folder, `~/.config/dev.agenttower.app/layouts/<name>.json`, not in the agent folder. The app writes a file in `~/.config/agent-tower/layouts/` only for `Save as a new layout...` (a new file).
- The copy wins while it exists. When the source file changes on disk and a copy exists, the row shows `changed on disk` in `--st-question` in place of `changed`, and toast T14 shows (8.2). After a restart the row keeps this text: it uses the flag `sourceChanged` of `layouts_list` (AGREED WITH VIKTOR, point 12). The app does not apply the new source until the operator resets.
- `Reset "<name>"` deletes the changed copy. The entry is disabled when the layout has no change. The first click changes the text to `Sure? Reset "<name>"` for 3 s; the second click does it. This is the pattern of `ConfirmButton.svelte:7`.
- `Save as a new layout...` asks for a title in a small dialog (one text field, `Save` and `Cancel`). The app makes the file name from the title: lower case, each run of other characters becomes `-`, at most 40 characters (the pattern of the contract 7.1). The line under the field shows it: "File: layouts/<name>.json" in 11 px `--mono` `--dim`. The title goes into the field `title` of the layout, so `layout_save_as(new_name, layout)` needs no change. When the name exists, the app adds a number: `mine-2`, then `mine-3` (AGREED WITH VIKTOR, point 12); the file line shows the final name. A title that gives no letter or digit gives "Use at least one letter or digit." The new layout becomes active. The source layout goes back to its state with no change.
- A click on a layout name applies it at once. The terminal keeps its session, its text and its scroll position: with the overlay layer its node does not move (T-18 spec 11.4 items 2 and 4).
- If the layout names a theme (the `theme` field of T-2 section 6), a switch in this menu does not change the theme. Only "Apply" in the Mods window offers it. (AGREED WITH VIKTOR, point 1: the `theme` field is a hint only.)
- `Manage layouts...` opens the Mods window on the tab "Layouts".
- Until the Mods window exists (M1.6b), the menu has the entry `Remove "<name>"` under `Reset "<name>"`, for the active layout when it is a user layout (T-119). It uses the "Sure?" step and the tooltip of the texts E5: "This deletes the layout file and your changes to it." A built-in layout has no `Remove`. `Manage layouts...` comes with M1.6b.
- The "Sure?" text of `Reset` and `Remove` is the text of `docs/guide/v1-texts.md` E5: `Reset "<name>"? Click again` (T-119).

## 5. The edit mode (D7)

### 5.1 What works at all times

- Drag of a line between two panels. Double-click on the line resets the two sizes to the values of the layout source (`ResizeHandle.svelte:98`). Arrow keys on a focused line move it 16 px (`KEY_STEP`, `sizes.ts:23`; `ResizeHandle.svelte:72-73`).
- A click on a tab of a stack.
- Collapse and open of a stack at a window edge.

Each drag shows a cover layer over the whole window, from the pointer down to the pointer up. Without it a mod frame takes the pointer and the drag stops (P2, T-6 item (d)).

**A drag that ends outside the window** (spec 11.4 rule 12). A `pointerup` outside the window, a `pointercancel` or a lost pointer capture cancels the drag. This is for each drag: a line between panels, and in edit mode a tab title, a grip or a catalog card.

- Nothing changes: the panel stays where it was, a line keeps its size, the tree gets no operation, and `Undo` gets no step.
- The cover layer, the drop zone preview and the dragged ghost go away at once.
- No text of the page is selected (the host sets `user-select: none` during the drag).
- No toast and no other text: nothing changed, so there is nothing to tell. **DECISION (default, operator can change at the gate)**.

**The keyboard focus after a layout change** (spec 11.4 rule 10). Before each change of the box or the place of the terminal (a layout switch, a move, a resize, a tab change in its stack, a collapse, the end of the edit mode), the host notes whether the focus was in the terminal of the active tab. After the change, it gives the focus back, if the terminal had it and `mayFocusTerminal` permits it (`ui/src/lib/focus.ts:33-38`). The operator sees no change: the cursor stays solid and the keys go on to the agent.

**The "no focus" sign** (spec 11.4 rule 10). It tells the operator that typed keys do not go to the agent.

```
+------------------------------------------------------ - - - - - - - - - - -+
: $ claude                                          [ Click here to type ]  :
:                                                                            :
: > the reply of the agent ...                                               :
:                                                                            :
: > _   (hollow cursor)                                                      :
+- - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - +
```

- When it shows: the window has the focus, the active tab has a live session (not `starting` and not `stopped`), the edit mode is off, no modal is open, and the focus is not in the terminal but the terminal may take it. That is: `mayFocusTerminal(document.activeElement, modalIsOpen)` is true and `document.activeElement` is not inside the `.xterm` of the active tab (`ui/src/lib/focus.ts:33-38`). So the sign does not show while the operator types in another field (a search, a form), because there the keys go somewhere.
- Timing: it shows 300 ms after the focus leaves the terminal, so a layout change that gives the focus back does not make it flicker. It goes away at once when the terminal gets the focus.
- The border: an outline of 1 px dashed `--dim` (`--tower-dim` from M2) around the terminal box, inside its edge (`outline-offset: -1px`). An outline, not a border, so the box keeps its size and the terminal does not resize.
- The chip: at the top right of the terminal box, in the place and the style of the starting strip of today (`ui/src/lib/components/TerminalPane.svelte:215-225`: `top: 8px`, `right: 18px`, padding 3 px 9 px, background `rgba(16, 24, 38, 0.92)`, border 1 px `--line`, radius 6 px, 12 px). Text "Click here to type" in `--dim`; on hover `--text`.
- The chip is a button. A click on it, or a click anywhere in the terminal, gives the focus to the terminal. Its tooltip: "Keys do not go to <name> now. Click to type to <name>." Keyboard: `Tab` reaches it as each button; `Enter` on it gives the focus to the terminal.
- The xterm cursor is hollow with no focus, as today. The sign adds to it, because a hollow cursor is easy to miss.
- A key typed with no focus goes to no terminal (spec 11.4 rule 10). The sign is the only reaction; no toast.
- The sign is not shown in a hidden tab, in a terminal of a `stopped` session (its note "…stopped" shows, `TerminalPane.svelte:106`), or while the session is `starting` (its strip holds the same place).

**The scroll place after a width change** (spec 11.4 rule 11). A terminal that was at the bottom stays at the bottom. Else the first line of its view stays at the top. No text on the screen.

### 5.2 Enter and leave

- Enter: `Layout ▾` → `Edit layout`, or `Ctrl+Shift+L`. The app catches the key in the capture phase, as it does for `Ctrl+Shift+D` (`+page.svelte:65-73`). If not, the terminal sends it to the CLI.
- `Done`, or `Ctrl+Shift+L` again: keep the changes and leave.
- `Cancel`, or `Esc` with nothing picked up: put back the layout of the moment that the mode started, and leave.
- After the mode the keyboard focus goes back to the terminal, if the rule of `mayFocusTerminal` permits it (`ui/src/lib/focus.ts:33`). This is the same rule as after each other layout change (5.1). A move of the terminal removes its focus (T-6, finding 1); the host gives it back. If the terminal had no focus, the "no focus" sign of 5.1 shows.

### 5.3 The screen in the mode

```
+------------------------------------------------------------------------------------------+
| EDIT LAYOUT  Default      [+ Add panel] [Undo] [Reset]                  [Cancel] [Done]    |
+----------------------+--------------------------------------------+----------------------+
| :: Floor           x | :: Floor view | Hierarchy                x | :: Tasks           x |
| .................... | .......................................... | .................... |
+----------------------+ .......+----------------------------+..... | .................... |
| :: Agents          x | .......|  preview of the drop       |..... | .................... |
| .................... | .......+----------------------------+..... | .................... |
+----------------------+============================================+ .................... |
| :: Team activity   x | :: Terminal                      (locked)  | .................... |
+----------------------+ .......................................... | .................... |
| :: Building | Floors x .......................................... | .................... |
+----------------------+--------------------------------------------+----------------------+
```

- The app bar has a bottom border of 2 px in `--accent`. Left: "EDIT LAYOUT" and the layout name. The floor menu, `Layout`, `Mods` and `Settings` hide. The attention block stays.
- Each stack shows a header of 24 px: background `--panel-2`, a grip `::` (12 px wide), the tab titles (12 px text), and `×` at the right (24 × 24 px). A stack with one panel shows its header too.
- `×` removes the active panel of the stack.
- The header of the terminal shows `(locked)` in `--dim` in place of `×`. Tooltip: "The terminal is part of the app. You can move it. You cannot remove it."
- The content of each panel has an opacity of 0.4 and is inert (the pattern of `ui/src/lib/modal.ts:7-9`). The terminal is inert too in the mode: a key must not go to the CLI.
- A panel cannot be smaller than its minimum. A line stops there.

### 5.4 Actions

| Action | Pointer | Keyboard |
|--------|---------|----------|
| Move a panel | Drag its tab title. | Focus the tab title (`Tab` goes from header to header). `Enter` or `Space` picks it up. Arrows choose the target stack. `Tab` goes through its 5 zones. `Enter` drops. `Esc` puts it back. |
| Move a whole stack | Drag the grip `::`. | Focus the grip, then the same keys. |
| Split | Drop on an edge zone. | The same. |
| Make tabs | Drop on the centre zone, or on a header. | The same. |
| Dock to a window edge | Drop on the window edge strip. | `Shift` + arrow while a panel is picked up. |
| Change the tab order | Drag a tab title in its header. | `Ctrl+←` and `Ctrl+→` on a focused tab title. |
| Add a panel | `+ Add panel` (section 5.7). | `Enter` on a catalog card. |
| Remove a panel | `×` | `Delete` on a focused tab title. |
| Undo | `Undo` | `Ctrl+Z` |
| Redo | — | `Ctrl+Shift+Z` |
| Reset | `Reset` | — |

- Remove does not ask. The panel goes back to the catalog. The mod stays installed. `Undo` brings it back.
- `Undo` holds each step since the mode started. It is disabled when there is none.
- `Reset` in the bar does the same as `Reset "<name>"` in the menu, with the same "Sure?" step. In the mode, `Undo` can take it back.

### 5.5 Drop zones

For a target stack of width W and height H:

| Zone | Area | Result |
|------|------|--------|
| Left | x from 0 to 25 % of W | A new stack at the left of the target, with 50 % of its width. |
| Right | x from 75 % to 100 % of W | The same, at the right. |
| Top | y from 0 to 25 % of H, between the left and right zones | A new stack above, with 50 % of its height. |
| Bottom | y from 75 % to 100 % of H, between the left and right zones | The same, below. |
| Centre | the remaining area, and the header | A new tab in the target stack, at the end, or at the place of the pointer in the header. It becomes the active tab. |
| Window edge | a strip of 24 px along each edge of the layout host | A new full-height column (left, right) or full-width row (top, bottom). Its size is the `min` of the panel, and 240 px at the least. |

- The top edge (T-118): in the edit mode each stack at the top has its header in the top 24 px, and a drop on a header makes a tab. So the top edge zone is only the first 8 px of the host. Below them the header wins. The left, right and bottom strips come before the headers. `Shift` + `↑` docks to the top edge with the keyboard.

- The preview is a rectangle at the exact place and size that the panel gets: border 2 px `--accent`, fill `--accent` at 20 % opacity. It moves with no animation.
- An edge zone is not available when the new stack and the target cannot both keep their minimum. Then only the centre zone shows for that target.
- A drop outside each zone, or `Esc`, puts the panel back.
- While a panel is picked up, its tab title follows the pointer at 80 % opacity.

### 5.6 What the tree does after a change

- A stack with no panel left goes away, and its neighbours take its space by their weights.
- A row or a column with one child becomes that child.
- A row in a row, or a column in a column, merges into one. (P4 found that a library refuses this shape, T-8 section 1. We forbid it too, so the file is always simple.)

### 5.7 The panel catalog

`+ Add panel` opens a drawer at the right of the window, 320 px wide, over the layout. It stays open until `×` or `Done`. The layout stays in view and takes drops.

```
+------------------------------+
| ADD A PANEL               x  |
| [ Search panels           ]  |
|                              |
| AGENT TOWER                  |
| +--------------------------+ |
| | [ic] Agents              | |
| |      in the layout       | |
| +--------------------------+ |
| | [ic] Hierarchy     [Add] | |
| +--------------------------+ |
|                              |
| TEAM PULSE  1.0.0            |
| +--------------------------+ |
| | [ic] Team pulse    [Add] | |
| +--------------------------+ |
|                              |
| WEATHER  0.3.0          off  |
|   Turn the mod on to use     |
|   its panels.     [Review]   |
| ---------------------------- |
| Get more panels: tell an     |
| agent to add a mod.          |
| [Copy the prompt]            |
+------------------------------+
```

- One group for each mod, the built-in group first, then by name. The group title is the mod name and its version, 11 px, upper case, `--dim`.
- A card is 56 px high, with a gap of 6 px: icon 32 × 32 px, the panel title, and `Add` or the text `in the layout` in `--dim`.
- `Add`, or a drop of the card, adds the panel. `Add` uses the `place` hint of the panel (AGREED WITH VIKTOR, point 13): `left`, `right`, `bottom` = a new stack at that window edge; `center` = a new stack above the terminal, with half of its slot; `tab:<full panel id>` = a tab in the stack that holds that panel, for example `tab:builtin/task-board` or `tab:weather/main`. The default is `right`. When the hint is not possible (the target panel is not in the layout), `right` applies. An unknown `place` value in a manifest gives a warning of `check` and the value `right`; the mod still loads (`docs/spec.md:907`, test S-20, T-66).
- A click on a card that is `in the layout` flashes that panel: border 2 px `--accent` for 1.5 s.
- The search filters by panel title and mod name. With no result: "No panel has this name."
- In M1 and M2 the drawer has only the group "AGENT TOWER", and the bottom block is absent. The mod groups and the bottom block come with M3.
- `Copy the prompt` copies the install sentence (section 12.2, item E1) with `<url>` as the last word.

## 6. Panel slots, the Mods window and the review

### 6.1 The states of a panel slot

Each state is a card in the centre of the slot. The slot keeps its size. The other panels work.

The card: max width 320 px, padding 16 px, background `--panel`, border 1 px `--line`, radius as the app. A pixel icon of 32 × 32 px, the title (14 px, `--text`), the body (12 px, `--dim`), then the buttons with a gap of 8 px. When the slot is narrower than 200 px or lower than 140 px, the card shows the icon and the title only, and a click opens the full card in a popover.

| # | State | When | Icon (section 12.1) | Title | Body | Buttons |
|---|-------|------|---------------------|-------|------|---------|
| S1 | Loading | The panel loads. | none | none | The spinner (`Spinner.svelte`). After 3 s: "Still loading <panel>…" | none |
| S2 | Slow | No answer after 10 s. | K10 | "<panel> does not answer" | "Mod: <mod> <version>" | `Wait` `Reload` `Turn the mod off` |
| S3 | Error at load | The panel fails to load. | K11 | "<panel> cannot load" | "Mod: <mod> <version>", then the first line of the error in `--mono`. | `Reload` `Copy error` `Turn the mod off` |
| S4 | Crash at run | The panel fails while it runs. | K11 | "<panel> stopped" | The same as S3. | `Reload` `Copy error` `Turn the mod off` |
| S5 | Off after crashes | 3 crashes in 60 s. | K11 | "<mod> is off" | "It stopped 3 times in one minute." | `Turn on` `Copy error` `Remove from layout` |
| S6 | Missing mod | The layout names a mod that is not installed. | K12 | "This layout needs the mod <mod-id>" | "It is not installed." | `Copy the install prompt` `Remove from layout` |
| S7 | Mod is off | The mod is installed and off. | K13 | "The mod <mod> is off" | none | `Turn on` `Remove from layout` |
| S8 | Needs review | The mod waits for the operator. | K14 | "<mod> waits for your review" | none | `Review` |
| S9 | Wrong version | The mod needs an SDK version that the app does not have. | K11 | "<mod> does not fit this version of Agent Tower" | "It needs API <n>." | `Copy error` `Remove from layout` |
| S10 | Empty stack | Edit mode only: the last panel left a stack, before the tree removes it. | K15 | "Empty" | "Drop a panel here." | `+ Add panel` |

- A built-in panel can show S3 and S4 only. Then the body is "This is a part of Agent Tower." and the buttons are `Reload` and `Copy error`.
- S3 for a mod with an inline script: one line above the error text, 12 px `--st-question`: "This mod has an inline script. <NAME> blocks inline scripts." (E4 of `docs/guide/v1-texts.md`). It shows only when the validation of the mod gave the inline-script warning of `check` (contract 11). The UI takes that warning from the field `warnings: string[]` of `mods_list` (AGREED, Viktor and Ines, T-52; written by Tomas in T-40: `docs/ipc-mods.md:713`, rule at `:719`). The entry is the E4 text itself, with no `warning: <file>:` prefix. With an empty list the line does not show.
- `Turn on` for a mod that was never approved opens the review dialog (6.4).
- `Remove from layout` works out of edit mode too. A toast offers `Undo`.
- `Copy error` copies a text for an agent: the mod id, the version, the path of the mod folder, the path of the file `errors/mod-<id>.error` (`.swarm/worktrees/T-18/docs/ipc-mods.md:38`, `:147`), and the full error text. The exact text is E6 of `docs/guide/v1-texts.md` ("For a mod"). The operator pastes it to an agent.
- `Copy error` of a built-in panel (S3, S4) copies the text E6 "For a built-in panel": the panel id, the version of the app, and the error. It names no file to repair, because a built-in panel has no file of the operator (T-52).
- `Copy the install prompt` in S6 copies the install sentence with the source URL, if the layout package gives one. If not, with the mod id.
- A panel with nothing to show is not a card of this table. The panel decides its text. The texts of today stay: "No floor yet." (`BuildingColumn.svelte:179`), "Nothing yet. Changes of the team show here." (`TeamActivity.svelte:34`).
- A panel in a tab that is not active stays alive. It gets `visibility: hidden` and keeps its last box (P4, `.swarm/worktrees/T-8/ui/src/lib/probe/HandTree.svelte:69-73`). A tab switch does not load it again. (AGREED WITH VIKTOR, point 8.)
- A move of a mod frame node in the DOM reloads the frame (P4). The overlay layer does not move the node when a panel moves in the tree. So a tab switch and a move in edit mode do not reload a mod panel.
- A mod must still accept a reload at any time (the SDK says so). A reload shows S1 again. The app reloads a mod panel after `Reload`, after a change of its files (8.4), and when the operator leaves safe mode.

### 6.2 The Mods window

A modal, with the rules of `modal.ts` (focus stays inside, the page behind is inert, `Esc` and a click on the backdrop close it). Size 880 × 600 px. In a smaller window: the window less 48 px on each side. The list is 320 px wide.

The tabs: `Mods <n>`, `Layouts <n>`, `Themes <n>`. The count does not include the built-in items. Milestones: the window is "Mods" from M1. In M1 it has the tabs `Mods` (the built-in panels only) and `Layouts`; M2 adds `Themes`; M3 adds the third-party mods to the tab `Mods`.

```
+----------------------------------------------------------------------------------+
| MODS                                                             [Reload]     x  |
| (Mods 3) (Layouts 1) (Themes 1)                          [ Search            ]   |
+--------------------------------------+-------------------------------------------+
| NEEDS YOUR REVIEW                    |  [icon]  Team pulse              1.0.0    |
| > Team pulse    1.0.0   new   (off)  |  github.com/owner/repo                    |
|                                      |  A mod from a URL                         |
| ON                                   |                                           |
|   Weather       0.3.0  update (on )  |  Shows the activity of the team as a      |
|                                      |  chart.                                   |
| OFF                                  |                                           |
|   Token meter   0.2.1         (off)  |  PANELS    Team pulse      [Add to layout]|
|                                      |                                           |
| BUILT IN                             |  THIS MOD CAN                             |
|   Agent Tower panels (8)             |  o  Read the floor: employees, sessions,  |
|                                      |     tasks, messages, activity, and the    |
|                                      |     names and folders of your other floors|
| ------------------------------------ |                                           |
| Add a mod: tell an agent             |  FILES  ~/.config/agent-tower/mods/       |
| [ https://github.com/...           ] |         team-pulse      [Open folder]     |
| [Copy the prompt]                    |                                           |
|                                      |  [Turn on]  [Copy the update prompt]  [Remove]
+--------------------------------------+-------------------------------------------+
```

The list:

- 4 groups, in this order: `NEEDS YOUR REVIEW`, `ON`, `OFF`, `BUILT IN`. A group with no row does not show. In a group the rows are in order of the name.
- A row is 36 px high: name, version (`--dim`), one badge, a switch.
- Badges, 11 px, border 1 px in their colour: `new` (`--accent`: never approved), `update` (`--st-working`: the manifest version differs from `approvedVersion`, AGREED WITH VIKTOR, point 12), `needs review` (`--st-question`), `error` (`--danger`), `local` (`--dim`), `auto-update` (`--dim`). When a row has more than one, it shows the first of this order: `error`, `needs review`, `new`, `update`, `local`, `auto-update`.
- The switch of a mod that needs a review opens the review dialog. It does not turn the mod on.
- The row "Agent Tower panels (8)" has no switch. Its detail lists the 8 panels with `Add to layout` for each one.
- `Reload` in the title bar reads the folders again. It is the fallback when the watcher misses a change (T-2 section 8).
- Empty list (no third-party mod): the groups do not show. Text: "No mod yet. Tell an agent to add one." The block "Add a mod" is under it.
- "Add a mod": the label "Add a mod: tell an agent.", a URL field with the placeholder "https://github.com/…", and `Copy the prompt`. The button is disabled while the field is empty. After a click its text is "Copied" for 2 s. The app installs nothing itself.
- The search field (title bar, each tab) filters the list of the active tab by name. With no result, the list shows "Nothing has this name." in 12 px `--dim`, at the top of the list (E9 of `docs/guide/v1-texts.md`). The bottom block stays.

The detail of a mod:

- Icon 32 × 32 px, name, version. The source URL (a link, it opens in the browser), or "A local mod". The app does not name the installer or the install time: the record of a mod has neither (`.swarm/worktrees/T-18/docs/ipc-mods.md:130`).
- The description of the manifest.
- `PANELS`: each panel with `Add to layout` (disabled, with the text `in the layout`, when a `single` panel is there). `Add to layout` closes the window, adds the panel with its `place` hint and flashes it.
- `THIS MOD CAN`: the lines of 6.3.
- `FILES`: the folder path and `Open folder`.
- The checkbox of 6.5, for a mod that is on.
- Buttons: `Turn on` or `Turn off`; `Copy the update prompt` (only for a mod with a source URL); `Remove`. There is no button that copies a remove sentence for an agent: `Remove` is a command of the app (`mod_remove`), and an agent that deletes the folder is the case of toast T7. So the sentence E1.6 of `docs/guide/v1-texts.md` does not show (T-52: Elise removes it).
- `Remove` has the "Sure?" step. Before the second click the detail shows: "This deletes the folder of the mod, its approval and its saved data. Its panels leave your layouts." (AGREED WITH VIKTOR, point 6: `Remove` is the app command `mod_remove(id)`. The app deletes `mods/<id>/`, the approval record and the storage of the mod after the "Sure?" step.)
- After `Remove`, the host removes each leaf of the mod from the active layout and from each changed copy (4.6). If the active layout has no changed copy, this makes one. A stack with no panel left goes away, as in edit mode. Toast T13 shows (8.2). T7 does not show for a removal by the app: the field `byApp` of `mods-changed` is true for it (`.swarm/worktrees/T-18/docs/ipc-mods.md:623`, `:630`).
- A layout source that holds a leaf of the mod keeps it, because the app does not change a source file. When the operator applies that layout, the slot shows S6.
- `Copy the update prompt` copies a sentence for an agent. The app never downloads a mod itself (AGREED WITH VIKTOR, point 6).
- A mod with an error shows the error text in `--mono` in a box with a border of 1 px `--danger`, and `Copy error`.

The tab "Layouts": the same list and detail. Groups: `ACTIVE`, `INSTALLED`, `BUILT IN`. The detail has the list "NEEDS THESE MODS" with `installed`, `off` or `missing` for each one, and the buttons `Apply`, `Preview`, `Reset` (when changed), `Remove`. A built-in layout has no `Remove`. `Remove` has the "Sure?" step. Then the app command `layout_delete(name)` deletes the layout file and its changed copy. If the layout was active, the app uses `default` (AGREED WITH VIKTOR, point 11; `.swarm/worktrees/T-18/docs/ipc-mods.md:604`, `:618`). With a `theme` field: the checkbox "Also use its theme "<name>"", checked when that theme is installed.

The tab "Layouts", texts (E1, E5, E9 of `docs/guide/v1-texts.md`):

- Before the second click of `Remove`, the detail shows: "This deletes the layout file and your changes to it."
- Under the list, the block "Add a layout: tell an agent.", with the URL field (placeholder "https://github.com/…") and `Copy the prompt` (sentence E1.2). The same rules as the block of the tab Mods.
- The groups `ACTIVE` and `BUILT IN` always have rows (the built-in layouts). When the floor has no installed layout, the group `INSTALLED` shows one row of text in place of its rows, 12 px `--dim`: "No installed layout yet. Tell an agent to add one, or use "Save as" in the layout menu."

The tab "Themes": section 7.2.

### 6.3 The permission lines and the three levels

The level has a sign and a colour, so the colour is not the only signal.

| Level | Sign | Colour | Capability (T-2 section 5) | Line on the screen |
|-------|------|--------|----------------------------|--------------------|
| 1 Read | `o` | `--dim` | `floor:read` | "Read the floor: employees, sessions, tasks, messages and activity, and the names and folders of your other floors" (level and text depend on P1b: table "Blocked text" below) |
| 3 High | `!!` | `--danger` | `tasks:write` | "Make and change tasks. Your employees act on tasks." |
| 2 Change | `!` | `--st-question` | `sessions:control` | "Start and stop the sessions of your employees" |
| 2 Change | `!` | `--st-question` | `attention:write` | "Mark a request for you as done" |
| 2 Change | `!` | `--st-question` | `floor:control` | "Open another floor" |
| 3 High | `!!` | `--danger` | `net:<host>` | "Send data to and get data from <host>" |

- The lines are in order of the level, the highest first.
- `employees:write` is not in V1.0 (T-18, `.swarm/worktrees/T-18/docs/spec.md:678`, V16): an employee file holds its permission policy and its role text, and a mod must never change the permission policy. So the table has 6 lines.
- `tasks:write` is level 3, in this note and in the contract (gate 1, T-24 finding 10; the contract row `.swarm/worktrees/T-18/docs/ipc-mods.md:163` changes from 2 to 3, AGREED WITH VIKTOR, point 12). Reason: an employee acts on a task that it gets, and an employee has a shell. So a mod with `tasks:write` can give work to an agent with a shell. **DECISION (operator, 2026-11-24)**: decision 4 of T-24.
- `sessions:control` cannot send a first message with a start, and a mod cannot send a message to an employee (T-18, `.swarm/worktrees/T-18/docs/spec.md:679`, V17). So its line says only "start and stop".
- The default rights (draw its panel, show a toast, keep its own settings, read the theme tokens; `.swarm/worktrees/T-18/docs/ipc-mods.md:161`) are not lines. One sentence under the list says it: "Each mod can also draw its panel, show a notice and keep its own settings."
- Some mods get a warning box under the list, border 1 px `--danger`. Which mods and which text: the table "Blocked text" below.
- A mod with no capability in the manifest shows: "This mod asks for no access to your floor."
- M3 has only the capability `floor:read` (T-18, decision 2). The other capabilities come with M4. The dialog is the same. The level of `floor:read` depends on P1b (table below).
- V1.0 has no line for a terminal, a file or a program, because no mod can get these (D4).

**Blocked text.** Probe P1 found that a frame can send data out by a navigation of itself, with no `net:` capability (T-5, fact 2). No control for this is proven (AGREED WITH VIKTOR, point 4). T-18 names two candidates: `frame-src tower-mod:` in the CSP of the parent page, and a navigation handler on the Rust side. Probe P1b must pass before M3. Until P1b passes, no text of the app says or suggests that a mod with no `net:` line cannot reach the network.

The result of P1b selects one of two sets of text. The build uses one set only.

| | P1b passes | P1b fails (fallback) |
|---|------------|----------------------|
| Level of `floor:read` | 1 Read: `o`, `--dim` | 3 High: `!!`, `--danger` |
| Line of `floor:read` | "Read the floor: employees, sessions, tasks, messages and activity, and the names and folders of your other floors" | "Read the floor: employees, sessions, tasks, messages and activity, and the names and folders of your other floors, and send it out of this computer" |
| Mod with no `net:` line | One more sentence under the list: "This mod cannot use the network." | No sentence about the network. |
| Warning box | Only for `floor:read` with one or more `net:` lines: "This mod can read your tasks and messages, and it can send data to <host>." | For each mod with `floor:read`: "This mod can read your tasks and messages, and it can send them out of this computer." With a `net:` line too, the box adds: "It also gets data from <host>." |
| M3 | Has only level 1. | Has level 3 lines too. M3 still ships read-only mods (Viktor). |

The fallback text is honest because a frame can navigate itself to any address. So for the fallback, a mod with `floor:read` is the same risk as a mod with `floor:read` and `net:`.

### 6.4 The review dialog (D5)

A modal, 480 px wide. It opens from: the toast of a new mod, a switch or `Turn on` in the Mods window, the card S7 or S8, the catalog.

```
+------------------------------------------------------+
| Turn on "Team pulse"?                                |
| Version 1.0.0, from github.com/owner/repo            |
|                                                      |
| This mod can:                                        |
|  !!  Send data to and get data from api.example.com  |
|  o   Read the floor: employees, sessions, tasks,     |
|      messages and activity, and the names and        |
|      folders of your other floors                    |
|  +------------------------------------------------+  |
|  | This mod can read your tasks and messages, and |  |
|  | it can send data to api.example.com.           |  |
|  +------------------------------------------------+  |
| Each mod can also draw its panel, show a notice and  |
| keep its own settings.                               |
|                                                      |
| [ ] Keep it on when its files change, if the         |
|     permissions stay the same.                       |
|                                                      |
| [Open the folder of the mod]                         |
|                              [Keep it off] [Turn on] |
+------------------------------------------------------+
```

- The focus starts on `Keep it off`. `Esc` and a click on the backdrop do the same as `Keep it off`.
- A mod with no source URL shows "A local mod, in ~/.config/agent-tower/mods/<id>" in place of the "from" line.
- After an update with more capabilities, the title is "Turn on "<mod>" again?", the second line is "Version 1.0.0 → 1.1.0" (from `approvedVersion` to the manifest version, AGREED WITH VIKTOR, point 12), and the list has two parts: "New in this version:" (the new lines) and "As before:" (the other lines, in `--dim`).
- After a change of the files with the same capabilities (a mod from a URL, checkbox off): the title is "Turn on "<mod>" again?", and the line "Its files changed. The permissions are the same." is above the list.
- A built-in panel needs no review.

**The limit of the review.** The review protects the operator from a mod that does more than they expect. It does not protect from an agent that wants to deceive: an agent has the file rights of the operator and can change the record of the approval (T-2 section 5, "Limits"). So the approval is hard to forge, not impossible to forge. No text of the app promises more.

### 6.5 "Keep it on when its files change"

The approval is bound to the files of the mod (T-2 section 5). Without a rule, each save of a file would turn the mod off, and hot reload would be impossible for a mod author.

- The checkbox is in the review dialog and in the detail of the mod. Label: "Keep it on when its files change, if the permissions stay the same."
- Default for a local mod (no `source` in the manifest): checked.
- Default for a mod from a URL: not checked.
- A change that adds a capability always turns the mod off until a review. The checkbox does not change that.
- A change that removes a capability keeps the mod on, with no dialog.
- A mod with the checkbox on shows the badge `auto-update`. A local mod shows `local` (it has the higher rank in the row).

## 7. The theme (D10, D11)

### 7.1 What a theme is, for the operator

- A theme is one file, `~/.config/agent-tower/themes/<name>.css`. It sets `--tower-*` tokens (T-2 section 7). The exact token names are in `docs/ipc-mods.md`.
- A theme changes colours, fonts, corners, border width and spacing. It cannot move or hide a part of the app.
- `user.css` is a second, optional file for an operator who wants free CSS. A new version of the app can break it. Safe mode turns it off.
- Two built-in themes: "Night" (the look of today, `ui/src/app.css:3-28`) and "Pixel" (the colours of Night, with square corners and a border of 2 px). Their ids are `night` and `pixel`. The ids of the built-in layouts "Default" and "Focus" are `default` and `focus` (T-18, `docs/ipc-mods.md`). The screen shows the name with a capital letter; a file and an error text use the id.
- The token list has 54 tokens, with `--tower-scene-bg` and `--tower-scene-frame` (contract 8.3: `.swarm/worktrees/T-18/docs/ipc-mods.md:564`, `docs/spec.md:893`).

Today the tokens cover only a part of the colours. The components hold colour literals (96 by my count in T-3 section 1.3, 70 hex literals by the count of Viktor in T-2 section 1; the two counts use a different pattern), the radius is a literal `6px` (`app.css:74`, `:116`, `:176`), and the terminal has its colours in code (`ui/src/lib/terminal.ts:41`). A theme changes only what has a token. So M2 starts with that work (T-2 section 7).

### 7.2 The tab "Themes"

The same list and detail as the tab "Mods". Groups: `ACTIVE`, `INSTALLED`, `BUILT IN`.

The detail of a theme:

- The name, the file path, `Open file`.
- A sample of 480 × 120 px that the app draws from the tokens of the theme: the swatches of the 11 base colours and the 6 status colours (each 32 × 32 px, with its token name under it in 10 px `--mono`), one line of text in each of the 3 fonts, one button and one field.
- Warnings (7.4), if there are some.
- Buttons: `Preview`, `Apply`, `Remove` (not for a built-in theme), (no `Edit` in V1.0: 7.7). `Remove` has the "Sure?" step. Then the app command `theme_delete(name)` deletes the theme file. If the theme was active, the app uses `night` (AGREED WITH VIKTOR, point 11; `.swarm/worktrees/T-18/docs/ipc-mods.md:607`).

Under the list: "Add a theme: tell an agent.", with the URL field (placeholder "https://github.com/…") and `Copy the prompt` (sentence E1.3), as for a mod.

- Before the second click of `Remove`, the detail shows: "This deletes the theme file." (E5 of `docs/guide/v1-texts.md`).
- When the floor has no installed theme, the group `INSTALLED` shows one row of text, 12 px `--dim`: "No installed theme yet. Tell an agent to add one." (E9). The groups `ACTIVE` and `BUILT IN` keep their rows.
- One line for `user.css`: "user.css: on" or "user.css: no file", with `Open folder`.

### 7.3 The preview bar

`Preview` (of a theme or of a layout) closes the Mods window and applies the item to the whole app. The real app is the preview. The app bar shows:

```
| PREVIEW  theme "Paper"                                          [Go back]  [Keep] |
```

- The bar has a bottom border of 2 px in `--accent`. The floor menu and the 3 buttons hide. The attention block stays.
- `Keep` makes the item the active one. `Go back` or `Esc` puts the old one back. The two leave the preview.
- The app is fully usable in the preview. The operator can type in the terminal.
- A preview of a layout does not change the changed copy of the active layout.
- If the app closes in a preview, the next start uses the old item.
- A preview of a layout that needs missing mods shows one more text in the bar: "2 mods are missing". The slots show the card S6.

### 7.4 Live reload, errors and warnings

- When the file of the active theme changes, the app applies it within about 0.1 s (P3: a change is seen after the debounce of about 100 ms, T-7 "Answer"). So the operator sees each edit of an agent.
- A declaration that the app cannot read is ignored. The other declarations apply. The app shows one toast for each save that has such lines: "The theme "<name>" has <n> lines that Agent Tower cannot read." with `Copy error`.
- A token that the app does not know is ignored, with no message (T-2 section 7, rule 4).
- The app measures the contrast of 3 pairs after each load. A result below the limit gives a warning in the detail of the theme and one toast when the theme becomes active:

| Pair | Limit | Text |
|------|-------|------|
| text on panel (`--text` on `--panel`) | 4.5:1 | "The text has a low contrast with its background." |
| dim text on panel (`--dim` on `--panel`) | 3:1 | "The small grey text can be hard to read." |
| question colour on panel (`--st-question` on `--panel`) | 3:1 | "A question can be hard to see." |

The app does not refuse a theme for a warning.

### 7.5 The scene frame for the art (D11)

- The room (`builtin/office-room`) and the building (`builtin/building`) are scenes. A scene has its own background, `--tower-scene-bg` (default `#0b111c`, the value of `--bg-deep`, `app.css:4`), and a border of 2 px, `--tower-scene-frame` (default: the line colour, `#2b3a5c`, `app.css:7`). The frame is inside the panel, with no margin.
- The art files do not follow the theme (`ui/static/art/`, 9 WebP files). On a light theme the scene looks like a lit window in a wall. That is the intended look.
- A CSS filter cannot tint the art: WebKitGTK does not draw a filter on SVG children (comment at `Office.svelte:121`).
- The name plates on the art use the font `--display` and the status tokens. So they follow the theme. Their background is the scene background at 85 % opacity, so the text is readable on the art with each theme.
- The zoom buttons and the tabs that float over the room (`Office.svelte:90-107`) follow the theme.
- An art pack (the same file names and pixel sizes, in a theme package) is a later milestone.

### 7.6 Safe mode

A theme with `user.css`, or a layout, can make the app hard to use. Safe mode is the way out that no theme and no mod can remove.

- Enter: the key `Ctrl+Shift+0` (caught in the capture phase, as `Ctrl+Shift+D`, `+page.svelte:65-73`), or the start option `agent-tower --safe`. (AGREED WITH VIKTOR, point 9.)
- In safe mode: the built-in layout "Default" with no changed copy, the theme "Night", `user.css` off, each third-party mod off.
- Nothing is deleted and no setting changes. The mode is for this run only.
- The sessions keep running. The terminal keeps its text.
- The app bar:

```
| SAFE MODE  Default layout and theme. Mods are off.          [Mods]  [Leave safe mode] |
```

- The bar has a bottom border of 2 px in `--st-question`. The style of the bar itself uses fixed colours, not tokens, so it is readable in each case.
- Safe mode itself deletes nothing and changes no record (`.swarm/worktrees/T-18/docs/ipc-mods.md:149`, `:682`). The Mods window still works, with the rules of "A choice in safe mode" below. A slot of a third-party panel shows the card S7 with the body "Mods are off in safe mode." and no button.
- **A choice in safe mode** (T-40 open question 2; AGREED with Tomas and Viktor; `docs/spec.md:761` on `main` after T-66, tests S-19 at `:906`). The operator can choose another layout or theme in the Mods window. The app stores it (`ui_state_set`), and the screen keeps "Default" and "Night" until `Leave safe mode`. Reason: safe mode is the way out of a broken layout or theme, and a choice that applies at once can break the screen again.
    - `Apply` stores the choice. Its row gets the badge `next` (11 px, border 1 px `--accent`), and one toast shows, 5 s: "Saved. It applies when you leave safe mode."
    - `Preview` is disabled, with the tooltip "Leave safe mode to preview."
    - The edit mode is disabled (`Layout ▾` → `Edit layout` and `Ctrl+Shift+L`), with the tooltip "Leave safe mode to change the layout.", because `layout_save` refuses in safe mode (`SAFE_MODE:`, T-40).
    - A mod can be turned off (a repair: a broken mod is often the reason for safe mode). The switch of a mod that is on stays active. `Turn on`, and the switch of a mod that is off, are disabled, with the tooltip "Leave safe mode to turn a mod on." (`mod_set_enabled(enabled: true)` refuses with `SAFE_MODE:`).
    - A resize of a panel works on the screen but is not saved (`layout_save` refuses in safe mode). `Leave safe mode` puts back the sizes of the saved layout.
    - `Remove` of a mod, a layout or a theme works (`mod_remove`, `layout_delete`, `theme_delete`).
- `Leave safe mode` (`safe_mode_set(false)`, `docs/ipc-mods.md:727`) loads the layout, the theme and the mods of the settings again: the stored choice when the operator made one in safe mode.
- The key is in Settings, section "Interface" (`SettingsPanel.svelte:290`), as one line of text: "Safe mode: Ctrl+Shift+0". Under it, one help line in 12 px `--dim`, the width of the section: the text E10 of `docs/guide/v1-texts.md` ("Safe mode starts the built-in layout …").

### 7.7 The token editor (later, not designed for V1.0)

Not in V1.0 (T-18 spec 11.13, gate 1 T-24 finding 11). The contract makes no theme file (`.swarm/worktrees/T-18/docs/ipc-mods.md:52-53`), and the theme name pattern (`.swarm/worktrees/T-18/docs/ipc-mods.md:538`) refuses a name such as "My theme". This section is a sketch for a later version. It is not a milestone and has no acceptance test.

A drawer at the right, 320 px wide, not a modal. The real app is the preview.

```
+------------------------------+
| THEME  My theme           x  |
| Based on: Night              |
|                              |
| COLOURS                      |
| Background   [#101826] [  ]  |
| Panel        [#18233a] [  ]  |
| Text         [#e6ecf8] [  ]  |
| Accent       [#5ee0c0] [  ]  |
| Question     [#ffc56b] [  ]  |
|  ! A question can be hard    |
|    to see.                   |
| ... (each colour token)      |
|                              |
| FONTS                        |
| Titles       [Chakra Petch v]|
| Text         [System      v] |
| Terminal     [JetBrains M v] |
| Size         [-] 13 px [+]   |
|                              |
| SHAPE                        |
| Corners      (0)(2)(6)(10) px|
| Border       (1)(2) px       |
| Spacing      (Tight)(Normal) |
|                              |
| [Reset]  [Open file]         |
+------------------------------+
```

- `Edit` on a built-in theme or an installed theme makes a copy with the name "My theme" (then "My theme 2"), and edits the copy.
- Each change applies at once and goes to the file. A change of the file by an agent shows in the drawer.
- A colour row: the label, a text field with the hex value (72 px), a swatch of 24 × 24 px that opens the system colour picker.
- The warnings of 7.4 show under the row that causes them.
- `Reset` puts back the values of the theme that the copy is based on, with the "Sure?" step.

## 8. The install flow

The operator types in the terminal of an agent the sentence of section 12.2, item E1. The agent copies the files and runs `agent-tower check` (T-2 section 8). The watcher of the app sees the folder (P3).

### 8.1 A new mod (M3)

| Step | What occurs | What the operator sees |
|------|-------------|------------------------|
| 1 | The agent reads `AGENTS.md` and gets the files. | The terminal of the agent. |
| 2 | The folder of the mod is valid. | Toast T1. The dot and the count on `Mods` in the app bar. |
| 3 | The operator clicks `Review`. | The review dialog (6.4). |
| 4 | The operator clicks `Turn on`. | Toast T2. |
| 5 | The operator clicks `Add "<panel>" to the layout`. | The panel shows at the place of its hint, with a border of 2 px `--accent` for 1.5 s. Toast T3. |

- If the operator closes T1, the mod stays off. The dot on `Mods` stays until the review.
- If the mod has more than one panel, the button of T2 is `Add its panels…`, and it opens the edit mode with the catalog on the group of the mod.
- If a layout holds a panel of the mod (card S7 or S8 in a slot), the panel shows after step 4 with no step 5, and T2 has no button.
- A background mod (a mod with no panel) is not in V1.0 (T-2 section 3).

### 8.2 The toasts

The toasts use the stack of today (`ui/src/lib/components/Toasts.svelte`). The stack is at the top right of the terminal area (`Toasts.svelte:2-5`). From M1 it follows the terminal, where the operator puts it. A toast of this table never pushes a question toast out of the 4 that show (`Toasts.svelte:4`): it has the rank of an information toast.

| # | When | Title | Body | Buttons | Stays |
|---|------|-------|------|---------|-------|
| T1 | A new mod is valid. | "New mod: <name> <version>" | "It is off." | `Review` | Until a click or `×` |
| T2 | The operator turned a mod on. | "<name> is on" | none | `Add "<panel>" to the layout` | 10 s |
| T3 | A panel was added from a toast, the Mods window or `Add`. | "Added <panel>" | none | `Undo` `Move it…` | 10 s |
| T4 | A mod changed, the same capabilities, it stays on. | "<name>: <old> → <new>" | none | none | 5 s. Not shown for a local mod. |
| T5 | A mod changed and needs a review. | "<name>: <old> → <new>" | "It is off until you review it." | `Review` | Until a click or `×` |
| T6 | A mod folder is not valid. | "The mod in mods/<folder> is not valid" | The first line of the `check` error. | `Copy error` | Until a click or `×` |
| T7 | A mod folder was removed, not by the app. | "The mod <name> was removed" | "Its panels show "It is not installed"." (only if the active layout has some) | none | 5 s |
| T8 | A new layout is valid. | "New layout: <name>" | "It needs <n> mods that are not installed." (only if so) | `Preview` `Apply` | Until a click or `×` |
| T9 | A new theme is valid. | "New theme: <name>" | none | `Preview` `Apply` | Until a click or `×` |
| T10 | A layout or a theme file is not valid. | "The layout <file> is not valid" / "The theme <file> is not valid" | The first line of the error. | `Copy error` | Until a click or `×` |
| T11 | The active layout or theme file was removed, not by the app (`byApp` is false). | "The layout <name> was removed" / "The theme <name> was removed" | "Agent Tower uses Default." / "Agent Tower uses Night." | none | 5 s |
| T12 | `Remove from layout` out of edit mode. | "Removed <panel>" | none | `Undo` | 10 s |
| T13 | `Remove` in the Mods window is complete (`byApp` is true). | "Removed the mod <name>" / "Removed the layout <name>" / "Removed the theme <name>" | Mod: "Its panels left your layouts." (only if it had some). Active layout: "Agent Tower uses Default." Active theme: "Agent Tower uses Night." | none | 5 s |
| T14 | The source file of a layout changed on disk, and the operator has a changed copy of it. | "The layout <name> changed on disk" | "You use your changed copy. Reset it to use the new file." | `Reset` (with the "Sure?" step) | Until a click or `×` |

- T7 is for a folder that an agent or a person deleted. The leaves stay in the layout, and their slots show S6, because the removal can be a mistake. T13 is for `Remove` in the app: the operator wants the mod gone, so its leaves leave the layouts (6.2).
- T13 has no `Undo`: the folder is deleted. To get the mod back, the operator installs it again.
- T14 comes from the event `mods-changed` with kind `layout` and change `changed` (Viktor, point 2).

- `Move it…` starts the edit mode.
- `Copy error` of T10, and of the theme toast of 7.4, copies the text E6 "For a layout or a theme" of `docs/guide/v1-texts.md`: the file path, the error file, the error, and the `check` command. `Copy error` of T6 copies the text "For a mod" (T-52).
- T4 is silent for a local mod, because its author saves many times in a minute. The panel reloads, and that is the signal.
- More than 3 toasts of T1, T8 or T9 in 10 s become one: "<n> new items. Open Mods to see them." with `Mods`.
- The contract has no package: an agent copies a layout, its mods and a theme part by part (`.swarm/worktrees/T-18/docs/ipc-mods.md:654`, step 4), and the watcher sends one item for each part (`.swarm/worktrees/T-18/docs/ipc-mods.md:635`). The items whose debounce ends within 500 ms of each other come in one `mods-changed` event (`ipc-mods.md:636`). When one event holds a new layout and the new mods and theme that its `requires` and `theme` name, the UI shows one T8 for the layout, with the body "With <n> mods and 1 theme.", and no T1 or T9 for those parts. Else each part gives its own toast (T1, T8, T9), and the grouping rule above joins more than 3 of them. The slots of mods that wait for a review show S8.

### 8.3 Failure cases

| Case | What the operator sees |
|------|------------------------|
| The agent copies a folder that is not a valid mod. | T6. The Mods window shows the row with the badge `error` and the error text. |
| The agent fails before it copies a file. | Nothing in the app. The terminal of the agent shows the reason. |
| The same mod comes again with more capabilities. | T5, the badge `needs review`, the card S8 in its slots. |
| The mod fails at its first load. | The card S3 in the slot, the badge `error`. |
| The mod needs a newer SDK version. | The card S9, the badge `error`. |
| A layout names mods that are not installed. | T8 with the count. After `Apply`: the card S6 in each such slot. |
| The watcher misses a change. | `Reload` in the Mods window. |
| The operator turns a mod on while its files change. | The review dialog closes with the toast "The files of <name> changed. Review it again." and T5 follows. |

### 8.4 The operator writes a mod

The same flow, with these points:

- A mod with no `source` has the badge `local`.
- A mod cannot use an inline `<script>` or a script from a CDN: the CSP blocks them (T-18, `.swarm/worktrees/T-18/docs/ipc-mods.md:114`, `:676`). The panel then shows S3 or a blank panel, so the error must be easy to find. `agent-tower check` warns about an inline script. When such a panel fails to load, the card S3 shows that warning above the error text (6.1, the line of E4). `AGENTS.md` tells the agent this rule before it writes a file (item E12).
- A change of a file reloads only the panels of that mod (P3: the tests `c_only_the_changed_mod_is_named` and `c_a_read_gives_no_event`, `.swarm/worktrees/T-7/probes/p3-watch/tests/watch.rs:166`, `:186`). The other panels and the terminal keep their state.
- An error shows as the card S3 or S4, with `Copy error`. So the loop is: the agent writes, the panel reloads, the operator copies the error, the agent repairs.

## 9. Keys

| Key | Action | From |
|-----|--------|------|
| `Ctrl+Shift+L` | Start or end the edit mode (end = `Done`). | M1 |
| `Esc` | In edit mode: put back a picked-up panel; with nothing picked up, `Cancel`. In a preview: `Go back`. | M1 |
| `Ctrl+Z`, `Ctrl+Shift+Z` | Undo, redo. In edit mode only. | M1 |
| `Delete` | Remove the focused panel. In edit mode only. | M1 |
| `Ctrl+←`, `Ctrl+→` | Change the tab order. In edit mode only. | M1 |
| `Ctrl+Shift+0` | Safe mode. | M2 |
| `Ctrl+Shift+D` | The debug paste bar. It exists (`+page.svelte:65-73`). | today |

Each new key with `Ctrl+Shift` is caught in the capture phase, so that the terminal does not get it. The keys with no `Ctrl+Shift` work only in the edit mode, where the terminal is inert.

## 10. Milestones and acceptance tests

Each test is a list of actions of a person. All tests run at 1280 × 800 on Linux, in the real app. The tests that prove them (which test goes red on which broken build) are in T-18.

### M1: the layout host, with the new default layout

The default layout:

1. Start the app for the first time and open a floor with 4 employees. The left column shows, from the top: the floor header, the agents, the team activity, the building.
2. The team activity shows at 1280 × 800. The room is as wide as the centre column.
3. Make an employee ask a question. Its row is amber, and the title row shows "1 asks". Click "1 asks": the row is selected.
4. Open a floor with 14 employees. The roster scrolls inside its panel. The team activity and the building still show.
5. Click the tab "Floors". The "Open folder" form and the floors list show. Open another floor from the list.
6. Type a path with no floor in "Open folder". The "Create one?" form shows in the tab "Floors".
7. Each action that worked before works: select an employee, start a session, type in the terminal, open a task, open Settings.

The app bar and the edit mode:

8. The app bar shows the logo, the floor menu, `Layout ▾`, `Mods` and `Settings`. A question of an employee of another floor turns the bar amber.
9. `Ctrl+Shift+L` starts the edit mode. Each panel shows a header. A key does not go to the terminal.
10. Drag "Tasks" to the left window edge. Drag "Team activity" to the bottom zone of the terminal. The preview shows the place before each drop.
11. During these moves a live session keeps running. After `Done`, the terminal shows the same text at the same scroll position, and the keyboard focus is in the terminal.
12. Remove "Hierarchy" with `×`. Click `+ Add panel`, then `Add` on "Hierarchy". It comes back.
13. Do one move with the keyboard only: pick up, choose a zone, drop.
14. `Undo` takes back the last step. `Cancel` puts back the layout of the start of the mode.
15. Try to remove the terminal. There is no `×`, and the tooltip says why.

Save, switch and reset:

16. Close the app and start it again. The layout is the same.
17. `Layout ▾` → `Focus`. The layout changes, and the session keeps running. Change the floor with the floor menu.
18. `Layout ▾` → `Save as a new layout...` → "Mine". "Mine" is in the menu and is active.
19. `Layout ▾` → `Reset "Default"` → `Sure?`. The layout "Default" is as on the first start.
20. Make the window 900 px wide. The task board collapses to a strip. The terminal keeps 480 px or more.
21. In each of these layouts, a question shows in the app bar.
22. Click in the terminal and type a letter: it goes to the agent. Switch the layout, then type again: the letter goes to the agent with no click. Do the same after a move of another panel in edit mode and `Done`.
23. Click the search field of the task board, then click an empty part of the task board. After 300 ms the terminal shows the dashed outline and "Click here to type"; the cursor is hollow. Type a letter: nothing reaches the agent. Click "Click here to type": the sign goes, and the next letter goes to the agent.
24. In edit mode, drag a panel and release the pointer outside the window. The panel stays where it was, `Undo` gets no new step, no text of the page is selected, and no toast shows.
25. Scroll the terminal 50 lines up, then make the window narrower. The same first line stays at the top of the view. Scroll to the bottom and change the width again: the view stays at the bottom.

### M2: themes

1. Open the Mods window, tab "Themes". Click `Preview` on "Pixel". The whole app has square corners. The bar says "PREVIEW". `Go back` puts "Night" back.
2. `Apply` on "Pixel". Start the app again. The theme is "Pixel".
3. Put a file `paper.css` with a light palette in `~/.config/agent-tower/themes/`. The toast "New theme: paper" shows, with no restart.
4. `Apply`. The chrome is light. The room and the building keep their night art, in a frame. The terminal uses the colours of the theme.
5. Change the accent colour in the file and save. The app shows the new colour in less than 1 s.
6. Set the question colour near the panel colour. The warning "A question can be hard to see." shows.
7. Write a line with an error in the file. The toast names the theme, and the other lines apply.
8. Put a `user.css` that hides the layout host. Start a session of an agent before this step. Press `Ctrl+Shift+0`. The app is usable, and the bar says "SAFE MODE". The session still runs.
9. In safe mode, open the Mods window, tab "Themes", and click `Apply` on "Pixel". The row shows `next`, and the toast says "Saved. It applies when you leave safe mode." The screen keeps "Night". `Preview` and `Edit layout` are disabled.
10. Remove `user.css` and click `Leave safe mode`. The theme "Pixel" applies (the choice of step 9).

### M3: third-party mods, read-only

1. The fixture mod is the folder `examples/mods/team-pulse/` of this repository (a build item of M3): manifest id `team-pulse`, name "Team pulse", version `1.0.0`, capability `floor:read`, one panel `main` with the title "Team pulse". In the Mods window, paste the URL of that folder in the repository (or, with no network, its local path) and click `Copy the prompt`. Paste it in the terminal of an agent.
2. When the agent ends, the toast "New mod: Team pulse 1.0.0" with the body "It is off." shows with no restart. `Mods` in the app bar has a dot.
3. `Review` opens the dialog. It lists "Read the floor…". The focus is on `Keep it off`. If P1b passed: the line has the sign `o`, and the dialog says "This mod cannot use the network." If P1b failed: the line has the sign `!!` and ends with "and send it out of this computer", and the warning box shows. (6.3)
4. `Turn on`, then `Add "<panel>" to the layout`. The panel shows and flashes. It shows the live data of the floor.
5. Change a file of the mod from a URL. The mod goes off, and the toast says "It is off until you review it."
6. Ask an agent to write a local mod. Turn it on. Change a file: the panel reloads with no dialog, and the terminal keeps its state.
7. Put a script error in the local mod. The slot shows "<panel> cannot load" with `Copy error`. The other panels work. Paste the error to the agent; after its repair the panel loads.
8. Apply a layout that names a mod that is not installed. The slot shows "This layout needs the mod …".
9. Turn the mod off in the Mods window. Its slot shows "The mod … is off".
10. `Remove` → `Sure?`. The folder is gone, and the panel left the layout. The toast says "Removed the mod <name>". Start the app again: the mod is not in the Mods window, and no slot shows S6 in the active layout.
11. Install the mod again and add its panel. Delete its folder in a terminal (not with the app). The slot shows "This layout needs the mod …", and the toast says "The mod <name> was removed".
12. Apply a layout from a file in `~/.config/agent-tower/layouts/`. Move a panel: this makes a changed copy. Then change the file in a text editor and save. The toast "The layout <name> changed on disk" shows. The layout on the screen does not change. `Reset` → `Sure?` applies the new file.
13. Press `Ctrl+Shift+0`. Each third-party panel shows "Mods are off in safe mode."

### M4: mods that act

1. Install a mod that asks for `floor:read`, `tasks:write`, `sessions:control` and `net:api.example.com`. The dialog shows the two `!!` lines first ("Make and change tasks. Your employees act on tasks." and the `net:` line), then the `!` line, then the line of `floor:read` (its sign depends on P1b, 6.3), and the warning box. No line names employees: `employees:write` is not in V1.0.
2. Turn it on. Use its panel to make a task. The task shows in the task board.
3. An update of the mod adds `floor:control`. The mod goes off. The dialog shows "New in this version:" with that one line.
4. Copy a layout file that names 2 mods that are not installed. The toast "New layout: <name>" says "It needs 2 mods that are not installed." `Preview` shows the layout with 2 cards S6. Then ask an agent to add the 2 mods. Each one gives the toast "New mod: …", and the 2 slots show S8 until the review.

## 11. States that each new screen has

| Screen | Empty | Loading | Error | `question` | `stopped` |
|--------|-------|---------|-------|------------|-----------|
| App bar | "No floor open" in place of the floor menu name; the menu still opens. | none | The red state of 3.3. | The amber state of 3.3. It shows in each mode. | no effect |
| Agents title row | "AGENTS 0", and the "+ employee" item of the roster. | none | none | "<n> asks" at the right. | A stopped employee has the grey dot of today (`--st-stopped`). No count. |
| Catalog | "No panel has this name." after a search. | none | A mod with an error shows its name and `error`, with no card. | no effect | no effect |
| Panel slot | The panel decides (6.1). | S1, S2 | S3, S4, S5, S9 | The panel decides. The app bar always shows it. | The panel decides. |
| Mods window | "No mod yet. Tell an agent to add one." | A spinner in the list while `Reload` runs. | The badge `error` and the error box. | The window is a modal; the app bar under the backdrop is amber, and the toast waits (`Toasts.svelte:14-15`). | no effect |
| Review dialog | "This mod asks for no access to your floor." | none | The dialog closes if the files change (8.3). | As the Mods window. | no effect |

## 12. Open work items (not done in this task)

### 12.1 Brief for Kenji (pixel-artist)

All icons: PNG with a transparent background, drawn on a pixel grid at 32 × 32 px, also given at 16 × 16 px (for a collapsed strip and a tab title). No smoothing. The night palette of the art; the line colour `#2b3a5c` and the accent `#5ee0c0` (`ui/src/app.css:7`, `:10`) for the outlines and the highlights. Each icon must be readable on `#18233a` (`--panel`) and on a light panel (`#f2efe6`): give it a dark outline of 1 px. File names: `ui/static/art/icons/<name>-32.png` and `<name>-16.png`.

| # | Name | Subject | Used in |
|---|------|---------|---------|
| K1 | `panel-office-header` | A door sign with a logo square | Catalog card, edit header, strip |
| K2 | `panel-agents` | Three heads in a row | the same |
| K3 | `panel-team-activity` | A speech bubble with 3 lines | the same |
| K4 | `panel-building` | The tower, 3 floors | the same |
| K5 | `panel-floors` | A stack of 3 folders | the same |
| K6 | `panel-office-room` | An isometric desk with a monitor | the same |
| K7 | `panel-hierarchy` | An organisation chart, 1 box above 2 | the same |
| K8 | `panel-task-board` | A board with 3 cards | the same |
| K9 | `panel-terminal` | A monitor with a prompt `>_` | Edit header, strip |
| K10 | `state-slow` | An hourglass | Card S2 |
| K11 | `state-broken` | A monitor with a crack | Cards S3, S4, S5, S9 |
| K12 | `state-missing` | An empty desk with a dotted outline of a monitor | Card S6 |
| K13 | `state-off` | A monitor that is off, with a power sign | Card S7 |
| K14 | `state-review` | A clipboard with a magnifying glass | Card S8, the review dialog |
| K15 | `state-empty` | A dotted square with a plus sign | Card S10 |
| K16 | `mod-default` | A puzzle piece | A mod or a panel with no icon |

Later, not for V1.0: a first art pack (a day office) with the 9 files of `ui/static/art/` at the same pixel sizes.

Open question for Kenji and Mila: the art has no `image-rendering: pixelated` rule today (I found none in `ui/src/lib` or `app.css`, T-3 section 1.3). The icons need it at 32 px on a screen with a scale factor that is not a whole number.

### 12.2 Texts for Elise (tech-writer)

Elise owns the final wording. The texts in this note are the working texts.

| # | Text | Where |
|---|------|-------|
| E1 | The install sentence: "Read ~/.config/agent-tower/AGENTS.md, then add this mod: <url>" (and "this layout", "this theme"), and the update sentence. No remove sentence shows (6.2, T-52). This item holds the product name and the folder path (D1). | `Copy the prompt`, `Copy the update prompt`, card S6, 5.7, 6.2, 7.2 |
| E2 | The 6 permission lines, the default-rights sentence and the warning box. Both sets of text of the table "Blocked text": the set for "P1b passes" and the fallback set. | 6.3 |
| E3 | The review dialog: the 3 titles, the "from" lines, "New in this version:", "As before:", the checkbox label. | 6.4, 6.5 |
| E4 | The titles, bodies and buttons of the cards S2 to S10. | 6.1 |
| E5 | The toasts T1 to T12 and the grouped toast. | 8.2 |
| E6 | The text that `Copy error` copies: a form that an agent can use. | 6.1 |
| E7 | The 3 contrast warnings and the theme error toast. | 7.4 |
| E8 | The bars: EDIT LAYOUT, PREVIEW, SAFE MODE. The tooltip of the locked terminal. | 5.3, 7.3, 7.6 |
| E9 | The empty states: Mods, Layouts, Themes, the catalog search. | 5.7, 6.2 |
| E10 | The help text for safe mode in Settings, and one paragraph for the README. | 7.6 |
| E11 | The one sentence about `user.css` ("A new version of Agent Tower can break it."). | 7.2 |
| E12 | The UX parts of `AGENTS.md`: what the agent must tell the person after an install ("Open Mods and turn it on."). The content of `AGENTS.md` is owned by Viktor (T-2 section 8). | 8.1 |
| E13 | The "no focus" sign of the terminal: the chip "Click here to type" and its tooltip "Keys do not go to <name> now. Click to type to <name>." (T-57; test L-13 of the spec uses the chip text). | 5.1 |

## 13. Points sent to Viktor (T-18)

I sent 10 points to Viktor at the start of this task. He answered all 10 (T-18). Point 11 came from his answer to point 6; he answered it too. Points 12 and 13 come from gate 1 (T-24); Viktor agreed on 2026-11-24. No point is open.

| # | Point | State | Result in this note |
|---|-------|-------|---------------------|
| 1 | The `theme` field of a layout file. | AGREED | A hint only. A layout never changes the theme silently. `Apply` and `Preview` in the Mods window have a checkbox. (4.6, 6.2) |
| 2 | Where the changes of the operator to a layout are stored. | AGREED (fact of Viktor) | The changed copy is in the app state folder, `~/.config/dev.agenttower.app/layouts/<name>.json`, also for "default" and "focus". The app writes in `layouts/` of the agent folder only for "Save as". `Reset` deletes the copy. The copy wins; a change of the source gives `mods-changed` and toast T14. The approval record and the mod storage are in the app state folder too: the agent folder has no `state/` and no `data/`. This replaces T-2 section 8 ("the first drag writes layouts/default.json"). (4.6, 8.2) |
| 3 | The 3 levels and their capabilities. | AGREED | The table of 6.3. If P1b fails, `floor:read` moves to level 3. |
| 4 | P1 fact 2: a frame can navigate itself. | AGREED (fact of Viktor) | No control is proven. Probe P1b must pass before M3. Two sets of text, one for each result of P1b. (6.3, "Blocked text") |
| 5 | The installer name in a toast. | AGREED | Not shown. (6.2, 8.2) |
| 6 | `Update` and `Remove` in the Mods window. | AGREED (fact of Viktor) | `Remove` is the app command `mod_remove(id)`: it deletes the folder, the approval record and the storage after "Sure?". `Update` copies a prompt; the app never downloads. My design choice, sent to Viktor: after `Remove` the host removes the leaves of the mod from the active layout and from each changed copy. Source files keep the leaf (S6). (6.2, 8.2 T13) |
| 7 | The content of the event `mods-changed`. | AGREED | Payload of Viktor: `items: [{ kind: mod\|layout\|theme\|user_css, id, change: added\|changed\|removed, capabilitiesChanged?: bool, byApp: bool, valid: bool, error?: text }]`. `byApp` selects T13 or T7 and T11 (`.swarm/worktrees/T-18/docs/ipc-mods.md:623`). (8.2) |
| 8 | The overlay layer: a hidden tab stays alive; the cover layer in a drag. | AGREED | A hidden leaf gets `visibility: hidden` and keeps its last box (`.swarm/worktrees/T-8/ui/src/lib/probe/HandTree.svelte:69-73`). The cover layer is on during each drag. Any move of a frame node in the DOM reloads it; a mod must accept a reload at any time. (5.1, 6.1) |
| 9 | Safe mode: the key and the start option. | AGREED | `Ctrl+Shift+0` and `agent-tower --safe`. (7.6) |
| 10 | The app bar and Day 1. | CLOSED | The operator removed Day 1. The app bar and the new default layout come with M1. |
| 11 | `Remove` of an installed layout or theme in the Mods window. Viktor's rule of point 2 says that the app never writes in `layouts/` except for "Save as". | AGREED (fact of Viktor) | App commands `layout_delete(name)` and `theme_delete(name)`, after "Sure?". Both refuse a built-in item. A deleted active item gives `default` or `night`. The folder rule is now: the app never changes a file of `mods/`, `layouts/`, `themes/`; it makes a new layout file for "Save as"; it deletes only for "Remove" in the app (`.swarm/worktrees/T-18/docs/ipc-mods.md:52-54`). (6.2, 7.2, 8.2) |
| 12 | Gate 1 (T-24): three contract items that the note needs. | AGREED (Viktor writes them in the contract) | (a) `tasks:write` level 3 in the contract row (`ipc-mods.md:163`), as in the note (finding 10). (b) `approvedVersion` in the mod record and in `mods_list`, for the badge `update` and "Version 1.0.0 → 1.1.0". (c) `sourceChanged` in `layouts_list`, for "changed on disk" after a restart. Also: "Save as" takes a title; the app makes the name, with a number suffix on a clash; the layout carries `title`. (6.2, 6.3, 6.4, 4.6) |
| 13 | Gate 1 (T-24) finding 13: the `place` hint. | AGREED (Viktor writes it in the contract) | One form: `left`, `right`, `bottom`, `center`, `tab:<full panel id>` (`builtin/...` is valid). Default `right`. A hint that is not possible gives `right`. The contract text (`ipc-mods.md:101`) must say the same. (5.7) |

## 14. NOT TRACED

- The real Tauri window (WebKitGTK). I measured the mock page in Chromium (T-3). P2 ran in Chromium only (T-6 "Answers"); the move of the terminal and the cover layer need a check in the Tauri app.
- A drag with a real mouse over a mod frame (T-6, finding 7).
- The exact heights of `OfficeHeader` and `EmployeeBar` with a long description or a long role. I measured one floor with 4 employees.
- If `Ctrl+Shift+0` and `Ctrl+Shift+L` are free in each CLI that the app runs. In the edit mode and for the capture phase this has no effect, but a user of the CLI can expect the key.
- If the system colour picker (`<input type="color">`) works in WebKitGTK (7.7).
- The control for a frame that navigates itself (6.3). Probe P1b must prove it before M3. Viktor confirms that no control is proven.
- https://herdr.dev/: I did not read it. I used the facts of T-2 section 2.
