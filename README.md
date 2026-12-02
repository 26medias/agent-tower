<p align="center">
  <img src="docs/images/banner.png" alt="Agent Tower banner: a pixel-art office tower" width="100%">
</p>

<h1 align="center">Agent Tower</h1>

<p align="center">
  <b>Run a team of AI coding agents on one project, as a small company.</b><br>
  Each employee is a real Claude Code, Codex or OpenCode session in its own terminal.<br>
  They share a task board, send each other messages, and work in their own git worktrees.
</p>

<p align="center">
  <img alt="Linux" src="https://img.shields.io/badge/platform-Linux-informational">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24c8db">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-b7410e">
  <img alt="SvelteKit" src="https://img.shields.io/badge/UI-SvelteKit-ff3e00">
  <img alt="Version 0.1.51" src="https://img.shields.io/badge/version-0.1.51-lightgrey">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-green"></a>
</p>

> **Agent Tower is for complex workflows that need focused specialist agents.** You give each agent
> one role (planner, backend engineer, designer, tester...), and you choose its CLI and its model.
> The CLIs of several labs work side by side in a single project and on a single task:
> **Claude Code** (Anthropic), **Codex** (OpenAI) and **OpenCode** (other providers, for example
> the Z.AI Coding Plan).

<p align="center">
  <img src="docs/images/main-window.png" alt="The main window: the floor and its agents on the left, the pixel office in the middle, the terminal tabs of the live sessions (Claude, Codex and OpenCode) under it, and the task board on the right" width="100%">
</p>
<p align="center"><sub>A demo floor: six agents on three CLIs. The CEO (Claude) gave the plan to the Project
Manager (Claude), who made the tasks. The Backend Engineer (Codex, open tab) works on its task. The QA
Engineer (Codex) waits for an answer from you. The terminal text is a scripted demo, not a real model.</sub></p>

---

## What it is, and who it is for

You already run several agent sessions on one project. One agent writes the plan, another builds it,
a third one tests it. You sit in the middle: you copy a prompt to one agent, copy the result back to
another, and tell the first agent that the work is done.

Agent Tower does that relay for you. You open a project folder, and it becomes a **floor**: a small
company of agents with a CEO, a Project Manager and the specialists that you need. The agents give
each other tasks on a shared board, send each other messages, and ask you when they need a decision.
You talk to the CEO, and you can type in any terminal at any time.

It is for developers who already use [Claude Code](https://docs.anthropic.com/en/docs/claude-code),
the [Codex CLI](https://github.com/openai/codex) or [OpenCode](https://opencode.ai) on a real project,
and who want several focused agents to work on it at the same time.

> **Status:** early, Linux only, version 0.1.51. The app drives the real CLIs with your own logins, so
> each employee uses the limits of your own subscription.

## Agent Tower and a local agent swarm

A local agent swarm is a group of agents that one CLI session or one script starts on the same
machine: for example the subagents of one session, an agent team inside one CLI, or a script that
runs many workers in parallel. Both run several agents on one project, but they fit different work.

| | A local agent swarm | Agent Tower |
|---|---|---|
| **Who sees the work** | Usually the main session. The workers run out of sight, and you see what they return. | Each employee is a terminal session that you can watch and type into at any time. |
| **Roles** | Workers are usually short-lived: they start for one job and end with it. | Employees stay: a role text, a manager, and a CLI conversation that you can resume after a restart. |
| **CLIs and models** | Usually one CLI, so the models of one lab. | Claude Code, Codex and OpenCode in the same team, and on the same task. |
| **Hand-over of work** | The main session gives a job and reads the result. | A task board, a branch and a worktree for each task, a report file, then review and merge. |
| **Questions for you** | In the main session, one at a time. | One queue for the whole floor, with answers to pick from, in the app bar. |
| **Permissions** | Usually the settings of the main session. | A permission policy for each employee. |
| **Cost** | Lower: small workers with a small context, and no setup. | Higher: each employee is a full CLI session, and a floor needs a team. |

**Use a local swarm when:**

- the task is small, or it is a simple fan-out of the same job (read many files, try several fixes);
- you want the lowest token cost and no setup;
- one CLI and the models of one lab are enough;
- you do not need to see or steer each worker.

**Use Agent Tower when:**

- the work is long and has several parts that need different specialists;
- you want the models of several labs on one project or one task, for example a Claude planner and a
  Codex engineer;
- you want to see each agent, type into its session, and stop or resume it;
- you want each change on its own branch, with a report, a review and a merge;
- you want the questions of all the agents in one place, and a permission policy for each agent.

## Goals

- **Focused specialists.** Each agent has one role, one role text and a small context. A specialist
  with a narrow job makes fewer mistakes than one agent that does everything.
- **The right model for each job.** Mix the CLIs and models of several labs in one team. For example,
  a Claude model plans, a Codex model writes the server code, and a GLM model on OpenCode does the
  styling.
- **No copy-paste relay.** The agents hand work to each other through tasks, messages and reports.
- **You stay in control.** Each agent works inside its permission policy. Risky actions still ask
  you, and the app never pushes, never forces a merge and never runs a hard reset.
- **Work that does not collide.** Each task gets its own git branch and worktree.
- **You can see the work.** A live status for each agent, a task board, an org chart and a pixel office.

## Features

Everything in this list is in the app on `main` today. Planned work is in
[State of the project](#state-of-the-project).

### A company for each project

- **Floors.** Each project folder is one floor. The building column lists your floors. Floors are
  isolated: no employee, task, message or report crosses from one floor to another.
- **A setup agent proposes your team.** For a new folder, a Claude, Codex or OpenCode agent reads
  your project (`CLAUDE.md`, `AGENTS.md`, the README, the specs) and proposes a team: for each
  employee a name, a role, a manager, a CLI, a permission policy and a role text (and a model and an
  effort, if you ask for them). Its instructions tell it to write the files only after you agree.
- **A hierarchy.** A CEO and a Project Manager on each floor, plus any roles that you want. The CEO
  and the Project Manager can start the session of any employee; another manager can start the
  employees under it. You can add, change or remove employees at any time.
- **The Floor Manager.** A separate agent that changes the look of the floor (name, description,
  logo) and the team, when you ask it. Some team changes are proposals that you accept in the app.
  It cannot read or change the project files. You pick its CLI the first time (`Ctrl+Shift+M`, after
  the setup of the floor).
- **The Efficiency Officer.** A staff agent in each new floor. The app gives it a check task when a
  task is stuck, when a message waits too long for an idle agent, when a task goes back from review
  again and again, or when two agents loop. There is a daily limit on these checks, and you can change
  each number in `.swarm/floor.toml`.

<p align="center">
  <img src="docs/images/floor-manager.png" alt="The dialog 'Which CLI runs the Floor Manager?' with one line for Claude, Codex and OpenCode that says what each one can read" width="480">
</p>

### Several CLIs, one team

- **Claude Code, Codex and OpenCode.** Each employee is the real `claude`, `codex` or `opencode`
  program in a pseudo-terminal, shown with xterm.js. Each employee has its own CLI and model (and a
  reasoning effort for Claude and Codex). The terminal tab shows the CLI and the model of each
  session.
- **Type in any tab at any time.** A message of another agent waits while you have a draft in the
  input box.
- **Live status from hooks.** Each session shows its status: *starting*, *working*, *idle*,
  *question*, *done* or *stopped*. The status comes from the hook events of the CLI, not from screen scraping.

### Tasks, worktrees and reports

- **Task board.** The tasks of the floor in groups: In progress, Review, Blocked, To do, Done. Open
  a task to read its description, its branch, its events and its report, and to see its diff.
- **One git worktree for each task.** When a task goes to an employee with the policy "Edits in its
  task folder", and the floor is a git repository with a commit, the app makes a branch
  `task/T-<id>-<slug>` and a worktree in `.swarm/worktrees/`. Several engineers can work on the same
  repository at the same time.
- **The app commits, a manager or you merge.** When the engineer sets the task to *review*, the app
  commits the worktree. The Project Manager, the CEO or you merge it with `git merge --no-ff`. The app
  never pushes, never forces a merge and never runs a hard reset.
- **Reports, not transcripts.** Each employee writes a short report file for each task in
  `.swarm/reports/`. Managers read the report and the diff, not the whole conversation.
- **Hierarchy view.** The org chart of the floor, with the live status of each employee.

<table>
  <tr>
    <td width="62%"><img src="docs/images/org-chart.png" alt="The Hierarchy view: the org chart of the demo floor, with a status on each card"></td>
    <td width="38%"><img src="docs/images/task-board.png" alt="The task board in groups, and the detail of a done task with its branch and its events"></td>
  </tr>
  <tr>
    <td align="center"><sub>The Hierarchy view</sub></td>
    <td align="center"><sub>The task board, and the detail of a merged task</sub></td>
  </tr>
</table>

### Agents that talk to each other

- **The app is an MCP server.** Each session gets the `tower` tools: tasks (`task_create`,
  `task_assign`, `task_update`, `task_get`, `task_list`, `task_comment`, `task_diff`, `task_merge`),
  people (`org_chart`, `employee_start`), messages (`send`, `inbox`, `wait`), questions
  (`ask_operator`, `withdraw_question`) and the look of the floor (`floor_look`, `floor_look_set`,
  `floor_logo_set`).
- **Safe delivery.** A message reaches an idle agent at once. A working Claude gets it at its next
  tool call, through a hook. A working Codex gets it at the end of its turn, and a working OpenCode
  when its turn ends. A message is never typed into a permission prompt or a dialog, and never while
  you have a draft in the input box.
- **Loops are visible.** The app delivers every message. When two agents send each other more than
  8 messages in 5 minutes (or 30 in an hour), the app tells you and gives the Efficiency Officer a
  check task.

### Questions for you

- **One queue of questions.** An agent that needs you calls `ask_operator` with a subject, the facts
  and up to six answers to pick from. The app bar shows the questions, and `Ctrl+Shift+Q` opens them.
- **Answer, close or talk.** Pick an answer, type your own, or close the question. "Talk about it"
  tells the agent that you want to discuss the question, and opens its terminal.
- **You see who waits.** The agent has a mark in the list of agents, its terminal tab and the org
  chart. A desktop notification shows when the window is not in focus (you can turn it off in
  Settings).

<p align="center">
  <img src="docs/images/question-dialog.png" alt="The dialog 'Questions for you': a question of the QA Engineer with its context, three answers to pick from and a text box" width="780">
</p>

### Your own layout

- **Panels that you can move.** The window is made of panels: the floor, the agents, the team
  activity, the building, the list of floors, the office, the hierarchy, the tasks and the terminal.
- **Edit mode** (`Ctrl+Shift+L`). Drag a panel by its header to a new place, remove it, or add it
  back with "+ Add panel". Undo, Cancel and Done. The terminal cannot be removed, and its sessions
  stay alive.
- **The Layout menu.** Switch between layouts (`Default`, `Focus` and your own), save the current
  one as a new layout, or reset a layout that you changed. Your layouts are JSON files in
  `~/.config/agent-tower/layouts/`.

<p align="center">
  <img src="docs/images/layout-edit.png" alt="The edit mode of the layout: each panel has a header, and a dragged panel shows where it will go" width="100%">
</p>

### You stay in control

- **A permission policy for each employee:** *Read only*, *Edits in its task folder* (a git
  worktree), or *Asks before each action* (Claude and OpenCode only). An action outside the policy
  asks you in the terminal tab. With the setting "Start Claude employees in auto mode" (on by
  default), Claude decides by itself if a command is safe, and asks you only when it is not sure.
- **Commands with no question.** List the commands that the Claude employees of a floor may run with
  no prompt, for example `Bash(cargo test:*)`. The list is in the app config, out of reach of the
  agents of the project.
- **Codex sandbox.** When `bwrap` works on your machine, Codex employees run inside a sandbox that
  enforces their policy. Without a working `bwrap`, the default setting gives Codex employees full
  access, and only their instructions limit them. Settings shows what is in effect now.
- **Resume the team.** After a restart, the button "Resume the last team" brings back the employees
  that were live, with their CLI conversations.
- **Open work does not wait.** An employee with open work and no live session starts by itself, and
  a toast tells you. Each start costs tokens. To turn this off for a floor, put `auto_start = false`
  at the top of `.swarm/floor.toml`.

## How it works

```mermaid
flowchart LR
    You([You]) -- request --> CEO
    You -. answers .-> Q[Question queue]
    subgraph Floor["Floor = one project folder"]
        CEO --> PM[Project Manager]
        PM -- task_assign --> E1["Engineer<br>(Codex)"]
        PM -- task_assign --> E2["Engineer<br>(Claude)"]
        PM -- task_assign --> E3["Designer<br>(OpenCode)"]
    end
    subgraph App["The app"]
        MCP[MCP server<br>tasks, people, messages, questions]
        Hooks[Hook receiver<br>live status, delivery]
        DB[(SQLite<br>.swarm/state/floor.db)]
        Git[git<br>branches, worktrees, merges]
    end
    CEO & PM & E1 & E2 & E3 -. MCP tools .-> MCP
    CEO & PM & E1 & E2 & E3 -. hook events .-> Hooks
    MCP --> DB
    MCP --> Git
    MCP --> Q
```

1. **Sessions.** Each employee is one `claude`, `codex` or `opencode` process in a pseudo-terminal.
   The app starts it with the role text, the MCP configuration and the hooks. The session gets the
   environment of your login shell, so your tools work as in a terminal. The app removes API key
   variables such as `ANTHROPIC_API_KEY` and `OPENAI_API_KEY`, so each CLI uses your normal login.
2. **Hooks.** A small program, `tower-hook`, sends each hook event of the CLI to the app on a local
   socket. For OpenCode, a plugin of the app does the same. A state machine for each session turns
   the events into the status that you see.
3. **MCP server.** The app serves its tools on a local HTTP endpoint. Each session has its own
   token, so an agent cannot act as another employee or reach another floor.
4. **Tasks and worktrees.** The tasks, the messages, the questions and the session IDs are in
   SQLite, one file for each floor. Each task gets a branch and a worktree. The app runs each git
   command itself, with a fixed list of arguments.
5. **The flow.** You talk to the CEO. The CEO gives a goal to the Project Manager. The Project
   Manager makes tasks and gives them to the specialists. Each specialist works in its worktree,
   writes a report and sets the task to *review*. The Project Manager reads the report and the diff,
   and merges.

All the data of a floor is in the project folder:

```
<project>/.swarm/
    floor.toml      the floor name, description and defaults (you can commit it)
    employees/      one Markdown file for each employee: settings and role text (you can commit it)
    assets/         the logo (you can commit it)
    reports/        one report file for each task (ignored by git)
    state/          floor.db and the terminal logs (local only, ignored by git)
    worktrees/      one git worktree for each task (ignored by git)
```

Commit `floor.toml`, `employees/` and `assets/`, and a second machine opens the same company.

## Requirements

- **Linux.** It is developed on Ubuntu 24.04. Windows and macOS are not supported now.
- **At least one CLI, installed and logged in:** Claude Code (`claude`), Codex CLI (`codex`) or
  OpenCode (`opencode`). The probes of this version used Claude Code 2.1.330 to 2.1.332, codex-cli
  0.171.0 and OpenCode 1.19.6. The app finds the programs through your login shell, `~/.local/bin`,
  nvm and other usual folders. You can set a path in Settings, section "Programs".
- **git.** A floor that is a git repository with a commit gets worktrees and merges. Without git,
  all employees work in the project folder.
- **To build it:** a recent stable Rust (edition 2024; developed with Rust 1.99), Node.js and pnpm
  (developed with Node.js 24 and pnpm 10), and the
  [Tauri 2 system packages for Linux](https://v2.tauri.app/start/prerequisites/#linux)
  (WebKitGTK 4.1 and others).
- **Optional, the sandbox:** `bwrap` that can use unprivileged user namespaces. The Codex sandbox and
  the Floor Manager on Codex or OpenCode need it. Ubuntu 24.04 blocks these namespaces by default,
  so you need an AppArmor profile for `/usr/bin/bwrap` (one `sudo` step).
- **Optional, a generated logo:** an OpenAI API key. Without one, set the logo from a picture in
  your project (PNG, JPEG or WebP).

## Install

The install is for your user only. It needs no root access.

```sh
git clone https://github.com/26medias/agent-tower.git agent-tower
cd agent-tower
pnpm run setup         # install the packages of the UI
pnpm run install-app   # build a release and install it
```

`pnpm run install-app` builds a release and puts:

| What | Where |
|---|---|
| The program, with `tower-hook` next to it | `~/.local/opt/agent-tower/` |
| The command `agent-tower` | `~/.local/bin/agent-tower` |
| The menu entry "Agent Tower" | `~/.local/share/applications/agent-tower.desktop` |
| The icons | `~/.local/share/icons/hicolor/<size>/apps/agent-tower.png` |

Start it from the app menu, or with `agent-tower` if `~/.local/bin` is in your `PATH`.

- **Update:** pull, then run `pnpm run install-app` again. A running copy keeps its old file until
  you restart it.
- **Remove:** `scripts/install.sh remove`. Your settings and your floors stay: they are in
  `~/.config` and in each project folder.

## Build and run from source

```sh
pnpm run setup    # one time: install the packages of the UI
pnpm run start    # build a debug version and start it
```

- `pnpm run build` builds the UI and a debug version of the app, and does not start it.
- `pnpm run desktop-entry` adds a menu entry that starts the debug build
  (`scripts/desktop-entry.sh remove` removes it).
- Only one copy of the app runs for each config folder. If the installed copy is open, a second copy
  shows a desktop notification and stops. Close the other copy first.

Tests:

```sh
cargo test --workspace   # the Rust core, the hook program and the app shell
pnpm --dir ui test       # the UI logic (Vitest)
pnpm --dir ui check      # the Svelte and TypeScript check
```

## Your first floor

1. Start the app. In "Open a project folder", type the path of your project or press "Browse...",
   then "Open". If the folder has no floor yet, the app offers to create one.
2. If the folder has no `.swarm/` folder, run the setup agent with Claude, Codex or OpenCode. Tell it
   about your project, change the proposed team until you like it, and let it write the files.
3. Start the CEO and tell it what you want, in its terminal tab.
4. Watch the office and the board. The Project Manager makes tasks, the specialists pick them up,
   and the board moves. Answer the questions when the app bar shows them.
5. Read the reports, and merge the tasks that are in *review*, or let the Project Manager do it.

## State of the project

**Built** (on `main`):

- **V0:** floors, the setup agent, real CLI sessions with live status, the task board with git
  worktrees and merges, the MCP tools, messages, reports, permission policies, the Codex sandbox,
  the team resume and the start of open work.
- **V1, the work model (W1):** the question queue and its dialog, messages to a working agent, the
  CLI and the model in sight, the account tools setting of each employee, the Floor Manager and the
  Efficiency Officer.
- **V1, layouts (M1, steps 1 to 6):** the panels, the layout files and their watcher, the edit mode,
  and the Layout menu.

**Next** (see [`docs/plan-v1.md`](docs/plan-v1.md) for the order and the details). All of these are
**planned, not built**:

- **The rest of M1:** a Mods window with the list of panels and layouts, and its checks.
- **Projects inside a floor (W2):** several projects in one floor, each with its own branch, team
  and tasks.
- **Themes and safe mode (M2):** colour themes, a `user.css` file, and a safe mode that starts with
  no theme and the default layout.
- **Third-party mods (M3):** panels from other people, in a sandboxed frame, that can read the floor.
- **Mods that act (M4):** mods that can make tasks or start sessions, with a second security control.

## Good to know

- **Tokens.** Each employee is a full CLI session. A team of five costs much more than one agent.
  An employee costs nothing until its session starts.
- **Codex hook trust.** The first time Codex runs the hooks of a new build path, it shows "Hooks need
  review". Trust them once in the terminal tab. The app never answers that dialog for you.
- **Vendor terms.** The app drives the CLIs with your own subscriptions. Check the terms of each
  vendor for your use.
- **The screenshots** come from a release build of this version, with a demo floor and a scripted
  demo CLI in place of the real programs, so no model ran and no private data shows.

## Built with

[Tauri 2](https://v2.tauri.app/) and Rust for the core (PTYs with `portable-pty`, SQLite with
`rusqlite`, a small HTTP MCP server), [SvelteKit](https://svelte.dev/) and
[xterm.js](https://xtermjs.org/) for the UI.

| Folder | What is in it |
|---|---|
| `crates/core/` | The core: sessions, CLI adapters, status, message bus, tasks, git, MCP server, layouts |
| `crates/hook/` | `tower-hook`, the program that the CLI hooks run |
| `crates/fakecli/` | A fake CLI for the tests: it runs no model |
| `src-tauri/` | The desktop shell |
| `ui/` | The SvelteKit front end |
| `docs/` | The specification, the plans and the IPC contracts |
| `probes/` | Scripts that check the behaviour of the CLIs after an update |

## License

MIT. See [LICENSE](LICENSE).
