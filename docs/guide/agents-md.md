<!--
The text of AGENTS.md. The app writes it to <USER>/AGENTS.md at each start (docs/ipc-mods.md, sections 1 and 10).
The app replaces <NAME>, <BIN>, <USER> and <STATE> with the values of docs/spec.md 11.1 before it writes the file.
Everything below the line "BEGIN AGENTS.md" is the file. This comment and that line are not in the file.
Section 7.3, the table of capabilities. The build writes ONE of the two `floor:read` rows: "set A" when probe P1b
passed, "set B" when it did not. The P1b result is a constant of the build; the same constant selects set A or B of
E2 in docs/guide/v1-texts.md. The build writes `floor:read` with no "(set A)" or "(set B)" label.
A build with no M4 does not write the rows marked "only in a build with M4". So the table of an M3 build has
`floor:read` only.
BEGIN AGENTS.md
-->

# <NAME>: mods, layouts and themes

This file is for an AI agent. Read it to the end before you change a file in this folder.

<NAME> is a desktop app that runs a team of AI agents. This folder, `<USER>`, holds the mods, the layouts and the themes of <NAME>:

- A **mod** adds panels to the app. A panel is a small web page in a sandboxed frame.
- A **layout** puts the panels and the terminal on the screen.
- A **theme** sets the colours, the fonts and the shapes of the app.

The app never downloads anything. You get the files, you copy them here, and you check them. The app sees each change of this folder in about 0.1 s. You do not need to restart the app.

## 1. This folder

| Path | Written by | What it is |
|---|---|---|
| `AGENTS.md` | the app, at each start | This file. |
| `tower.d.ts` | the app, at each start | The TypeScript types of the SDK `tower` (section 7.4). |
| `tokens.css` | the app, at each start | Each theme token, with its default value (section 9). |
| `builtin/` | the app, at each start | Copies for reference: `layouts/default.json`, `layouts/focus.json`, `themes/night.css`, `themes/pixel.css`, `panels.json`. |
| `errors/<kind>-<id>.error` | the app | Why a mod, a layout or a theme is not valid. `<kind>` is `mod`, `layout` or `theme`. The app deletes the file when the item is valid again. |
| `mods/<mod-id>/` | you, or the person | One mod: `mod.json` and its files (section 7). |
| `layouts/<name>.json` | you, the person, or the app ("Save as a new layout") | One layout (section 8). |
| `themes/<name>.css` | you, or the person | One theme (section 9). |
| `user.css` | the person (you only when the person asks) | Optional free CSS for the main window. It has no contract: a new version of <NAME> can break it. |

- Do not edit a file that the app writes. The app writes it again at each start, and your change is lost.
- Do not write in `<STATE>`. That is the folder of the app. It holds the approval of each mod, the saved data of each mod, and the changes of the person to a layout.
- The app does not change your files in `mods/`, `layouts/` and `themes/`. It deletes a file there only when the person clicks "Remove" in the app.

## 2. The rules for an agent

1. Read the instructions of the package and each file of the package before you write a file.
2. Never overwrite a file that exists, unless the person told you to.
3. Before you add a mod, tell the person each capability that its `mod.json` asks for, in plain words. Use the words of section 7.3.
4. A mod runs only after the person approves it in the app. You cannot approve a mod. Do not try.

## 3. Add a mod

The person gives you a URL, for example: `Read ~/.config/agent-tower/AGENTS.md, then add this mod: <url>`

1. Get the files. For a git URL, run `git clone --depth 1 <repository URL> <a temporary folder>`. Then use the folder that the URL names. For example, `https://github.com/owner/repo/tree/main/mod` names the folder `mod` of the branch `main`. Add `--branch <branch>` to the clone when the branch is not the default one.
2. Read `mod.json` and each file of the mod folder (rule 1).
3. Read the `id` in `mod.json`. If `mods/<id>/` exists, stop and ask the person (rule 2).
4. Tell the person each capability of `mod.json`, in the words of section 7.3 (rule 3).
5. Copy the mod folder to `mods/<id>/`. The folder name must be equal to the `id`.
6. Run `<BIN> check <USER>/mods/<id>`. Section 10 tells you how to read the result.
7. If the result is `check failed`, tell the person the `error:` lines, and stop.
8. If the result is `check passed`, tell the person: `Open "Mods" in <NAME>, review "<name>" and turn it on.` (`<name>` is the `name` of `mod.json`.)

The app shows the new mod with the badge "new", and it is off. The person reviews its capabilities in the app, then turns it on.

## 4. Add a layout or a theme

1. Get the files as in section 3, step 1. Read each file (rule 1).
2. A layout goes to `layouts/<name>.json`. A theme goes to `themes/<name>.css`. `<name>` follows section 8 or section 9. If the file exists, stop and ask the person (rule 2).
3. A package can hold a layout, its mods and a theme. Add each part. Add each mod with section 3.
4. Run `<BIN> check` on each part, for example `<BIN> check <USER>/layouts/<name>.json`.
5. Tell the person the name to choose:
    - a layout: `Open "Mods" in <NAME>, tab "Layouts", and choose "<title>". "Preview" shows it first.`
    - a theme: `Open "Mods" in <NAME>, tab "Themes", and choose "<name>". "Preview" shows it first.`

The `theme` field of a layout is a hint only. The app does not change the theme unless the person chooses it.

## 5. Update

Do an update only when the person asked for it.

1. Get the new files as in section 3, step 1. Read each file (rule 1).
2. Compare the `capabilities` of the new `mod.json` with the old one.
3. Copy the new files over the old files in `mods/<id>/`. The person asked for it, so rule 2 allows it.
4. Run `<BIN> check <USER>/mods/<id>`.
5. Tell the person the result. If the new version asks for a new capability, say: `The update asks for a new permission: <the words of section 7.3>. <NAME> keeps the mod off until you review it again.`

The app turns a mod off after a change of its files in two cases: the mod asks for a new capability, or the person did not set "Keep it on when its files change". Then the person reviews it again.

## 6. Remove

The person removes a mod in the app: "Mods", then "Remove". The app then deletes the folder of the mod, its approval and its saved data, and removes its panels from the layouts. Tell the person: `Click "Remove" for "<name>" in "Mods".`

If the person tells you to remove the mod yourself:

1. Delete `mods/<id>/`.
2. Find each file of `layouts/` that holds the text `"<id>/`. Tell the person the names of these layouts. Their slots show "This layout needs the mod <id>". The app keeps the approval record of the mod for 30 days, so the same files are still approved if they come back.

## 7. Write a mod

A mod is a folder `mods/<mod-id>/` with a file `mod.json` and the files of its panels. Each panel is an HTML page in a frame with `sandbox="allow-scripts"`.

### 7.1 `mod.json`

```json
{
    "id": "task-list",
    "name": "Task list",
    "version": "1.0.0",
    "api": 1,
    "description": "Shows the tasks of the open floor.",
    "panels": [
        {
            "id": "main",
            "title": "Task list",
            "entry": "index.html",
            "min": { "w": 200, "h": 120 },
            "single": true,
            "place": "right"
        }
    ],
    "capabilities": ["floor:read"]
}
```

| Field | Required | Rule |
|---|---|---|
| `id` | yes | `^[a-z][a-z0-9-]{1,39}$`. Equal to the folder name. `builtin` is reserved. |
| `name` | yes | 1 to 60 characters. The app shows it as text only. |
| `version` | yes | `MAJOR.MINOR.PATCH`, digits only. |
| `api` | yes | The SDK major version. Write `1`. |
| `description` | no | 300 characters at most. |
| `source` | no | An `https://` URL. A mod with no `source` is a local mod. |
| `panels` | yes | 1 to 8 panels. |
| `panels[].id` | yes | `^[a-z][a-z0-9-]{0,39}$`. Unique in the mod. The full panel id is `<mod-id>/<panel-id>`, for example `task-list/main`. |
| `panels[].title` | yes | 1 to 40 characters. |
| `panels[].icon` | no | A relative path to an SVG or PNG file in the mod folder. |
| `panels[].entry` | yes | A relative path to an HTML file in the mod folder. No `..`, no leading `/`. |
| `panels[].min` | no | `{ "w": <pixels>, "h": <pixels> }`. Default `{ "w": 120, "h": 120 }`. |
| `panels[].single` | no | `true`: a layout holds this panel one time at most. Default `false`. |
| `panels[].place` | no | Where "Add to layout" puts the panel: `left`, `right`, `bottom`, `center`, or `tab:<full panel id>` (for example `tab:builtin/task-board`). Default `right`. |
| `capabilities` | no | The names of section 7.3. Default: none. An unknown name makes the manifest not valid. |

Limits: `mod.json` is 64 KB at most. The mod folder is 20 MB at most, with 2000 files at most.

Note: in `mod.json`, `min` is `{ "w", "h" }`. In a layout file, `min` is one number: pixels on the axis of the parent (section 8).

### 7.2 What a mod file can contain

The app serves each file of a mod with a strict Content Security Policy. So:

- Scripts: files of the mod folder only, as ES modules (`<script type="module" src="...">`). No inline `<script>`, no `eval`, no script from a CDN. Copy each library into the mod folder. `<BIN> check` warns about an inline script, and the app blocks it.
- A mod loads files of its own folder and of `/@tower/v1/` only. It cannot load a file of another mod.
- Styles: files of the mod folder, and inline styles.
- Images and fonts: files of the mod folder, `data:` and `blob:`.
- `fetch` and `WebSocket` are blocked. Only the hosts of an approved `net:<host>` capability are open (a later version of the app).
- No `localStorage`, no cookies, no IndexedDB. Use `tower.storage`.
- No form submit, no pop-up, no navigation, no download, no `alert`.
- The app can reload the frame at any time. Keep each state that matters in `tower.storage`.
- Put a text from the app into the page with `textContent`, not as HTML.

### 7.3 Capabilities

A mod with no capability can draw its panel, show a notice, set the title and the badge of its tab, read the theme tokens, keep its own settings, and make the tab of a session active.

| Capability | From | What it gives | The words for the person |
|---|---|---|---|
| `floor:read` (set A) | M3 | Read the open floor: its name and path, the employees, the sessions and their status, the tasks, the message previews, the activity lines, the questions and the requests. Read the names and paths of the other floors. | "It can read your floor: employees, sessions, tasks, messages and activity, and the names and folders of your other floors." |
| `floor:read` (set B) | M3 | Read the open floor: its name and path, the employees, the sessions and their status, the tasks, the message previews, the activity lines, the questions and the requests. Read the names and paths of the other floors. | "It can read your floor: employees, sessions, tasks, messages and activity, and the names and folders of your other floors. It can send this out of this computer." |
| `tasks:write` | M4, only in a build with M4 | Make, assign and change tasks. | "It can make, assign and change tasks. So it can give work to your employees, and they can run commands." |
| `sessions:control` | M4, only in a build with M4 | Start, resume and stop the session of an employee, with no message. | "It can start, resume and stop the sessions of your employees." |
| `attention:write` | M4, only in a build with M4 | Mark a request for the person as done. | "It can mark a request that an employee made to you as done." |
| `floor:control` | M4, only in a build with M4 | Open another floor. | "It can open another of your floors." |
| `net:<host>` | M4, only in a build with M4 | Use the network to `<host>` only. | "It can send data to <host> and get data from <host>." |

"M3" and "M4" are the milestones of the app that add the capability. This table lists the capabilities of this build of the app. A manifest with a capability that is not in this table is not valid. For a capability of M4 in a build with no M4, `<BIN> check` gives the error "needs <NAME> with M4". A mod never gets the terminal, a file, a program, a message to an employee, the permission rules of a floor or the settings.

### 7.4 The SDK

The types are in `<USER>/tower.d.ts`. Read that file before you write the code.

```html
<link rel="stylesheet" href="/@tower/v1/tower.css">
<script type="module" src="main.js"></script>
```
```js
import { tower } from "/@tower/v1/sdk.js";
const init = await tower.ready();
```

- Call `tower.ready()` first.
- Each read returns a `Promise`. Each `on...` function takes a callback and returns a function that stops it.
- A call with no capability rejects with `{ code: "no_capability" }`.
- When no floor is open, a read gives `null` for one value and `[]` for a list.
- With `floor:read`: `tower.floors`, `tower.employees`, `tower.sessions`, `tower.tasks`, `tower.messages`, `tower.activity`, `tower.attention`.
- With no capability: `tower.ui.toast(text)` (200 characters at most, 1 toast in 5 s at most), `tower.ui.setTitle(text)` (40 characters at most), `tower.ui.setBadge(count)`, `tower.ui.focusSession(id)`, `tower.ui.onVisibility(cb)`, `tower.theme`, `tower.storage` (JSON values, 1 MB at most for each mod, a key has 100 characters at most).
- The SDK applies the theme tokens to the page. Use `var(--tower-...)` in your CSS, and the panel follows the theme.

### 7.5 Tokens

The token names and their defaults are in `<USER>/tokens.css`. `/@tower/v1/tower.css` styles `body`, `button`, `input`, `select`, `textarea`, `code` and the scrollbar as the app does. Use the tokens for each colour, font and size of your panel.

### 7.6 One full small example

This mod lists the tasks of the open floor. It has three files.

`mods/task-list/mod.json`: the manifest of section 7.1.

`mods/task-list/index.html`:

```html
<!doctype html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>Task list</title>
    <link rel="stylesheet" href="/@tower/v1/tower.css">
    <script type="module" src="main.js"></script>
</head>
<body>
    <ul id="tasks"></ul>
    <p id="empty" hidden>No task yet.</p>
</body>
</html>
```

`mods/task-list/main.js`:

```js
import { tower } from "/@tower/v1/sdk.js";

function show(tasks) {
    const rows = tasks.map((task) => {
        const row = document.createElement("li");
        // A text from the app goes in with textContent only, never as HTML.
        row.textContent = `T-${task.id} ${task.title} (${task.status})`;
        return row;
    });
    document.getElementById("tasks").replaceChildren(...rows);
    document.getElementById("empty").hidden = tasks.length > 0;
}

await tower.ready();
show(await tower.tasks.list());
tower.tasks.onChange(show);
```

### 7.7 Hot reload and errors

- Save a file of an enabled mod, and its panels reload. The other panels and the terminal keep their state.
- A local mod stays on when its files change, if its capabilities stay the same.
- A broken mod shows an error card in its slot. Read `<USER>/errors/mod-<id>.error` for the reason. The person can also click "Copy error" and paste the text to you.
- Run `<BIN> check <USER>/mods/<id>` after each change.

## 8. Write a layout

A layout is one JSON file `layouts/<name>.json`. Start from `builtin/layouts/default.json`. Read `builtin/panels.json` for the built-in panel ids.

- `layout`: write `1`.
- `name`: `^[a-z0-9][a-z0-9-]{0,39}$`. Equal to the file name with no `.json`.
- `title`: optional. The name on the screen.
- `theme`: optional. A hint only.
- `requires`: optional. The ids of the mods that the layout uses.
- `root`: the top node.
- Nodes: `row` and `column` (2 or more `children`), `stack` (1 or more leaves, `active`, `collapsed`), `panel` (a leaf with `panel`: a full panel id, and the optional `props` and `id`), and the terminal leaf `{ "core": "terminal" }`.
- Each child can have `size` (`{ "px": <n> }` or `{ "weight": <n> }`, default `{ "weight": 1 }`), `min` and `max` (pixels on the axis of the parent).
- Exactly one terminal leaf. The depth is 8 at most. A file has 64 leaves at most and is 256 KB at most.
- A child of a `row` is not a `row`, and a child of a `column` is not a `column`.
- A panel of a mod that is not installed is valid. Its slot asks the person to install the mod.

The built-in panel ids: `builtin/office-header`, `builtin/agents`, `builtin/team-activity`, `builtin/building`, `builtin/floors`, `builtin/office-room`, `builtin/hierarchy`, `builtin/task-board`.

## 9. Write a theme

A theme is one CSS file `themes/<name>.css`, with one `:root` rule that sets tokens:

```css
/* themes/paper.css */
:root {
    --tower-bg: #f4f1ea;
    --tower-panel: #ffffff;
    --tower-text: #1b2233;
    --tower-accent: #0a7f6b;
    --tower-radius: 2px;
}
```

- `<name>`: `^[a-z0-9][a-z0-9-]{0,39}$`.
- The token names and their defaults are in `tokens.css`. A theme can leave out each token: the default applies.
- The app reads only the tokens in a `:root` rule. It ignores each other rule.
- A value is 200 characters at most. A file is 256 KB at most.
- The app refuses a value that contains `url(`, `image-set(`, `image(`, `@import`, `expression(` (in any case), or one of the characters `\`, `{`, `}`, `;`, `<`.
- A theme sets colours, fonts and sizes. It cannot move or hide a part of the app.
- The app shows a warning when the text has a low contrast. Keep `--tower-text` on `--tower-panel` at 4.5:1 or more, and `--tower-dim` and `--tower-st-question` on `--tower-panel` at 3:1 or more.

## 10. `<BIN> check`

`<BIN> check <path>` checks a mod folder, a layout file or a theme file. It opens no window. It works while the app runs. The path can be outside `<USER>`.

- It prints one line `error: <file>: <text>` or `warning: <file>: <text>` for each finding.
- The last line is `check passed` or `check failed`.
- Exit status: `0` = passed (warnings are possible), `1` = failed, `2` = bad usage or the path does not exist.
- A warning does not stop the item. Tell the person each warning.

If a person says that the app is hard to use after a change, tell them: press `Ctrl+Shift+0`, or start the app with `<BIN> --safe`. Safe mode uses the built-in layout and theme, with no mod and no `user.css`. It deletes nothing.
