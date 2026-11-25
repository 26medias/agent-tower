# V1.0 texts: the final wording of E1 to E12

Owner of the wording: the technical writer. Owner of the screens (which text shows, and where): the product designer.
Source of each text: `docs/design/v1-layout-mods-theme.md` ("the note"), section 12.2, and the sections that the column "Where" names.

Rules for the code:
- `<NAME>` is the product name of `docs/spec.md` 11.1 ("Agent Tower" today). Take it from one constant, so that a rename changes one place.
- `<USER>` is the real absolute path of the user folder (`~/.config/agent-tower/`, or `$XDG_CONFIG_HOME/agent-tower/`). Show the real path, not the placeholder.
- `<BIN>` is the program name, `agent-tower`.
- Other words in `<...>` are values: `<mod>` is the mod name, `<mod-id>` the mod id, `<panel>` the panel title, `<version>` a version, `<n>` a number.
- Plural: when `<n>` is 1, use the singular form that each text gives in brackets.
- Straight quotes `"` in a text are part of the text. A button label is in `code` style here; on the screen it is plain text.
- `…` (one character, U+2026) is part of the text where it shows.

---

## E1. The install, update and remove sentences (note 5.7, 6.1 S6, 6.2, 7.2)

The install sentences are FROZEN at V1-M3 (`docs/spec.md` 11.1, 11.11). Do not change a character.

| # | Where | Text |
|---|---|---|
| E1.1 | `Copy the prompt` for a mod (catalog, Mods window) | `Read ~/.config/agent-tower/AGENTS.md, then add this mod: <url>` |
| E1.2 | `Copy the prompt` in the tab Layouts | `Read ~/.config/agent-tower/AGENTS.md, then add this layout: <url>` |
| E1.3 | `Copy the prompt` in the tab Themes | `Read ~/.config/agent-tower/AGENTS.md, then add this theme: <url>` |
| E1.4 | `Copy the install prompt` in card S6, when the layout gives no URL | `Read ~/.config/agent-tower/AGENTS.md, then add the mod <mod-id>. Ask me for its URL.` |
| E1.5 | `Copy the update prompt` (Mods window, a mod with a `source`) | `Read ~/.config/agent-tower/AGENTS.md, then update the mod <mod-id> from <url>` |
| E1.6 | The remove sentence (see the open question in the report: no button copies it yet) | `Read ~/.config/agent-tower/AGENTS.md, then remove the mod <mod-id>.` |

`<url>` in E1.1 to E1.3 is the text of the URL field. In card S6 it is the source URL of the layout package. In E1.5 it is the `source` of the manifest.

Labels around the prompt:

| Where | Text |
|---|---|
| Catalog, bottom block | "Get more panels: tell an agent to add a mod." |
| Mods window, tab Mods, bottom block | "Add a mod: tell an agent." |
| Mods window, tab Layouts, bottom block | "Add a layout: tell an agent." |
| Mods window, tab Themes, bottom block | "Add a theme: tell an agent." |
| URL field, placeholder | "https://github.com/…" |
| The copy button, for 2 s after a click | "Copied" |

---

## E2. The permission lines, the default-rights sentence and the warning box (note 6.3)

The build uses ONE of the two sets. Probe P1b selects the set (`docs/spec.md` 11.6). Until P1b passes, the build uses set B.

### E2, the lines that are the same in the two sets

| Capability | Level | Line |
|---|---|---|
| `tasks:write` | 3 `!!` | "Make, assign and change tasks. So it can give work to your employees, and they can run commands." |
| `sessions:control` | 2 `!` | "Start, resume and stop the sessions of your employees. It cannot send them a message." |
| `attention:write` | 2 `!` | "Mark a request that an employee made to you as done." |
| `floor:control` | 2 `!` | "Open another of your floors." |
| `net:<host>` | 3 `!!` | "Send data to <host> and get data from <host>." |

| Where | Text |
|---|---|
| Under the list, each mod | "Each mod can also draw its panel, show a notice, keep its own settings and switch the terminal tab." |
| A mod with no capability | "This mod asks for no access to your floor." |

### E2, set A: P1b passes

| Item | Text |
|---|---|
| Line of `floor:read`, level 1 `o` | "Read the open floor: employees, sessions, tasks, messages and activity. Read the names and folders of your other floors." |
| A mod with no `net:` line: one more sentence under the list | "This mod cannot use the network." |
| Warning box: only for `floor:read` with one or more `net:` lines | "This mod can read your tasks and messages, and it can send data to <host>." (two or more hosts: "…send data to <host>, <host> and <host>.") |

### E2, set B: P1b fails, or P1b did not run (fallback)

No text of set B says or suggests that a mod cannot use the network.

| Item | Text |
|---|---|
| Line of `floor:read`, level 3 `!!` | "Read the open floor: employees, sessions, tasks, messages and activity. Read the names and folders of your other floors. It can send all of this out of this computer." |
| A mod with no `net:` line | No sentence about the network. |
| Warning box: each mod with `floor:read` | "This mod can read your tasks and messages, and it can send them out of this computer." |
| The same box, when the mod has a `net:` line too: one more sentence | "It also gets data from <host>." (two or more hosts: "It also gets data from <host>, <host> and <host>.") |

---

## E3. The review dialog (note 6.4, 6.5)

| Item | Text |
|---|---|
| Title, first review | `Turn on "<mod>"?` |
| Title, after an update or a change of files | `Turn on "<mod>" again?` |
| "From" line, a mod with a source | "Version <version>, from <source host and path>" |
| "From" line, a local mod | "A local mod, in <USER>/mods/<mod-id>" |
| "From" line, after an update with new capabilities | "Version <old> → <new>" |
| Line above the list, files changed, same capabilities | "Its files changed. The permissions are the same." |
| List title | "This mod can:" |
| List title of the new lines, after an update | "New in this version:" |
| List title of the other lines, after an update (lines in `--dim`) | "As before:" |
| Checkbox (dialog and Mods window detail) | "Keep it on when its files change, if the permissions stay the same." |
| Buttons | `Open the folder of the mod` · `Keep it off` · `Turn on` |
| Toast when the files change while the dialog is open (note 8.3) | "The files of <mod> changed. Review it again." |

---

## E4. The cards of a panel slot, S1 to S10 (note 6.1)

| # | Title | Body | Buttons |
|---|---|---|---|
| S1 | none | After 3 s: "Still loading <panel>…" | none |
| S2 | "<panel> does not answer" | "Mod: <mod> <version>" | `Wait` · `Reload` · `Turn the mod off` |
| S3 | "<panel> cannot load" | "Mod: <mod> <version>", then the first line of the error in `--mono` | `Reload` · `Copy error` · `Turn the mod off` |
| S4 | "<panel> stopped" | The same as S3. | `Reload` · `Copy error` · `Turn the mod off` |
| S5 | "<mod> is off" | "It stopped 3 times in one minute." | `Turn on` · `Copy error` · `Remove from layout` |
| S6 | "This layout needs the mod <mod-id>" | "It is not installed." | `Copy the install prompt` · `Remove from layout` |
| S7 | "The mod <mod> is off" | none. In safe mode: "Mods are off in safe mode." (and no button) | `Turn on` · `Remove from layout` |
| S8 | "<mod> waits for your review" | none | `Review` |
| S9 | "<mod> does not fit this version of <NAME>" | "It needs API <n>." | `Copy error` · `Remove from layout` |
| S10 | "Empty" | "Drop a panel here." | `+ Add panel` |

- A built-in panel in S3 or S4: the body is "This is a part of <NAME>." The buttons are `Reload` and `Copy error`.
- S3 for a panel that `check` warned about (an inline script): above the error text, "This mod has an inline script. <NAME> blocks inline scripts." (note 8.4).

---

## E5. The toasts (note 8.2, 8.3)

| # | Title | Body | Buttons |
|---|---|---|---|
| T1 | "New mod: <mod> <version>" | "It is off." | `Review` |
| T2 | "<mod> is on" | none | `Add "<panel>" to the layout`, or `Add its panels…` for a mod with 2 or more panels, or none (note 8.1) |
| T3 | "Added <panel>" | none | `Undo` · `Move it…` |
| T4 | "<mod>: <old> → <new>" | none | none |
| T5 | "<mod>: <old> → <new>" | "It is off until you review it." | `Review` |
| T6 | "The mod in mods/<folder> is not valid" | The first line of the `check` error. | `Copy error` |
| T7 | "The mod <mod> was removed" | Only when the active layout has panels of the mod: "Its panels show "It is not installed"." | none |
| T8 | "New layout: <layout>" | When mods are missing: "It needs <n> mods that are not installed." (1: "It needs 1 mod that is not installed.") With its parts in the same event: "With <n> mods and 1 theme." (1 mod: "With 1 mod and 1 theme."; no theme: "With <n> mods.") | `Preview` · `Apply` |
| T9 | "New theme: <theme>" | none | `Preview` · `Apply` |
| T10 | "The layout <file> is not valid" / "The theme <file> is not valid" | The first line of the error. | `Copy error` |
| T11 | "The layout <layout> was removed" / "The theme <theme> was removed" | "<NAME> uses Default." / "<NAME> uses Night." | none |
| T12 | "Removed <panel>" | none | `Undo` |
| T13 | "Removed the mod <mod>" / "Removed the layout <layout>" / "Removed the theme <theme>" | Mod with panels in a layout: "Its panels left your layouts." Active layout: "<NAME> uses Default." Active theme: "<NAME> uses Night." | none |
| T14 | "The layout <layout> changed on disk" | "You use your changed copy. Reset it to use the new file." | `Reset` |
| Grouped (more than 3 of T1, T8, T9 in 10 s) | "<n> new items" | "Open Mods to see them." | `Mods` |

The "Sure?" step of `Reset` and `Remove` uses the label of the app today: the button text changes to "<label>? Click again" (for example "Remove? Click again"), as `ConfirmButton.svelte` does for "Discard".

The text that the Mods window shows before the second click of `Remove` (note 6.2):

| Item | Text |
|---|---|
| A mod | "This deletes the folder of the mod, its approval and its saved data. Its panels leave your layouts." |
| A layout | "This deletes the layout file and your changes to it." |
| A theme | "This deletes the theme file." |

---

## E6. The text that `Copy error` copies (note 6.1)

The reader is an agent. The operator pastes the text into a terminal. Each path is the real absolute path. `<kind>` is `mod`, `layout` or `theme`.

For a mod:

```
<NAME> cannot run the mod <mod-id> <version>.
Mod folder: <USER>/mods/<mod-id>/
Error file: <USER>/errors/mod-<mod-id>.error
Error:
<the full error text>

Read <USER>/AGENTS.md, section "Write a mod". Then repair the mod. Then run: <BIN> check <USER>/mods/<mod-id>
```

For a built-in panel (S3, S4):

```
<NAME> cannot run its panel <panel id>. This is a part of <NAME>, not a mod.
Version of <NAME>: <app version>
Error:
<the full error text>
```

For a layout or a theme (T10, the theme toast of E7):

```
<NAME> cannot read the <kind> <name>.
File: <the path of the file>
Error file: <USER>/errors/<kind>-<name>.error
Error:
<the full error text>

Read <USER>/AGENTS.md, section "Write a <kind>". Then repair the file. Then run: <BIN> check <the path of the file>
```

---

## E7. The theme warnings and the theme error toast (note 7.4)

| Item | Text |
|---|---|
| Toast for a save with lines that the app cannot read | `The theme "<theme>" has <n> lines that <NAME> cannot read.` (1: `…has 1 line that <NAME> cannot read.`) Button: `Copy error` |
| `--text` on `--panel` below 4.5:1 | "The text has a low contrast with its background." |
| `--dim` on `--panel` below 3:1 | "The dim text can be hard to read." |
| `--st-question` on `--panel` below 3:1 | "The question colour can be hard to see." |

---

## E8. The bars and the tooltip (note 5.3, 7.3, 7.6)

| Item | Text |
|---|---|
| Edit bar, left | "EDIT LAYOUT" and the layout title |
| Edit bar, buttons | `+ Add panel` · `Undo` · `Reset` · `Cancel` · `Done` |
| Tooltip of `(locked)` on the terminal | "The terminal is a part of the app. You can move it. You cannot remove it." |
| Preview bar, left | `PREVIEW` and `theme "<theme>"` or `layout "<layout>"` |
| Preview bar, a layout with missing mods | "<n> mods are missing" (1: "1 mod is missing") |
| Preview bar, buttons | `Go back` · `Keep` |
| Safe mode bar | "SAFE MODE  The built-in layout and theme. Your mods and user.css are off." |
| Safe mode bar, buttons | `Mods` · `Leave safe mode` |

---

## E9. The empty states (note 5.7, 6.2)

| Where | Text |
|---|---|
| Tab Mods, no third-party mod | "No mod yet. Tell an agent to add one." |
| Tab Layouts, no installed layout | "No installed layout yet. Tell an agent to add one, or use "Save as" in the layout menu." |
| Tab Themes, no installed theme | "No installed theme yet. Tell an agent to add one." |
| Catalog search, no result | "No panel has this name." |
| Search of the Mods window, no result | "Nothing has this name." |

---

## E10. Safe mode: the Settings line and the README paragraph (note 7.6)

Settings, section "Interface":

> Safe mode: Ctrl+Shift+0

The help line under it:

> Safe mode starts the built-in layout "Default" and the theme "Night". Your mods, user.css and layout changes are off for this run. It deletes nothing. You can also start the app with `agent-tower --safe`.

The README paragraph (for V1-M2, when themes ship):

> **Safe mode.** A theme, `user.css` or a layout can make the app hard to use. Press `Ctrl+Shift+0`, or start the app with `agent-tower --safe`. The app then uses the built-in layout "Default" and the theme "Night". Your third-party mods, `user.css` and your layout changes are off for this run. Safe mode deletes nothing and changes no setting. Your sessions keep running. Click "Leave safe mode" to load your layout, theme and mods again.

---

## E11. `user.css` (note 7.2, 7.1)

| Item | Text |
|---|---|
| The line in the tab Themes | "user.css: on" / "user.css: no file", and `Open folder` |
| The sentence under it | "A new version of <NAME> can break it. Safe mode turns it off." |

---

## E12. What the agent tells the person (note 8.1)

These texts are in `AGENTS.md` (`docs/guide/agents-md.md`, sections 3 to 6). The agent says them to the person after its work.

| After | The agent tells the person |
|---|---|
| A new mod | `Open "Mods" in <NAME>, review "<mod>" and turn it on.` |
| A new layout | `Open "Mods" in <NAME>, tab "Layouts", and choose "<layout title>". "Preview" shows it first.` |
| A new theme | `Open "Mods" in <NAME>, tab "Themes", and choose "<theme>". "Preview" shows it first.` |
| An update with a new capability | `The update asks for a new permission: <plain words>. <NAME> keeps the mod off until you review it again.` |
| A remove | `Click "Remove" for "<mod>" in "Mods". <NAME> then deletes its folder, its approval and its saved data.` |
