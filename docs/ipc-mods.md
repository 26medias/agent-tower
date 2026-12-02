# IPC contract — mods, layouts and themes (V1.0)

Status: accepted (gate 1, T-24; section 9 by T-40). The build starts (order of the operator, 2026-12-01; `docs/plan-v1.md`). `senior-engineer` owns this file, as he owns the other `docs/ipc-*.md` files. A rule that changes the model or a frozen name needs a decision of the operator, through Maya.

This file is the public contract of V1.0. The decisions and their reasons are in `docs/spec.md`, section 11. The screens are in `docs/design/v1-layout-mods-theme.md` (the design note of Ines).

Labels: VERIFIED = read in the code. PROBED = a test ran; the report is named. NOT TRACED = not verified; nothing is built on it.

Placeholders. `docs/spec.md` section 11.1 is the only place that gives their values.

| Placeholder | Value in V1.0 |
|---|---|
| `<NAME>` | Agent Tower |
| `<BIN>` | `agent-tower` |
| `<USER>` | `~/.config/agent-tower/`, always (spec 11.1; it does not follow `$XDG_CONFIG_HOME`) |
| `<STATE>` | the app config folder of Tauri, `~/.config/dev.agenttower.app/` on Linux (`src-tauri/src/lib.rs:164`, `src-tauri/tauri.conf.json:5`) |
| `<SCHEME>` | `tower-mod` |

Each name in a `FROZEN` block freezes at the release of the milestone that the block names. A change after that needs `api: 2`.

---

## 1. Folders

`<USER>` is the folder for a person and for an agent. The app reads it. The app writes only the files marked "app".

```
<USER>/
    AGENTS.md              app, at each start. An agent reads it. (section 10)
    tower.d.ts             app, at each start. The types of section 5.
    tokens.css             app, at each start. Each token of section 8 with its default.
    builtin/               app, at each start. Read-only copies for reference:
        layouts/default.json, layouts/focus.json, themes/night.css, themes/pixel.css, panels.json
    mods/<mod-id>/         a mod: mod.json and its files (section 2)
    layouts/<name>.json    a layout (section 7)
    themes/<name>.css      a theme (section 8)
    user.css               optional, no contract (section 8.4)
    errors/<kind>-<id>.error   app. The reason when an item is not valid. Deleted when the item is valid again.
```

`<STATE>` is the folder of the app. `AGENTS.md` does not describe it and tells an agent not to write there.

```
<STATE>/
    mods.json              the approval record of each mod (section 3)
    mod-data/<mod-id>.json the storage of a mod (tower.storage)
    layouts/<name>.json    the changed copy of the operator for the layout <name> (section 7.4)
    (the settings file that exists)   the active layout name, the active theme name
```

Rules:
- The app never changes a file of `<USER>/mods/`, `<USER>/layouts/`, `<USER>/themes/`, and never changes `<USER>/user.css`.
- The app makes one kind of new file there: a new layout, for "Save as a new layout".
- The app deletes there only for "Remove" in the app, after a person confirmed: a mod folder (`mod_remove`), a layout file (`layout_delete`), a theme file (`theme_delete`).
- `<kind>` in an error file name is `mod`, `layout` or `theme`.

FROZEN at M1: `<USER>`, `layouts/`, `builtin/`, `errors/`. FROZEN at M2: `themes/`, `user.css`, `tokens.css`. FROZEN at M3: `mods/`, `AGENTS.md`, `tower.d.ts`.

---

## 2. The mod manifest: `mods/<mod-id>/mod.json`

```json
{
    "id": "team-pulse",
    "name": "Team pulse",
    "version": "1.0.0",
    "api": 1,
    "description": "Shows the activity of the team as a chart.",
    "source": "https://github.com/owner/repo/tree/main/mod",
    "panels": [
        {
            "id": "main",
            "title": "Team pulse",
            "icon": "icon.svg",
            "entry": "index.html",
            "min": { "w": 200, "h": 120 },
            "single": true,
            "place": "left"
        }
    ],
    "capabilities": ["floor:read"]
}
```

| Field | Type | Required | Rule |
|---|---|---|---|
| `id` | string | yes | `^[a-z][a-z0-9-]{1,39}$`. Equal to the folder name. `builtin` is reserved. |
| `name` | string | yes | 1 to 60 characters. Shown as text only. |
| `version` | string | yes | `MAJOR.MINOR.PATCH`, digits only. |
| `api` | integer | yes | The SDK major version. V1.0 accepts `1` only. |
| `description` | string | no | At most 300 characters. |
| `source` | string | no | An `https://` URL. No `source` = a local mod (section 3). |
| `panels` | array | yes | 1 to 8 panels. |
| `panels[].id` | string | yes | `^[a-z][a-z0-9-]{0,39}$`, unique in the mod. |
| `panels[].title` | string | yes | 1 to 40 characters. |
| `panels[].icon` | string | no | A relative path in the mod folder to an SVG or PNG file. The host shows it with `<img>` only. |
| `panels[].entry` | string | yes | A relative path in the mod folder to an HTML file. No `..`, no leading `/`. |
| `panels[].min` | `{w, h}` | no | Pixels. Default `{ "w": 120, "h": 120 }`. |
| `panels[].single` | boolean | no | Default `false`. `true`: a layout holds this panel one time at most. |
| `panels[].place` | string | no | A hint for "Add to layout": `left`, `right`, `bottom`, `center`, or `tab:<full panel id>` (for example `tab:builtin/task-board` or `tab:weather/main`; a `builtin/...` id is a valid target). Default `right`. Meaning: `left`, `right`, `bottom` = a new stack at that edge of the window; `center` = a new stack above the terminal, with half of its slot; `tab:X` = a tab in the stack that holds X. A hint that is not possible (X is not in the layout) gives `right`. The hint is a default only; the layout file decides (design note 5.7). |
| `capabilities` | array of string | no | Names of section 4. Default: empty. A name that THIS build does not know makes the manifest not valid. A build knows the names of the milestones that it has: an M3 build knows `floor:read` only. So `tasks:write` is not valid in an M3 build (`check`: "needs <NAME> with M4"), and valid in an M4 build. Reason: an M3 build cannot approve an M4 capability, and a mod that cannot be turned on must say so at `check`. |

- The app ignores a field that it does not know. A later minor version can add fields.
- A manifest larger than 64 KB is not valid. A mod folder larger than 20 MB or with more than 2000 files is not valid. (DECISION (operator, 2026-11-24), at gate 1. The numbers do not freeze.)
- A full panel id is `<mod-id>/<panel-id>`, for example `team-pulse/main`.

FROZEN at M3: the field names of the table, the id patterns, the `place` values.

### 2.1 What a mod file can contain

The frame of a mod gets this CSP header on each response (section 6.2). The results for the author:

- Scripts: files of the mod folder only, as ES modules (`<script type="module">`). The SDK is an ES module, and no global `tower` exists, so a classic script cannot get the SDK. No inline `<script>`, no `eval`, no script from a CDN. A mod copies its libraries into its folder.
- A mod loads files of its own folder and of `/@tower/v1/` only. It cannot load a file of another mod (the CSP of 6.2 has path sources).
- Styles: files of the mod folder, and inline styles.
- Images and fonts: files of the mod folder, `data:` and `blob:`.
- Network: none, except the hosts of its approved `net:` capabilities (M4).
- No `localStorage`, no cookies, no IndexedDB: the origin of the frame is opaque (PROBED, `.swarm/reports/T-5.md` section 2). Use `tower.storage`.
- No form submit, no pop-up, no navigation, no download, no modal dialog (`alert`).
- The host can reload the frame at any time. A mod keeps the state that matters in `tower.storage`.

### 2.2 Validation details (task T-40)

The table above does not say these points. The validator of `check` and of the app follow them. Each one is a DECISION default of T-40, from the gaps that the fixture mod found (`.swarm/reports/T-46.md`, G6 to G18). The tech lead can change one before M3 ships.

- **The file (G16).** `mod.json` is UTF-8 with no byte order mark, plain JSON (no comment, no trailing comma). A key that is two times in one object makes the manifest not valid. The app ignores an unknown field at each level (the top, `panels[]`, `min`).
- **Characters (G6).** A length in characters counts Unicode code points (as `MESSAGE_MAX_CHARS` of the app). This applies to `name`, `description`, `panels[].title`, and to the limits of `tower.ui.setTitle`, `tower.ui.toast` and the storage key (5.2).
- **`version` (G7).** Three parts, each `0` or a number with no leading zero and at most 9 digits: `^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$`.
- **`api` (G8).** The JSON integer `1`. `1.0` and `"1"` are not valid.
- **`source` (G9).** A URL that parses, with the scheme `https`, a host, and no user name or password.
- **`entry` and `icon` (G10, G11).** The same path rules for both: relative, no `..` part, no leading `/`, no `\`, no query (`?`) and no fragment (`#`); a sub-folder is allowed. The file must exist and resolve (after symbolic links) inside the mod folder. `entry` ends in `.html` or `.htm`; `icon` ends in `.svg` or `.png`. The extension decides, with no case.
- **`min` (G12).** When `min` is there, both `w` and `h` are integers from 1 to 10000.
- **`place` (G13).** A value that is not `left`, `right`, `bottom`, `center` or `tab:<full panel id>` (with a full panel id of the form of 2 or 7.3) gives one `warning:` line in `check` and in `warnings`, and the value `right`; the manifest stays valid (T-66: a later minor version can add values within `api: 1`). A valid `tab:X` whose `X` is not in the layout gives `right` (the table above).
- **`capabilities` (G14).** A name that is two times in the list gives a warning, and the app uses the list with no duplicate. For `net:<host>` (M4): lower case only, no trailing dot, a name with letters outside ASCII in its punycode form (`xn--`), a port from 1 to 65535.
- **Sizes (G15).** KB and MB count 1024 bytes. Each file of the folder counts, also a dot file (a `.git` folder after `git clone` counts: `AGENTS.md` tells the agent to copy the mod folder only). A symbolic link counts 0 bytes and is not followed for the count. `files_hash` (section 3) takes the target text of a link as its content.
- **A file in `mods/` (G18).** A file that is not a folder is not a mod: the app ignores it, with no item and no message. A folder whose name is not a valid id is an `invalid` item with the error "The folder name is not a valid mod id."

---

## 3. Approval

The record of a mod in `<STATE>/mods.json`:

```
{ id, enabled, approved_capabilities[], approved_version, files_hash, keep_on, source }
```

- `approved_version`: the `version` of the manifest at the last approval. The UI shows "update" and "1.0.0 → 1.1.0" from it.
- `files_hash`: SHA-256 over the sorted list of (relative path, content) of each file of the mod folder.
- `keep_on`: the switch "Keep it on when its files change, if the permissions stay the same" (design note 6.5). Its first value is `true` for a local mod (no `source`) and `false` for a mod with a `source`. The operator sets it in the review dialog.
- `source`: a copy of the `source` of the manifest at the last approval. The app does not know the URL that an agent installed from: the agent copies files, and the app sees a folder (G1). So a mod "from a URL" is a mod whose manifest has `source`. A test of a mod from a URL (design note, M3 step 5) uses a manifest with `source`.

State rules. "Run" = the app serves its files and makes its frames.

| Event | Result |
|---|---|
| A new mod folder, valid | Not enabled. State `needs_review`. |
| The operator approves (`mod_set_enabled` with the capability list and the files hash that the dialog showed, 9.2) | Enabled. The record takes the list and the hash. |
| A file changes; the manifest asks for no capability outside `approved_capabilities`; `keep_on` is true | Stays enabled. The record takes the new hash. The frames of this mod reload. |
| The same, `keep_on` is false | Not enabled. State `needs_review`. |
| The manifest asks for a capability outside `approved_capabilities` | Not enabled. State `needs_review`. `keep_on` has no effect. |
| The manifest asks for fewer capabilities | Stays enabled. `approved_capabilities` becomes the smaller list. |
| The manifest is not valid | Not enabled. State `invalid`. `errors/mod-<id>.error` has the reason. The record stays. |
| The folder is removed | The record stays for 30 days (so a mod that comes back with the same hash is still approved), then goes. |
| Safe mode | No third-party mod runs. Safe mode itself deletes and changes nothing. "Remove" in safe mode works as usual (a command of the operator). |

- A mod runs only when `enabled` is true AND the hash of the folder is the hash of the record. The Rust side checks this at each request of the scheme handler (section 6.2).
- The capability list that the broker uses is `approved_capabilities`. It is never the list of the manifest.
- Limit that the specification states (spec 11.6): an agent with the file rights of the user can edit `<STATE>/mods.json`. The record is hard to forge. It is not impossible to forge.

---

## 4. Capabilities

| Name | From | A mod with it can | Level in the review dialog |
|---|---|---|---|
| (default, no name) | M3 | Draw its panel. Show a toast. Set its title and its badge. Read the theme tokens. Keep its own storage. Focus the tab of a session. | not listed |
| `floor:read` | M3 | Read the open floor: its name and path, employees, sessions and their status, tasks, message previews, activity lines, questions and requests. Read the names and paths of the other known floors (the dialog line says "and the folders of your other floors"). | 1 "read" (see the note) |
| `tasks:write` | M4 | Make a task, assign a task, change the status of a task. | 3 "high" (see the note) |
| `sessions:control` | M4 | Start, resume and stop the session of an employee. It cannot send a message with the start. | 2 "change" |
| `attention:write` | M4 | Mark a request for the operator as done. | 2 "change" |
| `floor:control` | M4 | Open another known floor. | 2 "change" |
| `net:<host>` | M4 | Use the network to `<host>` only. | 3 "high" |

`net:<host>`: `<host>` is a DNS name, with an optional port. No path, no wildcard, no IP address except `127.0.0.1` and `localhost`. The scheme is `https` (and `wss`), or `http` (and `ws`) for `127.0.0.1` and `localhost`.

Notes:
- `floor:read`: until probe P1b passes (spec 11.6), a mod with `floor:read` can send out what it reads, with no `net:` capability. If P1b fails, `floor:read` has level 3 and the dialog says so.
- `tasks:write`: an employee acts on a task that it gets. So a mod with `tasks:write` can give work to an agent that has a shell. The dialog line must say this. Level 3 (gate 1 finding 10; DECISION (operator, 2026-11-24)).
- Reserved, NOT in V1.0: `employees:write` (an employee file holds its permission policy and its role text; a mod must never change the permission policy), `terminal:read`, `terminal:write`, `messages:send`, `fs:*`, `exec`. A manifest that names one of them is not valid in V1.0.

A mod never gets: the permission rules of a floor, the settings, the program paths, the debug paste, a merge or a discard of a task branch, the text of a terminal.

FROZEN at M3: `floor:read`. FROZEN at M4: the other names and the `net:<host>` form.

---

## 5. SDK v1: the `tower` object

A mod page loads the SDK and the token stylesheet from fixed addresses:

```html
<link rel="stylesheet" href="/@tower/v1/tower.css">
<script type="module" src="main.js"></script>
```
```js
import { tower } from "/@tower/v1/sdk.js";
const init = await tower.ready();
```

- Each read is a function that returns a `Promise`. Each `on...` function takes a callback and returns a function that stops the subscription.
- A call with no capability rejects with `{ code: "no_capability" }`.
- A value is plain JSON. A time is Unix milliseconds.
- When no floor is open, each read of the open floor gives the empty value: `null` for a single value (`floors.current()`, `sessions.active()`), `[]` for a list. It never rejects for this.
- "M3" or "M4" says in which milestone the member ships.

### 5.1 Types

```ts
type Status = "starting" | "working" | "idle" | "question" | "done" | "stopped";
type TaskStatus = "todo" | "in_progress" | "blocked" | "review" | "done";
type Unsubscribe = () => void;

interface Init {
    api: 1;
    appVersion: string;
    mod: { id: string; version: string };
    panel: { id: string; instance: string; props: Record<string, unknown> };
    capabilities: string[];           // the approved list
    visible: boolean;
}
interface Floor       { path: string; name: string; description: string | null }
interface FloorRef    { path: string; name: string | null; open: boolean }
interface Employee    { slug: string; name: string; role: string; manager: string | null;
                        cli: string; model: string | null }  // cli: "claude", "codex", "opencode" today; the list can grow
interface Session     { id: string; slug: string; status: Status; canResume: boolean }
interface Task        { id: number; title: string; description: string; parent: number | null;
                        creator: string; assignee: string | null; status: TaskStatus;
                        report: string | null; branch: string | null;
                        createdAt: number; updatedAt: number }
interface Message     { at: number; from: string; fromName: string; to: string; toName: string;
                        kind: "message" | "task"; taskId: number | null; preview: string }
interface ActivityEntry { id: number; at: number; kind: string; text: string; slug: string | null }
interface Question    { sessionId: string; slug: string; label: string }
interface OperatorRequest { id: number; slug: string; name: string; role: string; text: string; at: number }
interface TowerError  { code: "no_capability" | "unknown_method" | "bad_args" | "not_found"
                            | "failed" | "rate_limited"; message: string }  // message: the fixed text of 6.4 rule K7
```

Where the fields come from (VERIFIED): `Employee`, `SessionView`, `FloorView`, `OperatorRequest` at `ui/src/lib/types.ts:16-78`; `TaskView` at `types.ts:252-268`; `MessageDeliveredPayload` at `types.ts:199-209`; `ActivityEntry` at `ui/src/lib/activity.ts:16`; `Question` at `ui/src/lib/store.svelte.ts:87-94`. The SDK types are their own shapes. A change of an internal view does not change them.

Left out on purpose: `Employee.policy`, `Employee.roleText`, `Employee.effort`, `SessionView.draft`, `SessionView.messageWaiting`, the worktree fields of a task, the logo fields. `Message.preview` is the 80 characters that the event has (`types.ts:209`); the full text of a message is not in the SDK.

### 5.2 Members

```ts
tower.version: 1
tower.ready(): Promise<Init>                                                   // M3

// cap floor:read                                                              // M3
tower.floors.current(): Promise<Floor | null>
tower.floors.list(): Promise<FloorRef[]>
tower.floors.onChange(cb: (floor: Floor | null) => void): Unsubscribe
tower.employees.list(): Promise<Employee[]>
tower.employees.get(slug: string): Promise<Employee | null>
tower.employees.onChange(cb: (employees: Employee[]) => void): Unsubscribe
tower.sessions.list(): Promise<Session[]>
tower.sessions.get(id: string): Promise<Session | null>
tower.sessions.active(): Promise<Session | null>                 // the session of the active terminal tab
tower.sessions.onChange(cb: (session: Session) => void): Unsubscribe
tower.tasks.list(): Promise<Task[]>
tower.tasks.get(id: number): Promise<Task | null>
tower.tasks.onChange(cb: (tasks: Task[]) => void): Unsubscribe
tower.messages.recent(): Promise<Message[]>                      // at most the last 100 of this app run
tower.messages.onDelivered(cb: (message: Message) => void): Unsubscribe
tower.activity.list(): Promise<ActivityEntry[]>                  // at most 30 lines, newest first
tower.activity.onEntry(cb: (entry: ActivityEntry) => void): Unsubscribe
tower.attention.questions(): Promise<Question[]>                 // the open floor only
tower.attention.requests(): Promise<OperatorRequest[]>           // the open floor only
tower.attention.onChange(cb: () => void): Unsubscribe

// default, no capability                                                      // M3
tower.ui.toast(text: string, options?: { kind?: "info" | "error" }): Promise<void>
tower.ui.setTitle(text: string): Promise<void>                   // the tab title of this panel, at most 40 characters
tower.ui.setBadge(count: number | null): Promise<void>
tower.ui.focusSession(id: string): Promise<void>                 // makes the terminal tab active
tower.ui.onVisibility(cb: (visible: boolean) => void): Unsubscribe
tower.theme.tokens(): Promise<Record<string, string>>            // "--tower-accent" -> "#5ee0c0"
tower.theme.onChange(cb: (tokens: Record<string, string>) => void): Unsubscribe
tower.storage.get(key: string): Promise<unknown>
tower.storage.set(key: string, value: unknown): Promise<void>
tower.storage.remove(key: string): Promise<void>
tower.storage.keys(): Promise<string[]>

// cap tasks:write                                                             // M4
tower.tasks.create(input: { title: string; description: string }): Promise<Task>
tower.tasks.assign(id: number, slug: string): Promise<Task>
tower.tasks.update(id: number, status: TaskStatus, note?: string): Promise<Task>
// cap sessions:control                                                        // M4
tower.sessions.start(slug: string): Promise<Session>
tower.sessions.resume(slug: string): Promise<Session>
tower.sessions.stop(id: string): Promise<void>
// cap attention:write                                                         // M4
tower.attention.clearRequest(id: number): Promise<void>
// cap floor:control                                                           // M4
tower.floors.open(path: string): Promise<Floor>                  // a path of tower.floors.list() only
```

Rules:
- The SDK applies the theme tokens to the document of the mod at `ready()` and at each change. A mod that uses `var(--tower-...)` needs no code for the theme.
- `tower.ui.toast`: text only, at most 200 characters. The host adds the name of the mod. At most 1 toast in 5 s for each mod; more reject with `rate_limited`.
- `tower.storage`: JSON values. At most 1 MB for each mod in total. A key has at most 100 characters.
- `tower.sessions.start` and `resume` send no message to the agent. The first message stays a right of the operator and of the employees (spec 4.5).
- `tower.tasks.create` makes a task with the creator `operator`. The core records the id of the mod in the task event (M4; the field is for `senior-engineer` to define).
- A mod with `net:<host>` uses `fetch` and `WebSocket` of the browser. The SDK has no network function.
- Not in v1: a member for the terminal, for a message to an employee, for the layout, for a merge, for an employee change, for a raw hook event.

Points that the fixture mod found (`.swarm/reports/T-46.md`, G17 to G23). Each one is a DECISION default of T-40:
- **Calls before `ready()` (G23).** The SDK holds each call and each subscription until `init` came, then sends them in order. A mod does not need to wait for `ready()`, but the examples do.
- **`tasks.list()` (G17).** All tasks of the open floor, as `task_list` of the floor gives them. The broker reads them with `task_list` when the store of the host does not hold them all.
- **Another floor opens (G19).** The host sends `floors.changed` first, then `employees.changed`, `tasks.changed` and `attention.changed` with the values of the new floor, and one `sessions.changed` for each session of the new floor. A mod that reads all again on `floors.onChange` works too.
- **`sessions.onChange` (G22).** One `Session` for each change, as the other topics give a list. A session of an employee that was removed sends no event; `sessions.list()` no longer has it. A mod that needs the full list reads `sessions.list()` again on `employees.onChange`.
- **`Question.label` (G20).** The text that the app shows for the question: `<Name> (<Role>)` of the employee, or `Setup agent` (`ui/src/lib/store.svelte.ts:90-91`).
- **`tower.ui.setBadge` (G21).** `null` or `0`: no badge. An integer from 1 to 999: that number. More than 999: `999+`. A negative number or a number that is not an integer: `bad_args`.

### 5.3 Method table of the broker

The broker has one closed table. A method that is not in the table gets `unknown_method`. A method name is never used to build a command name.

| Method | Capability | Source in the host |
|---|---|---|
| `floors.current`, `floors.list` | `floor:read` | the store (`floorView`, `floors`) |
| `employees.list`, `employees.get` | `floor:read` | the store (`floorView.employees`) |
| `sessions.list`, `sessions.get`, `sessions.active` | `floor:read` | the store (`sessionState`) |
| `tasks.list`, `tasks.get` | `floor:read` | the store (`tasksByPath`); command `task_get` when the task is not loaded |
| `messages.recent` | `floor:read` | a ring that the broker fills from `message-delivered` |
| `activity.list` | `floor:read` | the store (`activity`) |
| `attention.questions`, `attention.requests` | `floor:read` | the store, filtered to the open floor |
| `ui.toast`, `ui.setTitle`, `ui.setBadge`, `ui.focusSession` | default | the host UI |
| `theme.tokens` | default | the theme engine |
| `storage.get`, `storage.set`, `storage.remove`, `storage.keys` | default | commands `mod_storage_*` (section 9) |
| `tasks.create` | `tasks:write` | command `task_create` |
| `tasks.assign` | `tasks:write` | command `task_assign` |
| `tasks.update` | `tasks:write` | command `task_update` |
| `sessions.start` | `sessions:control` | command `session_start` with `firstMessage: null` |
| `sessions.resume` | `sessions:control` | command `session_resume` with `message: null` |
| `sessions.stop` | `sessions:control` | command `session_stop` |
| `attention.clearRequest` | `attention:write` | command `operator_request_clear` |
| `floors.open` | `floor:control` | command `floor_open`, after a check that the path is in `floor_list` |

Topics for a subscription:

| Topic | Capability | Core event that feeds it (the observer methods, `src-tauri/src/lib.rs:28-94`) |
|---|---|---|
| `floors.changed`, `employees.changed` | `floor:read` | `floor-changed` |
| `sessions.changed` | `floor:read` | `session-changed`, `employee-started` |
| `tasks.changed` | `floor:read` | `tasks-changed` |
| `messages.delivered` | `floor:read` | `message-delivered` |
| `activity.entry` | `floor:read` | the activity list of the store |
| `attention.changed` | `floor:read` | `session-changed`, `operator-request`, `floor-changed` |
| `theme.changed`, `ui.visibility` | default | the host UI |

Each event of the open floor only. An event of another floor never goes to a mod.

FROZEN at M3: the member names, the type fields and the topic names marked M3. FROZEN at M4: those marked M4.

---

## 6. The frame and the wire protocol

### 6.1 The frame

- One frame for each panel instance: `<iframe sandbox="allow-scripts" src="<SCHEME>://localhost/mods/<mod-id>/<entry>">`.
- The `sandbox` attribute has `allow-scripts` and no other token.
- The host makes the frame only for an enabled mod and never in safe mode.
- The content of a leaf lives in one overlay layer. The host puts each content box over the slot of its leaf by position (PROBED, `.swarm/reports/T-8.md`, `HandTree.svelte` mode `overlay`). The host never moves the DOM node of a frame: a move reloads the frame (PROBED in Chromium and WebKitGTK, T-8 section 0).
- A frame of a tab that is not active stays alive, with `visibility: hidden`, and keeps its last box.
- The host counts the `load` events of a frame. The host starts each load (it sets `src`). A `load` that the host did not start means that the frame navigated: the host stops the broker for this frame, removes the frame and shows the card "stopped" (design note 6.1, S4).

### 6.2 The scheme handler (Rust)

| Address | Content |
|---|---|
| `<SCHEME>://localhost/mods/<mod-id>/<path>` | A file of `<USER>/mods/<mod-id>/` |
| `<SCHEME>://localhost/@tower/v1/sdk.js` | The SDK, from the app |
| `<SCHEME>://localhost/@tower/v1/tower.css` | The token defaults and the base element styles, from the app |

- The handler refuses (status 403): a mod that does not run (section 3), a path with `..`, an absolute path, a path that resolves (after symbolic links) outside the mod folder.
- Each response has `Access-Control-Allow-Origin: *`. Without it a module script does not load in the frame (PROBED, T-5 run 1 line 23).
- Each response has `Cache-Control: no-store`.
- Each response has a `Content-Type` from the extension of the file, with no case (G5; DECISION default, T-40), and `X-Content-Type-Options: nosniff`. A module script needs a JavaScript type, or WebKit refuses it. PROBED (T-39): a module script and a classic script with `text/javascript` from the scheme handler ran in the frame.

| Extension | `Content-Type` |
|---|---|
| `.html`, `.htm` | `text/html; charset=utf-8` |
| `.js`, `.mjs` | `text/javascript; charset=utf-8` |
| `.css` | `text/css; charset=utf-8` |
| `.json` | `application/json` |
| `.svg` | `image/svg+xml` |
| `.png`, `.jpg`, `.jpeg`, `.gif`, `.webp` | `image/png`, `image/jpeg`, `image/jpeg`, `image/gif`, `image/webp` |
| `.woff`, `.woff2`, `.ttf`, `.otf` | `font/woff`, `font/woff2`, `font/ttf`, `font/otf` |
| `.txt`, `.md` | `text/plain; charset=utf-8` |
| each other extension | `application/octet-stream` |
- Each HTML response has this header. The `connect-src` list comes from `approved_capabilities`, never from the manifest:

```
Content-Security-Policy: default-src 'none';
    script-src <SCHEME>://localhost/mods/<mod-id>/ <SCHEME>://localhost/@tower/v1/;
    style-src <SCHEME>://localhost/mods/<mod-id>/ <SCHEME>://localhost/@tower/v1/ 'unsafe-inline';
    img-src <SCHEME>://localhost/mods/<mod-id>/ data: blob:;
    font-src <SCHEME>://localhost/mods/<mod-id>/ data: blob:; connect-src <hosts of the approved net: capabilities>;
    form-action 'none'; base-uri 'none'; frame-src 'none'
```

- `font-src` has `blob:` (G2; T-40): section 2.1 allows fonts from `blob:`, and a `blob:` URL is made in the frame, so it opens no network path (confirmed, T-66; no operator decision: it adds no network source).
- With no approved `net:` capability, the directive is `connect-src 'none'` (G24). An empty source list means the same in CSP, but the contract writes it.

The path sources stop mod A from loading a file of mod B. PROBED (`.swarm/reports/T-39.md` section 4): in WebKitGTK 2.52.6 a script of `mods/b/` was never requested by a frame of mod A with this CSP, and the same frame with a CSP of the host only loaded it.

PROBED (T-5): this form of CSP blocks `fetch` and `<img>` to a host that is not listed. It does NOT block a navigation of the frame (spec 11.6, probe P1b).

The form `<SCHEME>://localhost/<path>` is the form that P1 ran (`modprobe://localhost/frame.html`). A host name for each mod is NOT TRACED and is not used.

### 6.3 Messages

All messages are objects with `tower: 1`. The host accepts a message only when `event.source` is the `contentWindow` of a frame that it made (PROBED: `origin` is the text `null`, `source` is the frame, T-5 run 1 lines 20-34). The host posts to a frame with the target origin `*`, because the origin of the frame is opaque.

Frame to host:

| `type` | Fields | Meaning |
|---|---|---|
| `hello` | — | The SDK loaded. The host answers `init`. |
| `call` | `id` (number), `method` (string), `args` (array) | One call. One `result` answers it. |
| `sub` | `id` (number), `topic` (string) | Start a subscription. One `result`, then `event` messages. |
| `unsub` | `id` (number) | Stop it. |

Host to frame:

| `type` | Fields | Meaning |
|---|---|---|
| `init` | the fields of `Init`, and `tokens` | The answer to `hello`. The SDK applies `tokens` to the document (5.2) and does not put them in the value of `ready()`: a mod reads them with `theme.tokens()` (G4). |
| `result` | `id`, `ok` (boolean), `value` or `error` (`TowerError`) | The answer to a `call` or a `sub`. |
| `event` | `sub` (the id of the `sub`), `payload` | One event of a topic. |

Limits (DECISION default): a message is at most 256 KB as JSON. A frame can have 20 calls in flight and 50 subscriptions. More get `rate_limited`. The host drops a message that is not an object of this table.

### 6.4 Rules for the host code (the invoke key)

Fact (PROBED, T-5 section 2): the frame has the raw IPC channel of the webview. Only the invoke key of Tauri stops a command from a frame. With the key, a frame runs each command.

Where the key is (VERIFIED in the source of tauri 2.12.7, gate 1 finding 3): a constant in a closure of the init script (`scripts/ipc-protocol.js:12`), sent as the header `Tauri-Invoke-Key` with each `invoke` (`ipc-protocol.js:35`). Tauri injects that script into the main frame only (`src/manager/webview.rs:184`, `main_frame_script`). The key is not in a served file of the main window. A script that runs in the main window can read the key (for example by a wrap of `Headers.prototype.set`; read in the code, not run). Tauri prints the expected key to stderr at each message with a wrong key (`src/webview/mod.rs:2009-2024`).

- **K1.** One module, the broker, is the only code that calls `postMessage` on the window of a frame, and the only code that listens to messages of a frame.
- **K2.** Each value that the broker posts goes through one function, `plain()`. It REFUSES (throws) a value that is not plain JSON: an object whose prototype is not `Object.prototype` or `Array.prototype` or `null`, a function, an object with a `toJSON` member, a `BigInt`, a symbol, a cycle, `undefined` in an array, a number that is not finite. It does not convert. Then it returns a deep copy. A refused value gives the frame the error `failed`. The broker gives no transfer list. Reason (gate 1 finding 1, run): `JSON.parse(JSON.stringify(v))` turns a Tauri `Channel` into the text `__CHANNEL__:<id>` (its `toJSON`), a `MessagePort` into `{}`, and throws on `window`.
- **K3.** The broker module imports nothing of `@tauri-apps/api` and does not use `window.__TAURI_INTERNALS__`. It gets the host functions of the method table as arguments.
- **K4.** A string from a mod (a title, a toast, a manifest field, an error text) goes into the host page as text only. Never as HTML. An icon of a mod shows with `<img>` only. Reason: a script injection in the host page can read the invoke key (see above), so it gives the full command set. K4 is the critical rule.
- **K5.** The method table of 5.3 is a constant. The broker builds no command name from a mod string.
- **K6.** The Rust side never writes the invoke key into a response of the scheme handler. No file of `/@tower/v1/` and no mod file is made from a template that holds the key.
- **K7.** The broker sends a fixed `message` for each error code: `no_capability` = "This mod has no capability for this call.", `unknown_method` = "No such method.", `bad_args` = "The arguments are not valid.", `not_found` = "Not found.", `failed` = "The call failed.", `rate_limited` = "Too many calls. Wait and try again.". It never sends the text of a command error, a path or a stack to a frame.
- **K8.** The log of the app (its stderr) can hold the invoke key after a hostile message (see above). No path that a mod can read gets that log. A test that runs a hostile mod redacts the key in its own logs.

The tests that prove these rules are in spec 11.9 (tests K-1 to K-4).

---

## 7. The layout file: `layouts/<name>.json`

```json
{
    "layout": 1,
    "name": "default",
    "theme": "night",
    "requires": ["team-pulse"],
    "root": {
        "type": "row",
        "children": [
            { "type": "column", "size": { "px": 320 }, "min": 240, "children": [
                { "type": "panel", "panel": "builtin/office-header", "size": { "px": 104 } },
                { "type": "panel", "panel": "builtin/agents", "size": { "weight": 3 } },
                { "type": "panel", "panel": "builtin/team-activity", "size": { "weight": 2 } },
                { "type": "stack", "size": { "weight": 3 }, "active": 0, "children": [
                    { "type": "panel", "panel": "builtin/building" },
                    { "type": "panel", "panel": "builtin/floors" } ] } ] },
            { "type": "column", "size": { "weight": 1 }, "min": 480, "children": [
                { "type": "stack", "size": { "weight": 42 }, "active": 0, "children": [
                    { "type": "panel", "panel": "builtin/office-room" },
                    { "type": "panel", "panel": "builtin/hierarchy" } ] },
                { "core": "terminal", "size": { "weight": 58 } } ] },
            { "type": "stack", "size": { "px": 260 }, "collapsed": false, "active": 0, "children": [
                { "type": "panel", "panel": "builtin/task-board" } ] }
        ]
    }
}
```

This example is the layout "Default" of the design note, section 4.1.

### 7.1 Top fields

| Field | Type | Required | Rule |
|---|---|---|---|
| `layout` | integer | yes | The format version. V1.0 accepts `1`. |
| `name` | string | yes | `^[a-z0-9][a-z0-9-]{0,39}$`. Equal to the file name with no `.json`. A file of `<USER>/layouts/` with the name of a built-in layout (`default`, `focus`) is not valid (DECISION default, T-40). |
| `title` | string | no | The name on the screen. Default: `name`. |
| `theme` | string | no | A hint. The app never changes the theme because of it without a choice of the operator (design note 4.6). |
| `requires` | array of string | no | Mod ids that the layout uses. For the install prompt of a missing mod. |
| `root` | node | yes | |

### 7.2 Nodes

| Node | Fields |
|---|---|
| `row`, `column` | `type`, `children` (2 or more nodes), and the common fields |
| `stack` | `type: "stack"`, `children` (1 or more leaves), `active` (index, default 0), `collapsed` (boolean, default false), and the common fields |
| `panel` (leaf) | `type: "panel"`, `panel` (a full panel id), `props` (object, default `{}`), `id` (string, optional, unique in the file), and the common fields |
| terminal (leaf) | `core: "terminal"`, no `type`, and the common fields |

Common fields of a node that is a child: `size` (`{ "px": n }` or `{ "weight": n }`, default `{ "weight": 1 }`), `min` and `max` (pixels on the axis of the parent, optional).

Rules (a file that breaks one is not valid, except where "the app repairs" is written):
1. Exactly one terminal leaf.
2. A child of a `row` is not a `row`. A child of a `column` is not a `column`. The app repairs: it merges them (design note 5.6; P4 found that this shape is not needed, T-8 section 1).
3. A `row` or `column` with one child: the app repairs, the child takes its place. A `stack` with no child: the app removes it.
4. A `panel` leaf that is a direct child of a `row` or `column` is a stack of one tab with no tab bar.
5. A panel with `single: true` is in the file one time at most. The app repairs: it keeps the first.
6. A panel id that the app does not know is valid. Its slot shows the card "missing mod".
7. The depth is at most 8. The file has at most 64 leaves and 256 KB.
8. `collapsed: true` has an effect only for a stack that touches the left or the right edge of the window. A stack with the terminal never collapses.
9. The effective minimum of a leaf is the larger of the `min` of the file and the `min` of the panel manifest. The terminal has a minimum height of 160 (`TERMINAL_MIN`, `ui/src/lib/sizes.ts:10`) and a minimum width of 320 (new; DECISION default).
10. The app ignores a field that it does not know, and keeps it when it writes the changed copy.

The edit mode is a state of the host. It is not in the file.

### 7.3 Built-in panels

| Full id | `single` | `min` w x h |
|---|---|---|
| `builtin/office-header` | true | 200 x 72 |
| `builtin/agents` | true | 200 x 120 |
| `builtin/team-activity` | true | 200 x 96 |
| `builtin/building` | true | 200 x 200 |
| `builtin/floors` | true | 200 x 120 |
| `builtin/office-room` | true | 240 x 120 |
| `builtin/hierarchy` | true | 240 x 120 |
| `builtin/task-board` | true | 200 x 160 |

The sizes are those of the design note, section 2. The built-in layouts are `default` and `focus` (design note 4.1 and 4.4).

### 7.4 The changed copy

- A file of `<USER>/layouts/` and a built-in layout are sources. The app does not change a source.
- When the operator changes the layout `<name>`, the app writes the full tree to `<STATE>/layouts/<name>.json`. While that file exists, the app uses it and not the source.
- "Reset" deletes the changed copy.
- When a source changes on disk and a changed copy exists, the copy stays. The app sends `mods-changed` so that the UI can tell the operator.
- "Save as a new layout" writes a new source `<USER>/layouts/<new-name>.json` from the tree on the screen, and deletes the changed copy of the layout that was active.
- A changed copy that is not valid is ignored and renamed to `<name>.json.bad`. The app uses the source.
- A layout source that is not valid does not load. If it is the active layout, the app uses the built-in `default`.

FROZEN at M1: `layout: 1`, the node type names `row`, `column`, `stack`, `panel`, the leaf `{"core": "terminal"}`, the field names of 7.1 and 7.2, the built-in panel ids of 7.3.

---

## 8. Themes

### 8.1 The theme file: `themes/<name>.css`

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
- The app reads only the declarations of a `:root` rule whose property is a token of 8.3. It ignores each other rule and each other property, with no message for a property that starts with `--tower-`, and one count of "lines that the app cannot read" for the rest (design note 7.4).
- A value is refused when, compared with no case, it contains `url(`, `image-set(`, `image(`, `@import`, `expression(`, or one of the characters `\`, `{`, `}`, `;`, `<`. Reason: a value goes into the style of the host page; a CSS function name has no case, so `URL(` makes a network request too, and `}` can end the rule (gate 1 finding 8, run in Chromium). Until V1-M3 the main window has no CSP, so this filter is the only control on a shared theme file.
- The host sets each token with `element.style.setProperty(name, value)` only. It never writes theme values into CSS text.
- A value is at most 200 characters. A file is at most 256 KB.
- A theme can omit each token. The default of the token applies.
- The parser that reads the file is free, but its output goes only through the filter and `setProperty` above. NOT TRACED: the run of the filter cases in WebKitGTK.

### 8.2 How the app uses the tokens

- The host sets each token on the root element of the main window.
- The broker sends the token values to each mod frame (`init`, then `theme.changed`).
- The terminal builds its xterm theme from the `--tower-term-*` tokens (today a constant, `ui/src/lib/terminal.ts:40-62`).
- The pixel art does not follow the tokens. It sits in a scene frame (design note 7.5).
- The safe-mode bar uses fixed colours, not tokens (design note 7.6).

### 8.3 Token list

The defaults are the values of today (`ui/src/app.css:3-28`, `:184-190`, `ui/src/lib/terminal.ts:40-62`), so the theme `night` is a file with no declaration.

| Group | Tokens | Default |
|---|---|---|
| Colour | `--tower-bg`, `--tower-bg-deep`, `--tower-panel`, `--tower-panel-2`, `--tower-line` | `#101826`, `#0b111c`, `#18233a`, `#1f2d4a`, `#2b3a5c` |
| Colour | `--tower-text`, `--tower-dim`, `--tower-accent`, `--tower-accent-ink`, `--tower-danger`, `--tower-ok` | `#e6ecf8`, `#93a2c2`, `#5ee0c0`, `#06241c`, `#ff7a90`, `#6fd08c` |
| Status | `--tower-st-starting`, `-working`, `-idle`, `-question`, `-done`, `-stopped` | `#93a2c2`, `#5aa9f2`, `#6fd08c`, `#ffc56b`, `#5ee0c0`, `#6b7896` |
| Task | `--tower-tk-todo`, `-in_progress`, `-blocked`, `-review`, `-done` | `#93a2c2`, `#5aa9f2`, `#ff7a90`, `#ffc56b`, `#6fd08c` |
| Scene | `--tower-scene-bg`, `--tower-scene-frame` | `#0b111c`, `#2b3a5c` |
| Font | `--tower-font-ui`, `--tower-font-display`, `--tower-font-mono` | the stacks of `app.css:26-28` |
| Font | `--tower-font-size` | `13px` (`app.css:43`) |
| Shape | `--tower-radius`, `--tower-border-width` | `6px` (`app.css:74`), `1px` |
| Space | `--tower-space-1`, `-2`, `-3`, `-4` | `4px`, `8px`, `12px`, `16px` (new; DECISION default) |
| Terminal | `--tower-term-bg`, `--tower-term-fg`, `--tower-term-cursor`, `--tower-term-selection` | `#0b111c`, `#e6ecf8`, `#5ee0c0`, `#2b3a5c` |
| Terminal | `--tower-term-ansi-0` to `--tower-term-ansi-15` | the 16 colours of `terminal.ts:46-61`, in the xterm order black to bright white |

The task token names use the status text as it is (`in_progress`), because the code builds the name from the status.

Rules of the contract:
1. Each token has a default in the app.
2. A mod uses tokens for the standard parts. `tower.css` styles `body`, `button`, `input`, `select`, `textarea`, `code` and the scrollbar as the app does (`app.css:36-181`).
3. In one `api` major, the app only adds tokens. It does not remove a token and does not change what a token is for.
4. A theme cannot move or hide a part of the app: a token holds a colour, a font, a length.

FROZEN at M2: the token names of the table.

### 8.4 `user.css`

- An optional file `<USER>/user.css`. The app loads it last, in the main window only. It does not go to a mod frame.
- No contract: a new version of the app can break it.
- The CSP of the main window limits what it can load (spec 11.6).
- Safe mode does not load it.

---

## 9. Commands and events of the shell (new)

Status: the JSON shapes are complete (task T-40). The commands of this section are internal to the app and cheap to reverse (spec 11.11): they do not freeze. The conventions of the other `docs/ipc-*.md` files apply: Tauri commands (`invoke`), snake_case command names, JSON with camelCase field and argument names, and a failed command returns a string that a person can read. The error text starts with a fixed code and a colon (as `NO_FLOOR:` in `docs/ipc-m1.md`), so the UI can choose a screen text without a parse of the rest.

The commands are for the main window. A mod never calls them (6.4). None of them takes a floor `path`: the user folder and the state folder belong to the app, not to a floor.

Names that changed from the draft of gate 1 (camelCase, as in each other IPC file): `source_changed` is `sourceChanged`, `by_app` is `byApp`, `capabilities_changed` is `capabilitiesChanged`, `approved_capabilities` is `approvedCapabilities`, `approved_version` is `approvedVersion`, `keep_on` is `keepOn`, `new_name` is `newName`. The record file of section 3 (`mods.json`) keeps its snake_case keys: it is a file, not IPC.

### 9.1 Types

```ts
type ItemOrigin = "builtin" | "user";

interface UiState {
    layout: string;              // the active layout name. In safe mode: the stored name (the screen shows "default")
    theme: string;               // the active theme name. In safe mode: the stored name (the screen shows "night")
    safe: boolean;               // safe mode is on in this run
    modNetwork: "sealed" | "open";
    // "sealed": P1b passed for this build AND the start check of control N5 passed in this run (spec 11.6).
    // The review dialog and the Mods window then use the text set A (design note 6.3, "P1b passes").
    // "open": each other case. The UI uses the fallback set B. AGENTS.md uses the same choice (section 10).
}

interface LayoutEntry {
    name: string;                // the file name with no ".json"
    title: string;               // the field `title` of the file, else `name`
    origin: ItemOrigin;
    changed: boolean;            // a changed copy exists in <STATE>/layouts/
    sourceChanged: boolean;      // a changed copy exists AND the source changed after the copy was made (7.4)
    theme: string | null;        // the hint of the file (7.1)
    requires: string[];          // the mod ids of the file (7.1)
    valid: boolean;
    error: string | null;        // the first line of the reason when `valid` is false
    warnings: string[];          // the text of each `warning:` line that `check` gives for this file (section 11)
    path: string | null;         // the absolute path of the source file. null for a built-in layout
    errorFile: string | null;    // the absolute path of <USER>/errors/layout-<name>.error, when it exists
}

interface ThemeEntry {
    name: string;
    origin: ItemOrigin;
    valid: boolean;
    error: string | null;
    warnings: string[];          // the same rule as LayoutEntry.warnings
    path: string | null;         // null for a built-in theme
    errorFile: string | null;    // <USER>/errors/theme-<name>.error, when it exists
}

interface ModPanel {             // a panel of the manifest, with the defaults of section 2 applied
    id: string;                  // the panel id, not the full id
    title: string;
    icon: string | null;         // the relative path of the manifest. The UI gets the picture with mod_icon
    entry: string;
    min: { w: number; h: number };
    single: boolean;
    place: string;
}

type ModState = "on" | "off" | "needs_review" | "invalid";

interface ModEntry {
    id: string;                  // the folder name
    name: string;                // the manifest name; the folder name when the manifest cannot be read
    version: string | null;      // null when the manifest cannot be read
    api: number | null;
    description: string | null;
    source: string | null;       // the `source` of the manifest (section 3: the app knows no install URL)
    local: boolean;              // no `source` in the manifest
    panels: ModPanel[];          // [] when the manifest is not valid
    capabilities: string[];      // the list of the manifest on disk now. [] when it is not valid
    state: ModState;
    review: "new" | "capabilities_added" | "files_changed" | null;
    // only with state "needs_review": "new" = never approved (approvedVersion is null);
    // "capabilities_added" = the manifest asks for a capability outside approvedCapabilities;
    // "files_changed" = the files changed and keepOn is false (the same capabilities)
    approvedCapabilities: string[];   // [] when never approved
    approvedVersion: string | null;   // null when never approved. The UI shows "update" when it differs from `version`
    keepOn: boolean;             // the value of the record; for a mod with no record, the first value of section 3
    filesHash: string;           // the SHA-256 of the folder now (section 3), 64 hex digits. mod_set_enabled gets it back
    apiMismatch: boolean;        // invalid only because `api` is not 1: the UI shows card S9 with `api`
    error: string | null;        // the first line of the reason when state is "invalid"
    warnings: string[];          // the text of each `warning:` line that `check` gives for this mod (section 11)
    path: string;                // the absolute path of <USER>/mods/<id>/
    errorFile: string | null;    // <USER>/errors/mod-<id>.error, when it exists
}
```

Rule of `warnings` (Viktor and Ines, task T-52): the three lists use the validation code of `check` (section 11). Each entry is the text of one `warning:` line of `check` for that item, with no `warning: <file>: ` prefix, for example `This mod has an inline script. Agent Tower blocks inline scripts.` (the line E4 of `docs/guide/v1-texts.md`; card S3, design note 6.1). The list is empty when there is none. `error` stays the field for an item that is not valid. A layout gets the warning for a panel id of a mod that is not in `<USER>/mods/`.

### 9.2 Commands

| Command | Milestone | Arguments | Result | Notes |
|---|---|---|---|---|
| `ui_state_get` | M1 | none | `UiState` | |
| `ui_state_set` | M1 | `layout` (string, optional), `theme` (string, optional) | `UiState` | Stores the active names in the settings file. A name that is not in `layouts_list` or `themes_list`, or an item that is not valid: `NOT_FOUND:` or `NOT_VALID:`, and nothing is stored. A preview (design note 7.3) calls it only for `Keep`. In safe mode it stores the names, and the screen keeps the safe layout and theme until safe mode ends (DECISION default, T-40; open question 2) |
| `safe_mode_set` | M2 | `safe` (boolean) | `UiState` | New (T-40). `Ctrl+Shift+0` and `Leave safe mode` (design note 7.6). For this run only; it stores nothing. While `safe` is true the scheme handler refuses each mod file (403) and `user_css_get` returns null. `--safe` at the start gives `safe: true` |
| `layouts_list` | M1 | none | `LayoutEntry[]` | The built-in layouts first (`default`, `focus`), then the files of `<USER>/layouts/` in order of the name |
| `layout_get` | M1 | `name`, `source` (boolean, optional, default false) | `object` (the layout file of section 7) | The tree that applies: the changed copy, else the source. With `source: true`, always the source (safe mode uses it, and `Reset` can show it). The app applies the repairs of 7.2 (rules 2, 3 and 5) before it returns the tree. Errors: `NOT_FOUND:`, `NOT_VALID:` (with the reason) |
| `layout_save` | M1 | `name`, `layout` (object) | `LayoutEntry` | Writes the changed copy `<STATE>/layouts/<name>.json`. `layout.name` must be `name`. Refuses a tree that breaks a rule of 7.2 that the app does not repair: `NOT_VALID:`. A name with no source: `NOT_FOUND:`. In safe mode: `SAFE_MODE:` (DECISION default, T-40; open question 2) |
| `layout_reset` | M1 | `name` | `LayoutEntry` | Deletes the changed copy. With no copy it does nothing and is not an error |
| `layout_save_as` | M1 | `newName`, `layout` (object) | `UiState` | Writes `<USER>/layouts/<newName>.json` with `layout.name` set to `newName`. The UI makes `newName` from the title (design note 4.6) and puts the title in `layout.title`. Then the command deletes the changed copy of the layout that was active, and stores `newName` as the active layout (the new layout becomes active, design note 4.6). Errors: `BAD_NAME:` (not the pattern of 7.1, or `default` or `focus`), `EXISTS:` (a file or a built-in layout has the name; the UI adds the number suffix before the call, and this error is for a race), `NOT_VALID:`. The `mods-changed` item of the new file has `byApp: true` |
| `layout_delete` | M1 | `name` | `UiState` | Deletes `<USER>/layouts/<name>.json` and its changed copy. If it was the active layout, the active layout becomes `default`. Errors: `BUILTIN:`, `BAD_NAME:`, `NOT_FOUND:`. `byApp: true` |
| `themes_list` | M2 | none | `ThemeEntry[]` | The built-in themes first (`night`, `pixel`), then the files of `<USER>/themes/` in order of the name |
| `theme_get` | M2 | `name` | `string` | The text of the theme file (a built-in theme: the text of the app). The UI parses it (8.1). Errors: `NOT_FOUND:`, `TOO_LARGE:` (more than 256 KB) |
| `theme_delete` | M2 | `name` | `UiState` | Deletes `<USER>/themes/<name>.css`. If it was the active theme, the active theme becomes `night`. Errors: `BUILTIN:`, `BAD_NAME:`, `NOT_FOUND:`. `byApp: true` |
| `user_css_get` | M2 | none | `string` or null | The text of `<USER>/user.css`. Null when there is no file, and in safe mode. `TOO_LARGE:` over 256 KB (DECISION default, T-40) |
| `mods_list` | M3 (M1: `[]`) | none | `ModEntry[]` | Each folder of `<USER>/mods/`, in order of the id. A file that is not a folder is not an item (G18). The built-in panels are not items: the UI has their list (7.3) |
| `mod_icon` | M3 | `id`, `panel` (a panel id, or null for the first panel that has an icon) | `string` or null | New (T-40). A `data:` URL of the icon file (`image/svg+xml` or `image/png`), at most 256 KB. Null when there is no icon or the file is not valid. Reason: the main window cannot load a `<SCHEME>:` address (its CSP has `img-src 'self' data: blob:`, spec 11.6), and the scheme handler refuses the files of a mod that does not run, but the Mods window and the review dialog show the icon of a mod that is off. The pattern of `floor_logo` (`src-tauri/src/commands.rs:209`). The UI shows it with `<img>` only (rule K4) |
| `mod_set_enabled` | M3 | `id`, `enabled` (boolean), `capabilities` (string[]), `keepOn` (boolean), `filesHash` (string) | `ModEntry` | The approval, and the switch. With `enabled: true` the app refuses when `capabilities` is not the list of the manifest on disk now, or `filesHash` is not the hash of the folder now: `CHANGED:` (the dialog showed old files; the UI shows "The files of <name> changed. Review it again.", design note 8.3). `filesHash` is new (T-40): the capability list alone does not see a change of the files. A mod that is not valid: `NOT_VALID:`. With `enabled: false` the app ignores `capabilities` and `filesHash`. A change of `keepOn` alone is a call with the same `enabled`. In safe mode: `enabled: true` gives `SAFE_MODE:`; `enabled: false` works (T-66: a repair) |
| `mod_remove` | M3 | `id` | `string[]` | Deletes `<USER>/mods/<id>/`, the record and `<STATE>/mod-data/<id>.json`. Then it removes each leaf of the mod from each changed copy in `<STATE>/layouts/`; if the active layout has no changed copy and holds a leaf of the mod, it makes one without the leaf. The result is the names of the layouts whose changed copy it wrote, so the UI calls `layout_get` for the active one. `byApp: true`. Works in safe mode. Errors: `NOT_FOUND:` |
| `mod_storage_get` | M3 | `id`, `key` | JSON value or null | Null when the key is not there |
| `mod_storage_set` | M3 | `id`, `key`, `value` (JSON) | null | Errors: `BAD_ARGS:` (a key of more than 100 characters, or an empty key), `FULL:` (the storage of the mod would be larger than 1 MB as JSON) |
| `mod_storage_remove` | M3 | `id`, `key` | null | A key that is not there is not an error |
| `mod_storage_keys` | M3 | `id` | `string[]` | In order of the key |
| `item_open` | M1 | `kind` (`"mod"`, `"layout"`, `"theme"`, `"user_folder"`), `id` (string; ignored for `user_folder`) | null | New (T-40). Opens the folder of a mod, the file of a layout or a theme, or `<USER>`, in the file manager of the system. For `Open folder` and `Open file` (design note 6.2, 6.4, 7.2). The app builds the path from `kind` and `id`; the UI never sends a path. `NOT_FOUND:` for an item that is not there. NOT TRACED: the app has no opener today (VERIFIED: no opener plugin in `src-tauri/Cargo.toml`), so this needs one, for example `tauri-plugin-opener`. For `mod` and `user_folder` it opens the folder only, never a file of a mod; for `layout` and `theme` it opens the `.json` or `.css` file (spec 11.6, row N2; T-66) |
| `mod_source_open` | M3 | `id` | null | New (T-40). Opens the `source` URL of the manifest in the browser of the system, for the link in the detail of a mod (design note 6.2). The app reads the URL itself and opens only an `https://` URL; the UI never sends a URL. Never a navigation of the webview (spec 11.6, control N2). The opener plugin has no other use (spec 11.6, row N2) |
| `user_folder_rescan` | M1 | none | null | New (T-40). The `Reload` button of the Mods window (design note 6.2). Reads the three folders and `user.css` again, and sends one `mods-changed` event with each difference to the last known state (`byApp: false`). No event when nothing changed |

`mod_storage_*`: the broker gives the `id` of the frame that called; a mod cannot name another mod (6.4). The broker maps an error code of these commands to the codes of `TowerError`: `BAD_ARGS:` to `bad_args`, `FULL:` and each other code to `failed` (rule K7: the broker sends no command text to a frame).

If `layout_delete` deletes the active layout, the active layout becomes `default`. When a mod folder is deleted outside the app, the host removes no leaf (design note, section 13, point 6).

Error codes of this section: `NOT_FOUND:`, `NOT_VALID:`, `BAD_NAME:`, `EXISTS:`, `BUILTIN:`, `CHANGED:`, `SAFE_MODE:`, `TOO_LARGE:`, `BAD_ARGS:`, `FULL:`. The rest of the text is for a person, for example `NOT_VALID: the layout has 2 terminal leaves. It must have exactly one.`

### 9.3 Event `mods-changed`

Milestone: M1 for layouts, M2 for themes and `user.css`, M3 for mods.

```ts
interface ModsChanged { items: ModsChangedItem[] }
interface ModsChangedItem {
    kind: "mod" | "layout" | "theme" | "user_css";
    id: string;                      // the mod id, the layout or theme name, or "user.css"
    change: "added" | "changed" | "removed";
    byApp: boolean;                  // true: a command of the app made this change
    capabilitiesChanged?: boolean;   // kind "mod" only: the manifest asks for another capability list than the record
    sourceChanged?: boolean;         // kind "layout" only: a changed copy exists, so the screen keeps the copy (toast T14)
    valid: boolean;                  // false also for change "removed"
    error?: string;                  // the first line of the reason when `valid` is false and the item is there
}
```

`byApp` is true for the change that `mod_remove`, `layout_delete`, `theme_delete` or `layout_save_as` made. The UI uses it to show the correct toast: "Removed the mod" for the app (T13), "The mod was removed" for a delete from outside (T7). A change in `<STATE>` (a changed copy, a record) sends no event: the command that made it returns the new value.

The UI reads `mods_list`, `layouts_list` or `themes_list` again after an event; the event carries no full entry.

The watcher (PROBED, `.swarm/reports/T-7.md`):
- The crate `notify`, recursive, on `<USER>/mods/`, `<USER>/layouts/`, `<USER>/themes/` and `<USER>/user.css`.
- It ignores each event of the kind `Access`. Without this filter a read makes an event, and a mod that reloads makes a loop (T-7, "One important finding").
- One trailing debounce of 100 ms for each item (a mod folder, a layout file, a theme file). An editor save (temp file and rename) gives one event.
- The watcher puts the items whose debounce ends within 500 ms of each other into one `mods-changed` event. So a package that an agent copies at one time (a layout, its mods, its theme) comes as one event, and the UI can show one toast: it groups a new layout with the new mods and the theme that its `requires` and `theme` name.
- One named thread, in the pattern of `crates/core/src/app/floors_watch.rs`.
- For a changed mod, the host reloads only the frames of that mod, by a new `src` (PROBED in Chromium, T-7 check (c)).
- `user_folder_rescan` is the fallback when the watcher misses a change.

### 9.4 What the screens need, and where it comes from

| Screen (design note) | Needs | From |
|---|---|---|
| Layout menu, `changed` and `changed on disk` (4.6) | `changed`, `sourceChanged` | `layouts_list` |
| `Save as a new layout...` (4.6) | the file name from the title, the suffix `-2`, `-3` | the UI, from `layouts_list`; `layout_save_as` |
| Mods window, badges `new`, `update`, `needs review`, `error`, `local`, `auto-update` (6.2) | `approvedVersion`, `version`, `state`, `local`, `keepOn` | `mods_list` |
| Detail of a mod: icon, source link or "A local mod", `FILES`, `Open folder` (6.2) | `mod_icon`, `source`, `path`, `item_open`, `mod_source_open` | new commands of T-40 |
| `Copy error` (6.1, 6.2, E6) | `id`, `version`, `path`, `errorFile`, `error` | `mods_list`, `layouts_list`, `themes_list` |
| Card S3 line E4 (6.1) | `warnings` | the three lists |
| Card S9 "It needs API <n>." (6.1) | `apiMismatch`, `api` | `mods_list` |
| Review dialog: "Version 1.0.0 → 1.1.0", "New in this version:", "Its files changed. The permissions are the same." (6.4) | `approvedVersion`, `version`, `approvedCapabilities`, `capabilities`, `review` | `mods_list` |
| Review dialog: text set A or B (6.3) | `modNetwork` | `ui_state_get` |
| "The files of <name> changed. Review it again." (8.3) | `filesHash` | `mods_list`, `mod_set_enabled` (`CHANGED:`) |
| Layouts tab "NEEDS THESE MODS" `installed`, `off`, `missing` (6.2) | `requires`, the mods | `layouts_list`, `mods_list` |
| Themes tab: `Open file`, the line "user.css: on / no file" (7.2) | `path`, `item_open`, `user_css_get` | |
| Safe mode bar and `Leave safe mode` (7.6) | `safe`, a switch at run time | `ui_state_get`, `safe_mode_set` |
| Toasts T1 to T14 (8.2) | `kind`, `change`, `byApp`, `capabilitiesChanged`, `sourceChanged`, `valid`, `error` | `mods-changed` |
| `Reload` (6.2) | a rescan | `user_folder_rescan` |
| "Installed <date>" | not in the design: the app does not show an install time, because the record has none (design note 6.2) | none |

### 9.5 What M1.1 built (T-114)

VERIFIED by the test `the_layout_commands_work_through_the_ipc_with_the_contract_names` (`src-tauri/tests/ipc.rs`) and by `ui/src/lib/mock-layouts.test.ts`.

- The commands `ui_state_get`, `ui_state_set`, `layouts_list`, `layout_get`, `layout_save`, `layout_reset`, `layout_save_as`, `layout_delete`, and the event `mods-changed` with the kind `layout`. The shell code is `src-tauri/src/mods.rs`. The logic is `crates/core/src/layouts.rs` and `crates/core/src/app/ui_layouts.rs`. The mock is `ui/src/lib/mock-layouts.ts`.
- The active names are in the table `[ui]` (`layout`, `theme`) of the app config file `<STATE>/programs.toml` (the settings file that exists). An agent cannot change them.
- The built-in layouts are the files `ui/src/lib/layouts/default.json` and `focus.json`. The Rust side includes them (`include_str!`), and the mock imports them, so both start from the same trees.
- `<USER>` is `$HOME/.config/agent-tower/`. With no `HOME`, the app uses `<STATE>/user/`, never a relative path (DECISION default, T-114).
- `ui_state_get`: a stored layout that is gone or not valid gives `default` (7.4). A stored theme that is not a built-in theme gives `night`.
- In M1, `safe` is always `false` (safe mode is M2), `modNetwork` is always `"open"` (the check N5 is M3), and `ui_state_set` knows only the built-in themes `night` and `pixel` (the theme files are M2).
- `mods-changed` in M1.1 comes only from `layout_save_as` (`added`) and `layout_delete` (`removed`), with `byApp: true`. The watcher of `<USER>/layouts/` is M1.2 (9.6).
- The check of a tree in M1.1: `layout: 1`, `name` equal to the file name, the types of `title`, `theme` and `requires`, the node types, the children of a stack are leaves, exactly one terminal, the depth (8), the leaves (64), the size of a file (256 KB). M1.2 adds the repairs of 7.2 (rules 2, 3 and 5), the `min` rules, `warnings` and the files of `<USER>/errors/`.
- Not in M1.1: `user_folder_rescan` and `item_open` (M1 rows of 9.2). M1.2 built them (9.6).
- The test frame of the proofs L-6 and L-7: the dev server serves `ui/e2e/test-frame.html` at `/__test/frame.html` (the Vite plugin `tower-test-frame` in `ui/vite.config.js`, `apply: "serve"`). The built app does not have it. The frame posts `{source: "tower-test-frame", kind: "load", token}` at each load, `kind: "pointer"` at each `pointerdown` and `pointerup`, and answers `{source: "tower-test-host", kind: "ping"}` with `kind: "pong"`, `ticks`, `counts` and `input`.

### 9.6 What M1.2 built (T-115)

VERIFIED by `crates/core/tests/app_user_folder.rs`, the unit tests of `crates/core/src/layouts.rs`, `layouts/repair.rs` and `app/user_watch.rs`, and the test `item_open_and_user_folder_rescan_work_through_the_ipc` (`src-tauri/tests/ipc.rs`).

- The check is all of 7.1 and 7.2 that a file can break. M1.2 adds the shape of `size` (`{"px": n}` or `{"weight": n}`, n above 0), `min` and `max` (pixels, 0 or more), `active` (an index), `collapsed` (a boolean), a `panel` id that is not empty, and a `core` leaf that is not `terminal`.
- `layout_get` gives the tree after the repairs of 7.2 rules 2, 3 and 5. The code is `crates/core/src/layouts/repair.rs`, with the same rules as `normalize` in `ui/src/lib/layout-tree.ts`. Rule 5 keeps the first panel in the order of the tree. Rules 4, 8 and 9 are rules of the layout host (`ui/src/lib/layout-size.ts`).
- `warnings` of a layout: one line for each mod that a panel id names and that is not a folder of `<USER>/mods/`. The text is `The panel "<id>" needs the mod "<mod-id>". It is not in <USER>/mods.` (DECISION default, T-115: `docs/guide/v1-texts.md` has no text for it).
- The start (`Tower::user_folder_start`, called by the shell in `setup`):
    - it makes `<USER>/layouts/` and `<USER>/errors/`;
    - it writes `<USER>/builtin/layouts/default.json`, `focus.json` and `builtin/panels.json` (the table of 7.3: `[{"id", "single", "min": {"w", "h"}}]`) with the mode 0444. M2 adds `builtin/themes/`;
    - it makes the error files agree with the files of `<USER>/layouts/`;
    - it starts the watcher.
- `<USER>/errors/layout-<name>.error` has the full reason and a line end. The app writes it at the start and after each change that the watcher or `user_folder_rescan` sees. It deletes it when the file is valid again or gone.
- The watcher of `<USER>/layouts/` (`crates/core/src/app/user_watch.rs`):
    - the item of a file is the text before `.json`, with no dot at the start. So `.mine.json.tmp`, `mine.json.part` and `mine.json` are the item `mine`, and the temp file and the rename of one save give one change;
    - a change is `added`, `changed` or `removed`, by the file before and after. `sourceChanged: true` is in the item when a changed copy exists;
    - a change that `layout_save_as` or `layout_delete` made gives no second item: the command leaves the fingerprint of the file, and the watcher skips the item when it finds the same fingerprint.
- `item_open` builds the path from `kind` and `id` only:
    - `mod`: the folder `<USER>/mods/<id>/`. The id has the pattern of contract 2;
    - `layout`: `<USER>/layouts/<id>.json`, or `<USER>/builtin/layouts/<id>.json` for a built-in layout;
    - `theme`: `<USER>/themes/<id>.css`, or `builtin/themes/` for a built-in theme (there from M2);
    - `user_folder`: `<USER>`.

  An id that is not a name gives `BAD_NAME:`, so `..` and `/` cannot reach another place. An unknown kind gives `BAD_ARGS:`, and a path that is not there gives `NOT_FOUND:`. The opener is `xdg-open` with no input and no output (DECISION default, T-115: no opener plugin; the app runs on Linux). `mod_source_open` (M3) does not use it.
- `user_folder_rescan` compares the fingerprints of the files with the last known state. It sends one `mods-changed` event with each difference (`byApp: false`), and no event when nothing changed.

---

## 10. `AGENTS.md` (outline)

The app writes `<USER>/AGENTS.md` at each start. The final wording is in `docs/guide/agents-md.md` (T-44). The content:

1. **What this folder is.** `<NAME>` reads its mods, layouts and themes from this folder. The files that the app writes (section 1). Do not edit them. Do not write in `<STATE>`.
2. **The rules for an agent.**
    - Read the recipe and each file of a package before you write.
    - Never overwrite a file that exists, unless the person said so.
    - Before you add a mod, tell the person each capability that its manifest asks for, in plain words.
    - A mod runs only after the person approved it in the app. You cannot approve it.
3. **Add a mod.** Get the files (`git clone --depth 1`, then the folder of the URL). Copy the mod folder to `mods/<id>/`. Run `<BIN> check mods/<id>`. Tell the person to open "Mods" in the app and review it.
4. **Add a layout or a theme.** Copy `layouts/<name>.json` or `themes/<name>.css`. A package can hold a layout, its mods and a theme: add each part. Run `<BIN> check` on each part. Tell the person the name to choose in the app.
5. **Update.** Copy the new files over the old ones (the person asked for it). Run `check`. A new capability needs a new review.
6. **Remove.** The person uses "Remove" in the app. Or delete `mods/<id>/` and say which layouts name it.
7. **Write a mod.** The manifest (section 2). What a mod file can contain (2.1). The SDK (`tower.d.ts`). The tokens (`tokens.css`). One full small example (a manifest, an `index.html`, a `main.js` that lists the tasks). ES modules only. Note: `min` is `{ "w", "h" }` in a manifest, and one number (pixels on the axis of the parent) in a layout. Hot reload: save a file and the panel reloads. A broken mod: read `errors/mod-<id>.error`.
8. **Write a layout.** The format (section 7), the built-in panel ids, `builtin/layouts/default.json` as the example.
9. **Write a theme.** The format (8.1), the token list.

Rules for the written file (task T-51):
- The app replaces each placeholder that the text uses: `<NAME>`, `<BIN>`, `<USER>`, `<STATE>` (and `<SCHEME>` if the text uses it), with the values of spec 11.1. `<USER>` and `<STATE>` become absolute paths, with no `~`, so an agent needs no shell to expand them. No placeholder is left in the file (test S-15).
- The file is one text for each build, made from the source `docs/guide/agents-md.md`. Two parts of it depend on the build:
    - the capability table (section 7.3 of the text) lists only the names that the build knows (section 2): an M3 build lists `floor:read` only;
    - the words for `floor:read` are the set that the P1b result selects (spec 11.6): set A only when P1b passed for this build AND the start check of control N5 passed in this run (spec 11.6), else set B. The P1b result is a constant of the build, set when V1-M3 ships; the N5 check is made at each start. The review dialog uses the same choice.
- The app writes the file at each start (section 1), so a new build gives a new text.

The prompt that a person gives an agent (spec 11.1 holds the text):

```
Read ~/.config/agent-tower/AGENTS.md, then add this mod: <url>
```

---

## 11. The `check` sub-command and the start options

`<BIN> check <path>`

- `<path>` is a mod folder, a layout file or a theme file. It can be outside `<USER>`.
- It opens no window. It runs before the single-instance lock (`src-tauri/src/lib.rs:166`), so it works while the app runs. Today the binary reads no argument (`src-tauri/src/main.rs:4-6`).
- It runs the same validation code as the app.
- A mod: the manifest (section 2 and 2.2), each `entry` and `icon` file exists and is in the folder, the size limits. Warnings (the CSP will block these at run time; G3, DECISION default, T-40): an inline `<script>` in an entry file, and a `<script src>` or `<link href>` in an entry file with an address that is not a relative path of the mod folder or `/@tower/v1/` (a CDN). `check` does not look for the other items of 2.1 (`eval`, storage, dialogs, navigation): they fail at run time, and the error shows in card S3 or S4.
- A layout: section 7.2. A panel id of a mod that is not in `<USER>/mods/` gives a warning, not an error.
- A theme: section 8.1.
- Output: one line `error: <file>: <text>` or `warning: <file>: <text>` for each finding, then `check passed` or `check failed`.
- Exit status: 0 = passed (warnings are possible), 1 = failed, 2 = bad usage or the path is not there.

`<BIN> --safe` starts the app in safe mode (design note 7.6): the built-in layout `default` with no changed copy, the theme `night`, no `user.css`, no third-party mod. Safe mode itself deletes and changes nothing; "Remove" in safe mode works as usual. The key `Ctrl+Shift+0` enters the same mode in a running app.

FROZEN at M3: `check`, its exit status values, the lines `check passed` and `check failed`. FROZEN at M2: `--safe`.
