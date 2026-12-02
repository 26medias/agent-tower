# Plan for V1.0 — layout, themes, mods, and the work model

Spec: `docs/spec.md` section 11, `docs/ipc-mods.md`, `docs/design/v1-layout-mods-theme.md` ("the note"). Gate 1 passed: `.swarm/reports/T-24.md`.
Date: 2026-12-01. Status: accepted. The build starts (order of the operator, 2026-12-01: "Finish the specs, plan then start building."). Record: first text `.swarm/reports/T-41.md`, technical order `.swarm/reports/T-42.md`, the close for a team of one engineer `.swarm/reports/T-93.md`.

The team: `senior-engineer` builds each step (code and documents). Maya (pm) reviews each task and each milestone (the report and the diff). The operator does the acceptance in the real app.

**The next task to build is W1.1** (section 8.1). The tasks of section 8.1 run one after the other, in their order.

A change of the technical order of 2026-11-25 is marked **(order)** in the column "Depends on". The reason is in `.swarm/reports/T-42.md`.

## 1. Result of V1

The operator opens the app and sees the new default layout. The operator moves, adds and removes panels, saves layouts and switches them, with the sessions alive. The operator applies a theme, and writes or installs a theme or a mod with the help of an agent. A third-party mod reads the floor in a sandboxed frame. A mod that acts (makes tasks, starts sessions) is the last milestone and needs a second security control (probe P7).

The work model (projects in a floor, delivery during a turn, the new roles) is planned in section 8, as V1-W1 and V1-W2. Its spec and its note are on `main`; the operator decided G7 to G13 on 2026-11-25.

## 1a. The order of V1 (decision of Ada, 2026-11-25)

The operator: "Up to the team and Hermione." Ada decided from Hermione's check (`.swarm/reports/T-43.md`):

1. Finish the V0 repairs now (T-26: T-28, T-29, T-30, T-38; and T-34).
2. First V1 milestone: the work model **Part A + Part C** (section 8).
3. Then **Part B** (projects in a floor, the migration). The migration runs when no task worktree is open; the pm checks this at the start of Part B. **V1-M1 is the first new project.**
4. If the Part B gate is late when A + C are done: start V1-M1, and do Part B after V1-M1 or V1-M2. The rule for this case is "M1 before Part B" below.
5. **Never start V1-M3 before the work model is on `main`.** The work model renames an SDK name that freezes at M3: the type `OperatorRequest` of `tower.attention.requests()` (`floor:read`, M3) becomes `OperatorQuestion` (`docs/ipc-mods.md:229`, `:263`, `:314`). `tower.attention.clearRequest` becomes `closeQuestion`; it needs `attention:write`, an M4 capability (`:165`, `:288`, `:324`), so it freezes only at M4.

Technical points of the tech lead on this order (the reworked spec of T-31, `docs/spec-projects-delivery.md`):
- **The task worktree choice is now in Part B.** After the operator decisions of the T-37 gate (G2: a worktree for each project), the choice of a task worktree is step B.7 of Part B (`project` or `own`), not Part C. So it ships with Part B. Before Part B, tasks keep the worktree rule of today.
- **Part A needs probe P8 first** (the paste during a turn, for each CLI). A CLI that fails P8 keeps the delivery at the end of the turn. The rule "no limit holds a message" of Part A is already built in V0 (T-28, option (a)).
- **Part C before Part B is possible.** The question queue (C.3) and the CLI and model columns (C.4) go into `.swarm/state/floor.db`, and the migration of Part B moves that file whole into the project `main`. The Floor Manager tools take a project (C.2); before Part B there is one project, so the argument has one value.
- **The migration does not need "no task worktree open".** Step 7 of B.10 keeps each open task worktree and changes its merge target to `project/main`. The condition is still the simple and safe choice.

**The rule "M1 before Part B" (tech lead).** All steps of V1-M1 can run before Part B. No step waits. Reason: the layouts are global (V8), so the layout files, the watcher and the tree (M1.1, M1.2, M1.3) have no project in them. Only M1.4 touches what Part B changes: the key of the open floor in the UI store, and the app bar, where the project tabs go (the note of T-32). Two rules keep the second change of M1.4 to one place:
- **R1.** A panel reads "the open floor" only through store values and one store accessor for the open place (for example `store.isOpen(path)`). No component compares with `store.openPath` itself. Today 10 components do it, in 15 places (VERIFIED: `grep -n openPath ui/src/lib/components/*.svelte` at `1846934`: `BuildingColumn.svelte:151`, `:158`, `Building.svelte:51`, `:56`, `HierarchyChart.svelte:25`, `OfficeRoom.svelte:114`, `TaskBoard.svelte:123`, `:142`, `TaskDetail.svelte:22`, `:117`, `TaskReader.svelte:10`, `:17`, `TeamActivity.svelte:12`, `TerminalArea.svelte:13`, `TopStrip.svelte:42`). M1.4 moves them to the accessor. Part B then changes the accessor to (floor, project), in the store only.
- **R2.** The app bar of M1.4 has an empty place for the project tabs, next to the floor menu. Part B fills it.
- The review M1.9 checks R1: no `store.openPath` in a component, except the floor list itself (a floor is not a project).

## 2. Rules for all milestones

- **One engineer.** `senior-engineer` does each step, one after the other, in the order of the table. "Depends on" says what must be merged first. "Parallel" in an **(order)** note means only that the two steps do not wait for each other.
- **Review.** Maya reads the report and the diff of each task before its merge, and does one review of each milestone (the review step of each table). A repair gets one check of the repaired items.
- **Acceptance:** the operator, in the real app, with the list of actions of the note section 10 (V1-M1 to M4) or of the W spec and the W note (V1-W1, W2), at 1280 x 800, on Linux.
- **Proofs:** each test of spec 11.9 and of the W spec with its broken build. A test that cannot go red on its broken build is not accepted. The report of a task shows the test red on the broken build, then green.
- **IPC first.** A change of an IPC contract (`docs/ipc-*.md`, `src-tauri`, `ui/src/lib/types.ts`, the mock) is the first task of its milestone. The other tasks start after it merges, except a task that needs only the schema of the contract (marked in "Depends on").
- **The mock grows with each milestone** (spec 11.8: `ui/src/lib/ipc.ts`, `mock.ts`), so the mock page and the e2e tests work at each step.
- **Each merge gives a usable build** that does more than the build before. A task merges only with `cargo test --workspace`, `pnpm --dir ui check` and `pnpm --dir ui test` green.
- **Probe code is not merged.** A test that reuses a probe harness copies it into the product tests (spec 11.9).
- **A hand test with a real CLI** (G-7, R-8, O-2, the P-probes after a CLI update) uses the cheapest model and the lowest effort. `senior-engineer` runs it when its task or a CLI update needs it.

## 3. Before the build: the state on 2026-12-01

VERIFIED on `main` at `06aeccc` (`git log --oneline main`, the files named). "Done" means the result is on `main` (a probe: its report and its decision task; probe code is never merged).

| # | Item | State | Blocks a W1 task? |
|---|---|---|---|
| 0.1 | `docs/ipc-mods.md` section 9: the JSON shapes | **Done**: T-40 (`ebbc06f`), T-69 (`c18fced`) | No (M1.1) |
| 0.2 | Probe P1b: the navigation of a mod frame, the CSP of the main window | **Done**: report `.swarm/reports/T-39.md`, decision T-62 (`e32489a`): N2 + N5, N1 in a release build | No (M3) |
| 0.3 | The final texts E1 to E12 (note 12.2) | **Done**: T-44 (merge `98b5856`), `docs/guide/v1-texts.md` | No (M1 to M3 place them) |
| 0.4 | The icons K1 to K16 (note 12.1); the `image-rendering: pixelated` question | **Done**: T-45 (merge `11fa34d`): 16 icons at 16 and 32 px in `ui/static/art/icons/`; the answer to `pixelated` is in `.swarm/reports/T-45.md` (sharp at each scale factor) | No (M1, M3) |
| 0.5 | The `AGENTS.md` text and E12 | **Done**: T-44, `docs/guide/agents-md.md` | No (M3) |
| 0.6 | The fixture mod `examples/mods/team-pulse/` | **Done**: T-46 (`e8f9782`). Open, for M3.6: a `source` in its manifest (G1, `docs/ipc-mods.md` section 3), and 9 points where `examples/check-mod.mjs` accepts what contract 2.2 refuses (D1 to D9 of the T-46 follow-up), and `place` as a warning (T-66) | No (M3) |
| 0.7 | Probe P7: a second control between a mod and the commands | **Done**: report `.swarm/reports/T-48.md`, decision T-70 (`4e4de77`): control I1, the isolation pattern, built in M3.2 | No (M3, M4) |
| 0.8 | Probe P2b, part 1, in the real window | **Done**: report `.swarm/reports/T-49.md`; spec rules T-55 | No (M1.4) |
| 0.9 | Probe P8: the paste during a turn and the prompt gate | **Done** for Claude and Codex (T-60; decision T-71): Codex PASS, Claude FAIL (the hook path, D5). **Open** for OpenCode | No. OpenCode keeps the delivery of today (end of the turn, G3; W1.9 turns its paste in `working` off, G-6) |
| 0.10 | Probe P6b: the Floor Manager in its `bwrap` view | **Done** for Claude and Codex (T-61; decision T-75). **Open** for OpenCode | No. The picker line for OpenCode says only "cannot read the project" (W spec C.2) |
| 0.11 | Probe P9: a start in a project worktree | **Done** for Claude and Codex (T-61). **Open** for OpenCode | No (W2.5) |
| 0.12 | Probe P5, the rest: OpenCode `promptAsync` during a busy turn | **Open** (T-35 section 5, after the Z.AI usage limit resets) | No. OpenCode keeps the delivery of today |
| 0.13 | Probe P1b-2: `preload`, `modulepreload`, `preconnect` to a host name | **Open**, optional: without it, M3 ships with text set B | No (M3, optional) |
| 0.14 | Probe P6c: the Codex setting for the online tools of the account | **Done** (T-77; decision T-79) | No (W1.15) |
| 0.15 | Probe P6d: the account tools off for an employee | **Done** for Claude and Codex (T-85; decision T-87). **Open** for OpenCode (step 4) | No. The setting is disabled for OpenCode (W spec C.6, W1.4) |

## 4. V1-M1: the layout host, with the new default layout

Acceptance: note 10, M1, steps 1 to 25 (T-57). Proofs: L-1 to L-14 (L-11 to L-14 from T-55). Probe P2b: part 1 before the milestone (0.8), part 2 inside it (M1.8).

| Step | Work | Depends on | Proof |
|---|---|---|---|
| M1.1 | IPC: the M1 commands of contract 9 (`ui_state_get/set`, `layouts_list`, `layout_get`, `layout_save`, `layout_reset`, `layout_save_as`, `layout_delete`) and the event `mods-changed` (kind `layout`) in `src-tauri/src/lib.rs`, `types.ts`, the mock; on the mock page, a dev-server route that serves a test frame (for L-6 and L-7) | 0.1 | the IPC test of `src-tauri/tests/ipc.rs` |
| M1.2 | Core: the layout files (validation of contract 7.2, the built-in `default` and `focus`, the changed copy in `<STATE>/layouts/`, the user folder `~/.config/agent-tower/` with `layouts/`), and the watcher for `layouts/` (the `notify` crate, the `Access` filter, the 100 ms debounce, the 500 ms grouping, the thread pattern of `floors_watch.rs`); the app files of the user folder that the app writes at each start: `builtin/` and `errors/` (spec 11.7) | M1.1 | L-1 (Rust part), L-4, S-13 (layouts), S-18 (the `item_open` part), a watcher test like T-6 |
| M1.3 | UI: the layout tree and its operations (move, remove, add, resize, normal form), the size resolver (pixels, weights, `min`, the collapse order of note 4.5) | — **(order: the schema of contract 7 only, on `main`; parallel with M1.1 and M1.2)** | L-1 (UI part), L-2, L-3 |
| M1.4 | UI: the layout host, the app bar (`TopStrip` and Settings move into it), the split of `Office.svelte` and `BuildingColumn.svelte` into the 8 panels, the terminal in the overlay layer, the toasts on the box of the terminal leaf; the clip of each content box and the scroll place after a reflow (spec 11.4 rules 11 and 13) | M1.1, M1.3, 0.8 **(order)** | L-5, L-6, L-8, L-9, L-12, L-14 |
| M1.5 | UI: the edit mode (`Ctrl+Shift+L`, headers, drag with a cover layer, drop preview, keyboard move, Undo, Cancel, `+ Add panel`, the locked terminal), the focus back to the terminal after `Done` and the sign of "no focus", a drag that ends outside the window is cancelled (spec 11.4 rules 10 and 12) | M1.4 | L-7, L-11, L-13 (the end of the edit mode), note M1 steps 9 to 15 |
| M1.6 | UI: `Layout ▾` (switch, Save as, Reset, delete), the store of the active layout, the focus back to the terminal after a layout switch (spec 11.4 rule 10) | M1.4, M1.2 **(order: parallel with M1.5)** | L-13 (the layout switch), note M1 steps 16 to 19 |
| M1.6b | UI: the Mods window shell (note 6.2, `note:447`): the tab `Mods` (the built-in panels) and the tab `Layouts` (the list, Remove, "Manage layouts..."). M2.5 adds the tab `Themes`; M3.5 adds the third-party mods, the review dialog and Remove of a mod | M1.6 | note M1 step 8 |
| M1.7 | Icons K1 to K9 in `ui/static/`: **done** (T-45, `ui/static/art/icons/`); M1.4 and M1.5 use them | 0.4 **(order: parallel from the start of M1)** | used by M1.5 |
| M1.8 | Probe P2b, part 2, in the real window (the checks 1 to 8 of spec 11.10, on the layout host; 6 to 8 from T-55) | M1.5, M1.6 **(order: step 1 of P2b needs the layout switch of M1.6)** | L-10 |
| M1.11 | Test scripts: the `ui/e2e/` scripts of the mock e2e proofs L-5 to L-9, L-11, L-12, L-13 | M1.4, M1.5, M1.6 | L-5 to L-9, L-11 to L-13 |
| M1.9 | Review by Maya (the report and the diff) of the milestone | M1.1 to M1.8, M1.6b, M1.11 | — |
| M1.10 | Acceptance by the operator, in the real app, note M1 steps 1 to 25 | M1.9 | — |

## 5. V1-M2: themes

Acceptance: note 10, M2, steps 1 to 9. Proofs: T-1 to T-8.

| Step | Work | Depends on | Proof |
|---|---|---|---|
| M2.1 | IPC: `themes_list`, `theme_get`, `theme_delete`, `user_css_get`, `mods-changed` kinds `theme` and `user_css`, `safe` in `ui_state_get` | M1.1 **(order: the same IPC files as M1.1; not all of M1)** | IPC test |
| M2.2 | Core and shell: the argument `--safe` (`src-tauri/src/main.rs:4-6`, `lib.rs:164-171`). The logic is in a core module; `src-tauri` only reads the argument and calls it ("src-tauri has no logic") | M2.1 | T-8 |
| M2.3 | Core: the watcher for `themes/` and `user.css`; safe mode changes no setting; the app file `tokens.css` in the user folder at each start, from the token list of M2.4 | M2.1, M1.2 **(order: it extends the watcher of M1.2)** | T-6, T-8, S-13 (themes), S-19 (the layout, `layout_save` and `ui_state_set` part) |
| M2.4 | UI: the 54 tokens (contract 8.3) in `app.css` and each component; `tokens.css` generated from the list; no colour literal outside the allowed art files; the xterm theme from `--tower-term-*` | M2.1, M1.4 **(order: M1.4 splits the same components; tokens before the split give two edits of each file)** | T-2, T-3, T-4 |
| M2.5 | UI: the theme reader (only `--tower-*` of `:root`; refuse `url(` in any case, `image-set(`, `{ } ; <`; `setProperty` only), the contrast warnings, the tab `Themes` of the Mods window (M1.6b), the preview bar, live reload, the scene frame for the art (D11) | M2.4, M1.6b | T-1, T-5 |
| M2.6 | UI: safe mode (`Ctrl+Shift+0`, the safe-mode bar, no `user.css`, the built-in layout `default` with no changed copy) | M2.2, M2.5, M1.6 **(order: safe mode loads the built-in layout)** | T-7 |
| M2.7 | The built-in themes `night` and `pixel` | M2.4 | note M2 steps 1 and 2 |
| M2.8 | Texts E7, E8 (the preview and safe-mode bars), E10, E11: **done** (T-44, `docs/guide/v1-texts.md`); M2.5 and M2.6 place them | 0.3 | — |
| M2.11 | Test scripts: the `ui/e2e/` script of the mock e2e proof T-7 | M2.6 | T-7 |
| M2.9 | Review by Maya (the report and the diff) | M2.1 to M2.8, M2.11, and M1 merged | — |
| M2.10 | Acceptance by the operator, in the real app, note M2 steps 1 to 9 | M2.9 | — |

Note: at V1-M2 the main window has no CSP (`src-tauri/tauri.conf.json:21`). The theme reader of M2.5 is the only control on a shared theme file (gate 1 finding 8). M2.5 is a security item for the review.

## 6. V1-M3: mods that read

Starts only when the work model (section 8) is merged on `main` (section 1a, step 5), P1b (0.2) has a result, and P7 (0.7) has a result. If P1b fails, M3 ships with the fallback texts of spec 11.6 (operator decision, 2026-11-24). Acceptance: note 10, M3, steps 1 to 13. Proofs: K-1 to K-4, S-1 to S-21 (S-18 and S-19 also have parts in M1 and M2; see the report of T-70).

| Step | Work | Depends on | Proof |
|---|---|---|---|
| M3.1 | IPC: `mods_list`, `mod_set_enabled`, `mod_remove`, `mod_storage_*`, `mods-changed` kind `mod`; the `check` argument; on the mock page, a dev-server route that serves mod files in the form of the scheme handler (`/mods/<id>/`, `/@tower/v1/`), for the mock e2e proofs | M2 merged, P1b result, the work model (section 8) merged on `main` | IPC test |
| M3.2 | Core and shell: the scheme `tower-mod://`. The scheme handler logic (403 rules, the folder hash check, the mod CSP with path sources from the approved capabilities, `Access-Control-Allow-Origin`) is in a core module; `src-tauri` only registers the scheme. The CSP of the main window (from P1b), rule K6 (the key never in a response), rule K8; control N2 (the navigation handler with one allow list for the webview) and control N5 (the WebKit feature `LinkPreconnect` off at start through the C API of WebKitGTK, and the start check that selects text set B when the feature is missing; spec 11.6, T-62); control I1, the isolation pattern of Tauri (the feature `isolation` in the text of `src-tauri/Cargo.toml` for `tauri` and `tauri-build`, `app.security.pattern`, the isolation folder; spec 11.6, T-70; decision of Maya, 2026-11-25: in M3, not only before M4) | M3.1, P1b, 0.7 | S-2, S-17, S-21 (S-4 in M3.6) |
| M3.3 | Core: the manifest validation (contract section 2), the approval record and its state table (contract section 3), the folder hash, the mod storage, the watcher for `mods/`, `check` with exit status 0, 1, 2 and the capability names of this build; the app files `AGENTS.md` (from the text of 0.5) and `tower.d.ts` in the user folder at each start | M3.1 | S-1, S-3, S-11 (Rust part), S-13 (mods), S-15, S-16, S-18 (the `mod_source_open` part), S-19 (the `mod_set_enabled` part), S-20 |
| M3.4 | UI: the broker module (rules K1 to K8: only plain JSON with `plain()` that refuses; the source check of each message; the mod id set by the broker; the fixed error texts; no event of another floor), the facade of `store.svelte.ts` (contract 5.3), the SDK `/@tower/v1/sdk.js`, `tower.css`, the generated `tower.d.ts` | M3.1, 0.7 **(order: the result of P7 can move the frames into a separate webview, and then the broker changes)** | K-2, K-3, K-4, S-7, S-10, S-11, S-12, S-14 |
| M3.5 | UI: the frame slot and the cards S2 to S10, the reload of one mod's frames, in the Mods window of M1.6b: the third-party mods, the review dialog, Remove of a mod; the toasts T1 to T12 and the grouped toast | M3.4, M3.2, 0.7 **(order: a frame loads from the scheme of M3.2)** | S-5, S-6, S-8, S-9, note M3 steps 2 to 13 |
| M3.6 | The hostile test mod and the app-level tests K-1 and S-4 (from the P1 harness, copied into the product tests) | M3.2, M3.5 **(order: the host makes the frame in M3.5)** | K-1, S-4 |
| M3.7 | The `AGENTS.md` text in its final form for the build (from `docs/guide/agents-md.md`, T-44; the fixture mod is 0.6) | 0.5 | note M3 step 6 |
| M3.8 | Icons K10 to K16; texts E1 to E6, E9, E12: **done** (T-45, T-44); M3.5 places them | 0.3, 0.4 | — |
| M3.11 | Test scripts: the `ui/e2e/` scripts of the mock e2e proofs S-5, S-6, S-8 | M3.5 | S-5, S-6, S-8 |
| M3.9 | Review by Maya (the report and the diff) (lens: security, spec 11.6) | M3.1 to M3.8, M3.11 | — |
| M3.10 | Acceptance by the operator, in the real app, note M3 steps 1 to 13 | M3.9 | — |

## 7. V1-M4: mods that act

Starts only when probe P7 (0.7) passes (it passed: T-48, control I1, built in M3.2). Without a pass, M4 does not ship rights that act and goes back to its own gate (operator decision, 2026-11-24). Acceptance: note 10, M4, steps 1 to 4 (step 5 was removed at gate 1). Proofs: W-1 to W-5.

| Step | Work | Depends on | Proof |
|---|---|---|---|
| M4.1 | IPC and shell: a check that control I1 (built in M3.2) is on in the build (S-21 passes); `connect-src` from the approved `net:` capabilities | M3 merged, 0.7 pass **(order: P7 moved to 0.7)** | W-2, W-5 |
| M4.2 | Core: an update that adds `sessions:control` or `floor:control` turns the mod off; one that removes a capability keeps it on | M3 merged **(order: the approval rule does not need the second control)** | W-3 |
| M4.3 | UI: the write methods of the SDK (`tasks:write` level 3, `sessions:control`), each to exactly its command; `floors.open` only for a listed path | M4.1 | W-1, W-4 |
| M4.6 | Test scripts: the `ui/e2e/` script of the mock e2e proof W-4 | M4.3 | W-4 |
| M4.4 | Review by Maya (the report and the diff) (lens: security) | M4.1 to M4.3, M4.6 | — |
| M4.5 | Acceptance by the operator, in the real app, note M4 steps 1 to 4 | M4.4 | — |

## 8. The work model: V1-W1 (Part A + Part C) and V1-W2 (Part B)

Spec: `docs/spec-projects-delivery.md` ("the W spec", on `main`, merge `e329eb9`). Screens: `docs/design/operator-dialog-projects.md` ("the W note", on `main`, `dbedc2b`). Gate: `.swarm/reports/T-53.md` (PASS WITH CHANGES; the repairs are in the W spec). The operator decided G7 to G13 on 2026-11-25 ("accept all"; G13 with option B; W spec section 0). A G number in a step names the decision that the step rests on.

Order (section 1a): V1-W1, then V1-W2, then V1-M1. The pm checks that no task worktree is open before W2.2 (the migration).

The V0 fixes that W1 builds on (VERIFIED on `main` at `06aeccc`, `git log --oneline main`):

| Fix | State | What W1 still does |
|---|---|---|
| T-28: no limit refuses or holds a message; one notice for each pair, kind and window | **On `main`** (merge `d276b61`; `signal_limits`, `crates/core/src/app/bus.rs:1457`) | W1.11: the check task of a loop (M-2), and `employee_remove` refused with waiting messages (M-5). M-1, M-3 and M-4 are T-28 tests: keep them green |
| T-29: a change of CLI starts a fresh session (`sessions.cli`, migration 4 to 5) | **On `main`** (`0ca9439`; tests `after_a_change_of_cli_*`, `crates/core/tests/app_resume.rs:299`, `:346`) | W1.5: `sessions.model` and `sessions.effort` (C-2). C-1 is a T-29 test: keep it green |
| T-38: the false "draft" from `classify()` | **On `main`** (`bff5474`) | — |
| T-34: no auto-start of an employee that the operator stopped (migration 5 to 6) | **On `main`** as T-74 (`6e01fae`; `crates/core/src/store.rs:375`) | — |
| T-30: the false "draft" from the automatic answers of xterm (`ESC]11;rgb:…`) | **Not on `main`**, and no report. Uncommitted work of the removed frontend engineer in `.swarm/worktrees/T-30` (base `694a414`): `ui/src/lib/input-source.ts` and its test, changes in `ui/src/lib/terminal.ts` and `ui/src/lib/mock.ts`, `ui/checks/draft-replay.mjs`, `ui/checks/typing-perf.mjs` | **W1.2** (a separate small task before the delivery work of W1.9, which needs a draft flag that is true only for typed text, G8) |

### 8.1 V1-W1: Part A (a message goes in at once) and Part C (the Floor Manager, the questions, the CLI and model, the Efficiency Officer)

Acceptance (W1.17): W spec A.7 "Acceptance" steps 1 to 4; W note 1.6 steps 1 to 12 (the question dialog); the acceptance tests of W note sections 2 (the CLI and the model), 3 (the Floor Manager) and 4 (the Efficiency Officer).

The order: the contract first; then the parts that the operator sees and that need no change of the delivery (W1.2 to W1.7); then the delivery during a turn (W1.8 to W1.12); then the floor tools, the Efficiency Officer and the Floor Manager (W1.13 to W1.15). Each task is one merge, and each merge gives a usable build. A test name with "red on" names its broken build (the W spec, table A.7 and the "Tests" lines of sections A.8, C.2 to C.6).

| Task | Work | Files | Depends on | Proofs (red on) | After the merge, a person can |
|---|---|---|---|---|---|
| W1.1 | **IPC of W1.** The contract of each command, event and field of W1 in a new file `docs/ipc-w1.md`: the question queue (`questions_list`, `question_answer`, `question_close`, `question_talk`, the event of a change of the queue), the notice `loop_suspected`, `cli`, `model`, `effort`, `reportedModel` and `accountTools` in `SessionView` and in `org_chart`, `accountTools` and `staff` in `Employee`, the CLI of the Floor Manager (get and set), the state "a message is in the input box" in `SessionView`. Then `types.ts`, `ipc.ts`, the mock (all of it), and the fields of the views in `src-tauri/src/views.rs`. A command of the shell lands with the core task that makes it (rule: `src-tauri` has no logic), and that task extends `src-tauri/tests/ipc.rs` | `docs/ipc-w1.md` (new), `src-tauri/src/views.rs`, `ui/src/lib/types.ts`, `ui/src/lib/ipc.ts`, `ui/src/lib/mock.ts`, `ui/src/lib/mock.test.ts` | the W spec and the W note on `main` | the mock tests of each new command (red on a mock with no command); the views test of `src-tauri/src/views.rs` (red on a view with no new field) | open the mock page (`pnpm --dir ui dev`) with the new data. The real app is the same as before |
| W1.2 | **The false "draft" (T-30).** Port the uncommitted work of `.swarm/worktrees/T-30` (read it, do not change that worktree) onto a fresh worktree from `main`: `InputSource` (only a key, a text input or a paste in the 50 ms before the data is operator input), `forwardInput` in `terminal.ts`, the mock. Compare with T-38 on `main` (the rules of `classify()`) so the two fixes do not do the same thing twice | `ui/src/lib/input-source.ts`, `input-source.test.ts`, `ui/src/lib/terminal.ts`, `ui/src/lib/mock.ts`, `ui/checks/` | — | the tests of `input-source.test.ts` (red on a `terminal.ts` that sends the automatic answers of xterm as operator input); `ui/checks/draft-replay.mjs` | open a session and switch tabs: no false "draft" mark comes, so no message waits for a draft that the operator did not type |
| W1.3 | **The routing of task status messages** (W spec C.5; `.swarm/reports/T-63.md` section 4 item 4). A status message of a task that `ceo` gave goes also to `pm`; a status message of a child task goes also to the assignee of its parent task; no copy to the actor, the operator, or a name twice | `crates/core/src/app/tasks.rs` (`giver_of` at `:805-806` sends one message today), `crates/core/tests/app_tasks.rs` | — | T-STATUS-1 (below; red on `main`) | see that `pm` gets the status of a task that `ceo` gave |
| W1.4 | **The account tools of an employee** (W spec C.6, G13; P6d done). The field `account_tools` of the employee file (missing = `false`). With `false`: Codex gets `-c features.apps=false -c plugins._default.enabled=false`, Claude gets `ENABLE_CLAUDEAI_MCP_SERVERS=false` in its environment. `SessionView` carries the value of the start. The checkbox in the employee form, disabled for OpenCode with "Not checked yet for OpenCode." (W note 2). The pattern of the option "Code Mode" (T-90) | `crates/core/src/model.rs`, `store.rs`, `adapter/claude.rs`, `adapter/codex.rs`, `app/live.rs` (the view), `src-tauri/src/views.rs`, `ui/src/lib/components/EmployeeForm.svelte`, the mock | W1.1 | O-1 (red on an employee start with the connectors on and the setting off, and on `features.plugins=false` or `--strict-mcp-config` for an employee); O-2 is a hand test | turn the online tools of the account on or off for each employee; the next start obeys |
| W1.5 | **The CLI and the model in sight** (W spec C.4, W note 2). The store migration 6 to 7: `sessions.model`, `sessions.effort` (with the backup copy before the step, T-29); each start writes `cli`, `model`, `effort`; the `model` field of the hook payloads (Claude `SessionStart`, Codex each event) gives `reportedModel`; `SessionView` and `org_chart` carry them; the second line `<CLI> · <model>` in each session tab | `crates/core/src/store.rs`, `app/mod.rs` (the launch), `app/live.rs` (the hook events), `app/bus.rs` (`org_chart`), `src-tauri/src/views.rs`, `ui/src/lib/components/Tabs.svelte`, `ui/src/lib/models.ts` | W1.1 | C-2 (red on a start that writes none); C-1 stays green | see the CLI and the model of each session in its tab; an agent sees them in `org_chart` |
| W1.6 | **The question queue: the store and the tools** (W spec C.3). The table `operator_questions` (migration 7 to 8), `ask_operator` with `subject`, `context`, `choices`, `allow_text`, `task`; 3 open questions for each employee; a call with the subject of an open question updates it; `withdraw_question`; the answer and the close are operator messages; `attention.rs` reads the queue from the store (no request in memory); the commands of W1.1 in `src-tauri`; the texts of the tools `ask_operator` and `withdraw_question` | `crates/core/src/store.rs`, `app/bus.rs`, `app/attention.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src-tauri/tests/ipc.rs` | W1.1 | Q-2 (red on questions in memory only), Q-3 (red on an answer that is not delivered); the IPC test | an agent asks a question with choices; the question survives a restart; the operator answers it in the request list of today |
| W1.7 | **The question dialog** (W note 1.1 to 1.5): the announcement in the app bar, the dialog with the queue, the answer, the close; the attention mark | `ui/src/lib/components/` (a new dialog component), `ui/src/lib/store.svelte.ts` | W1.6 | W note 1.6 steps 1 to 12, except the steps of "Talk about it" (they come with W1.12); a store test (vitest) of the queue | answer and close questions in the dialog |
| W1.8 | **Test tools** for the delivery: a `fake-cli` mode that stops reading its input in the middle of a paste and sends `PermissionRequest`, and a mode that waits for the hook reply before it "draws" the dialog | `crates/fakecli/src/main.rs` | — | used by G-8 | — (a test tool) |
| W1.9 | **The runtime: the paste in `working` and the prompt gate** (W spec A.5; P8 done). The paste in `working` for Codex only (G7, D5); no paste into a working Claude, and no paste after a queued-watch `idle` of Claude (G-9); `SETTLE` 128 ms for Codex; the hook asks a reply on `PermissionRequest` and on `PreToolUse` of a question tool; `question` under the session mutex; the mark `gate_pending` outside the mutex; the paste in parts of 4 KB with the final `\r` alone and last; a stopped paste leaves a draft; the hook program waits up to 20 s while the connection lives; no paste with a draft (G8); the first-turn guard at the first `working`; a CLI with no P8 pass (OpenCode) gets no paste in `working` | `crates/core/src/session.rs`, `status.rs`, `hookrx.rs`, `crates/hook/` | W1.2, W1.8 | G-1, G-2, G-3, G-4, G-6, G-8, G-9 (each red on the build of the W spec table A.7) | a message for a working Codex goes in at once; a Codex approval prompt is never answered by a paste |
| W1.10 | **The adapters: which hook events ask a reply** (W spec A.4). `PermissionRequest` for Codex and the question tools; `PostToolUse` for Claude only, for each waiting message (D-7); the hook command text does not change for the reply (G-10); the Codex hook time-out is more than 90 s (P8); OpenCode keeps the behaviour of today | `crates/core/src/adapter/claude.rs`, `codex.rs`, `crates/core/tests/adapter_snapshot.rs` | W1.9 | D-7, G-10 | — (the next task uses it) |
| W1.11 | **The delivery to a working Claude, and the limits** (W spec A.4, A.8). The hook path for each waiting message of a working Claude at its next `PostToolUse`, with or without a draft, and after a queued-watch `idle` (D5); the 8,000-character cut that never splits a message; marked delivered after the write; a loop gives one notice `loop_suspected` and one check task (M-2); `employee_remove` with waiting messages is refused and lists them (M-5); the tab states "Waits: you have unsent text here." and "A message is in the input box; it was not sent.", and the loop toast (W note 1); the instruction line about a message during a turn (W spec A.4) | `crates/core/src/app/bus.rs`, `store.rs`, `app/live.rs`, `app/mod.rs`, `ui/src/lib/components/Tabs.svelte`, `Toasts.svelte` | W1.9, W1.10 | G-5, D-3, D-4, M-2, M-5; M-1, M-3, M-4 stay green | a message for a working Claude goes in during its turn; the tab says why a message waits |
| W1.12 | **"Talk about it" and the CLI permission prompt in the queue** (W spec C.3). "Talk about it" uses the delivery of W1.9 and W1.11; a CLI permission prompt is an item of the queue that only opens its terminal (G6) | `crates/core/src/app/attention.rs`, `session.rs`, the dialog of W1.7 | W1.7, W1.11 | Q-1 (red on a write in `question` or a paste into a working Claude); W note 1.6, the steps of "Talk about it" | use "Talk about it"; see a CLI prompt in the queue |
| W1.13 | **The floor tools and the policy raise** (W spec C.2). The MCP scope "floor" and the floor tools (`floor_get`, `floor_configure`, `project_list`, `employee_*`, the look tools); a policy raise, and a change of `account_tools` to `true` by the Floor Manager, is a proposal that the operator accepts in the employee form (R-6) | `crates/core/src/app/mcp.rs`, `tools.rs`, `bus.rs`, `ui/src/lib/components/EmployeeForm.svelte` (the proposal box) | W1.1, W1.4 | R-3, R-4, R-6 (red on a direct apply, also for `account_tools = true`) | — until W1.15 (the Floor Manager uses these tools) |
| W1.14 | **The Efficiency Officer** (W spec C.5, W note 4). The triggers with the daily limit and the `[efficiency]` settings; the check task of a loop (from W1.11); the Efficiency Officer in each new team that the setup agent makes (`staff = true`); its role text (`.swarm/reports/T-27.md`); the staff card | `crates/core/src/app/bus.rs`, `tasks.rs`, `app/setup.rs`, `app/floor_init.md`, `store.rs`, `ui/src/lib/components/` | W1.11, W1.13 | E-1 (red on a check task at each sweep); W note 4 tests | see the Efficiency Officer in a new team, and its check tasks |
| W1.15 | **The Floor Manager** (W spec C.2, W note 3). The start in its `bwrap` view (`tmpfs` over each known floor, the app config folder, the user folder and the CLI folders; writable only the start folder and a private CLI home; the login file read-only; `--remount-ro` on each hidden folder, a missing one skipped; the start folder with mode 0700); Claude `--tools=""` and `--strict-mcp-config`; Codex `-c features.plugins=false -c features.apps=false` and the Codex sandbox off (the view is the control); the CLI choice in `programs.toml`; the entry, the CLI picker and its lines; the first-start line of a Claude Floor Manager; its role text | `crates/core/src/adapter/`, `programs.rs`, `app/mod.rs`, `src-tauri/src/commands.rs`, `ui/src/lib/components/` | W1.13 (P6b and P6c done) | R-7 (red on a start command with no view, with `--bind $HOME $HOME`, with a hidden folder that is not read-only); R-8 is a hand test (`/mcp` of the Floor Manager after a CLI update) | start the Floor Manager, pick its CLI, and ask it to change the team |
| W1.16 | Review by Maya of the milestone (lens: security: the prompt gate, the Floor Manager view) | — | W1.1 to W1.15 | — | — |
| W1.17 | Acceptance by the operator, in the real app (see above) | — | W1.16 | — | — |

The first three tasks have no dependency between them except W1.1: W1.2 and W1.3 need nothing of W1.1, so they can also come before it if the IPC work waits for an answer.

Test T-STATUS-1 of W1.3 (Rust, `crates/core/tests/app_tasks.rs`): a task that `ceo` gave to an engineer goes to `review`: `pm` and `ceo` each get one status message; a child task of a parent that `pm` has goes to `review`: its assigner and `pm` each get one; the actor gets none, and no one gets two. It goes red on `main`, where only the giver gets the message (`crates/core/src/app/tasks.rs:805-806`, `giver_of`).

Probe P8 (0.9) gated W1.9 for each CLI separately. Codex passed: it gets the paste in `working`. Claude failed: it gets no paste in `working` and gets each message by the hook path of W1.11 (D5). A CLI with no P8 pass (OpenCode today) keeps the delivery at the end of the turn (G3), and W1.9 turns the paste in `working` off for it (G-6). G-7 (P8 as a test after each CLI update), R-8 (P6b as a test, with `/mcp` of the Floor Manager after each update), P6c and O-2 (P6d as a test) are hand tests with a real CLI: `senior-engineer` runs them after a CLI update, with the scripts of the probe reports (T-60, T-61, T-77, T-85).

### 8.2 V1-W2: Part B (projects in a floor)

Acceptance: W spec B.11 steps 1 to 9; W note 5.6 steps 1 to 12. Proofs: J-1 to J-16.

| Step | Work | Depends on | Proof |
|---|---|---|---|
| W2.1 | IPC: the project commands (`projects_list`, `project_create(name, import_from)`, archive, restore, `project_merge`, `project_update`, the active project), the error of `floor_open` with the list of uncommitted changes and the flag `migrate_with_changes`, the project in each view and event; `worktree_mode` in the task view (D1); the mock with two projects | W1 merged, the W spec on `main` (`project_merge`, `project_update` rest on G11) | the IPC test |
| W2.2 | Store: the data model `.swarm/projects/<slug>/` (`project.toml`, `employees/`, `reports/`, `state/project.db`); the migration with the check before step 0, the WAL steps, the "done" mark last, the run only in `floor_handle`; a project with no state gets a new database; "Import the team"; the setup agent writes into the project | W2.1, W2.6 | J-1, J-2, J-8, J-9, J-16 |
| W2.3 | Git: the branch and the worktree of each project; the tool `commit` (it refuses `.swarm/` and uses the review file filter, G12); `project_merge` with step (c2) and `project_update` (G11); the task modes `project` and `own` (G10); archive | W2.2 | J-6, J-7, J-10, J-12, J-13, J-14 |
| W2.4 | The project key: the registry of live sessions keyed by (floor, project, slug), the token identity with the project, each MCP tool scoped to the project of the caller (W spec B.9) | W2.2 | J-3, J-4 |
| W2.5 | Adapters: the start folder in the project worktree (P9 passed for Claude and Codex: no new trust flag; Claude needs the main checkout trusted, as today), no `git` allow rule for any CLI, no resume across projects, the role instructions (the worktree, `commit`, the reports folder of the project) | 0.11 (done), W2.3 | J-5, J-15 |
| W2.6 | Test tools: the migration fixture (a copy of a real `.swarm/` with 3 tasks and reports, an open task worktree, a committed task only in `floor.db-wal`, tracked employee files, an uncommitted tracked change) | — | used by J-1, J-2, J-16 |
| W2.7 | UI: the project tabs, the dialog "New project" (the team choice, the branch line, the line for a floor with no git), the dialog of the uncommitted changes at the move, the right-click menu of the project tab (Merge, Update, Archive; Merge and Update show nowhere else, D2), the value `project` or `own` on the task card (D1), the store keyed by floor and project (the accessor of rule R1, section 1a) | W2.1 (G10, G11, D1, D2: decided by the operator, 2026-11-25) | W note 5.6 steps 1 to 12 |
| W2.8 | Texts of W note 5 (the move toast, the dialogs, the refusals of `commit` and the merges) | — | — |
| W2.9 | Test scripts: the `ui/e2e/` script of the mock e2e proof J-11 | W2.7 | J-11 |
| W2.10 | Review by Maya (the report and the diff) (lens: data: the migration, the `.swarm/` rule) | W2.1 to W2.9 | — |
| W2.11 | Acceptance by the operator, in the real app, on a copy of a real floor before this floor | W2.10 | — |

Technical points (tech lead; they stay true in this order):
- **The migration does not grow with M1 to M4.** Each new state file of M1 to M4 is outside `.swarm/` (`docs/ipc-mods.md` section 1). So the migration of W2 moves only the files of V0, in each order.
- **W2 before M1 builds M1.4 and M3.4 one time.** If M1 starts before W2 (section 1a, step 4), rules R1 and R2 of section 1a keep the second change of M1.4 to one store accessor and one place in the app bar.
- **The SDK freezes at M3.** W2 adds `tower.projects` and a `project` field (an addition, allowed in `api: 1`). Section 1a step 5 keeps M3 after the work model.
- **W1 is independent of M1 to M4.** It changes the delivery, the hook program, the bus and the store, not the layout.

The V0 defect fixes T-28, T-29, T-38 and T-34 are on `main`; T-30 is task W1.2 (section 8).

## 9. Open questions

1. Answered by the tech lead (technical order): steps can run at the same time where "Depends on" allows it (M1.3 beside M1.1 and M1.2; M1.6 beside M1.5; M1.7 from the start; M2.1 to M2.3 after M1.1, M2.4 only after M1.4). M2 can start beside M1 after M1.1, but its review needs M1 merged. M3 needs M2 (the tokens go to the frames) and P1b; M4 needs P7.
2. Answered by the tech lead: P2b runs in two parts. Part 1 (0.8) on the P2 probe page in the real window before M1.4, because the overlay layer and the DOM move are the risk of M1. Part 2 (M1.8) on the layout host, after M1.5 and M1.6.
3. Answered by the operator (2026-11-25, "A: yes"): 0.3 to 0.6 start now as spec work.
4. Answered by Ada (2026-11-25): the order of section 1a.
