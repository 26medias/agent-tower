# Plan for V1.0 — layout, themes, mods (draft 1)

Spec: `docs/spec.md` section 11, `docs/ipc-mods.md`, `docs/design/v1-layout-mods-theme.md` ("the note"). Gate 1 passed: `.swarm/reports/T-24.md`.
Date: 2026-11-25. Status: draft for gate 2. Text: Maya (pm, `.swarm/reports/T-41.md`). Technical order: Viktor (tech lead, `.swarm/reports/T-42.md`).

**No build start date.** The operator says when the build starts (order of 2026-11-23, confirmed 2026-11-24: "Specs only, correct."). Until then, only probes and spec work run.

A change of the technical order by the tech lead is marked **(order)** in the column "Depends on". The reason is in `.swarm/reports/T-42.md`.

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

The build start still waits for the operator.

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

- **One feature = one milestone.** One review by Hugo at the end of each milestone, not for each task. A repair gets one check of the repaired items by the same reviewer.
- **Acceptance:** the list of actions in the note section 10, at 1280 x 800, on Linux, in the real app. Zoe (product-tester) runs it before the pm reports a milestone as done.
- **Proofs:** each test of spec 11.9 with its broken build. A test that cannot go red on its broken build is not accepted.
- **IPC first.** A change of an IPC contract (`docs/ipc-*.md`, `src-tauri`, `ui/src/lib/types.ts`, the mock) is the first task of its milestone, by `senior-engineer`. The other tasks start after it merges, except a task that needs only the schema of the contract (marked in "Depends on").
- **The mock grows with each milestone** (spec 11.8: `ui/src/lib/ipc.ts`, `mock.ts`), so the mock page and the e2e tests work at each step.
- **Each milestone ends with a usable build** that does more than the build before.
- **Probe code is not merged.** A test that reuses a probe harness copies it into the product tests (spec 11.9).
- **Owners** are the areas of the floor. A task that crosses areas goes to `senior-engineer`.
- **Two steps of one owner** can be "parallel" in the order and still run one after the other. The order says only what is possible.

## 3. Before the build (allowed now: probes and spec)

| # | Item | Owner | Task | Needed before |
|---|---|---|---|---|
| 0.1 | `docs/ipc-mods.md` section 9: the JSON shapes of the commands and the event | Tomas | T-40 | V1-M1 step 1 |
| 0.2 | Probe P1b (spec 11.10): the navigation of a mod frame, the CSP of the main window | Tomas | T-39 | V1-M3 |
| 0.3 | The final texts E1 to E12 (note 12.2), and the AGENTS.md text | Elise | T-44 | the milestone that shows each text: for M1, the edit-mode bar of E8 (note 5.3) and the Layouts parts of E1, E5 and E9; for M2, E7, the preview and safe-mode bars of E8 (note 7.3, 7.6), E10 and E11; for M3, E1 to E6, E9 and E12 |
| 0.4 | The icons K1 to K16 (note 12.1), and the `image-rendering: pixelated` question with Mila | Kenji | T-45 | K1 to K9 for M1; K10 to K16 for M3 |
| 0.5 | The `AGENTS.md` text from the outline (contract section 10) and its UX part E12 | Elise (in T-44) | T-44 | V1-M3 |
| 0.6 | The fixture mod `examples/mods/team-pulse/` (note 10, M3 step 1) | Oskar | T-46 | V1-M3 |
| 0.7 **(order)** | Probe P7 (spec 11.10): a second control between a mod and the commands. It uses the P1 harness (branch of T-5), not product code | Tomas | T-48 | V1-M3 steps M3.2, M3.4, M3.5 (it can change the shell, the broker and the frame slot) |
| 0.8 **(order)** | Probe P2b, part 1: the P2 probe page of T-6 (`ui/src/routes/probe-p2/+page.svelte`, branch of T-6) in the real window with `pnpm tauri dev`: the DOM move of a live terminal, the cover layer, a real mouse over a frame | Zoe | T-49 | V1-M1 step M1.4 |
| 0.9 | Probe P8 (`docs/spec-projects-delivery.md` A.7): the paste during a turn and the prompt gate, 3 CLIs, the real TUI, with a 20,000-character paste | Dario | **Done** for Claude and Codex (T-60; decision T-71): Codex PASS, Claude FAIL (Claude gets the hook path, D5). OpenCode after the Z.AI reset | V1-W1 step W1.2 |
| 0.10 | Probe P6b (spec C.2): the Floor Manager in its `bwrap` view, 3 CLIs: no project read, no write of the app config or the CLI folders, login with a private CLI home | Dario | **Done** for Claude and Codex (T-61; decision T-75), with `--remount-ro`. OpenCode after the Z.AI reset | V1-W1 step W1.8 |
| 0.11 | Probe P9 (spec B.6): a start of each CLI in a project worktree `.swarm/projects/<slug>/worktree/`: no new dialog | Dario | **Done** for Claude and Codex (T-61): no dialog (Claude: the main checkout trusted). OpenCode after the Z.AI reset | V1-W2 step W2.5 |
| 0.12 | Probe P5, the rest (T-35 section 5): OpenCode `promptAsync` during a busy turn, after the Z.AI usage limit resets | Dario | T-35 | V1-W1 step W1.4 (OpenCode only) |
| 0.13 | Probe P1b-2 (spec 11.10, T-62): `<link rel="preload">`, `<link rel="modulepreload">` and `<link rel="preconnect">` to a host name, then the full list, under N2 + N5 and N1 + N5, on the T-39 harness. Not a blocker of V1-M3: without it, M3 ships with text set B; a pass unlocks set A | Tomas | not made | text set A of V1-M3 (optional) |
| 0.14 | Probe P6c (W spec C.2): the Codex setting that turns off the online tools of the account | Dario | **Done** (T-77; decision T-79): `-c features.plugins=false -c features.apps=false`. It runs again by hand after each Codex update | V1-W1 step W1.8 |
| 0.15 | Probe P6d (W spec C.6, G13): the account tools off for an employee: Claude with `ENABLE_CLAUDEAI_MCP_SERVERS=false`, Codex in the real Codex home; the MCP servers of the operator stay | Dario | **Done** for Claude and Codex (T-85; decision T-87): Claude `ENABLE_CLAUDEAI_MCP_SERVERS=false`, Codex `-c features.apps=false -c plugins._default.enabled=false`. OpenCode (step 4) after the Z.AI reset | V1-W1 step W1.14 |

0.3 to 0.6 are documents and assets. The operator permits them now as spec work, with no app code ("A: yes", 2026-11-25). 0.7 and 0.8 are probes, so they are allowed now.

## 4. V1-M1: the layout host, with the new default layout

Acceptance: note 10, M1, steps 1 to 25 (T-57). Proofs: L-1 to L-14 (L-11 to L-14 from T-55). Probe P2b: part 1 before the milestone (0.8), part 2 inside it (M1.8).

| Step | Work | Owner | Depends on | Proof |
|---|---|---|---|---|
| M1.1 | IPC: the M1 commands of contract 9 (`ui_state_get/set`, `layouts_list`, `layout_get`, `layout_save`, `layout_reset`, `layout_save_as`, `layout_delete`) and the event `mods-changed` (kind `layout`) in `src-tauri/src/lib.rs`, `types.ts`, the mock; on the mock page, a dev-server route that serves a test frame (for L-6 and L-7) | Tomas | 0.1 | the IPC test of `src-tauri/tests/ipc.rs` |
| M1.2 | Core: the layout files (validation of contract 7.2, the built-in `default` and `focus`, the changed copy in `<STATE>/layouts/`, the user folder `~/.config/agent-tower/` with `layouts/`), and the watcher for `layouts/` (the `notify` crate, the `Access` filter, the 100 ms debounce, the 500 ms grouping, the thread pattern of `floors_watch.rs`); the app files of the user folder that the app writes at each start: `builtin/` and `errors/` (spec 11.7) | Lena (new core module next to `floors_watch.rs`) | M1.1 | L-1 (Rust part), L-4, S-13 (layouts), S-18 (the `item_open` part), a watcher test like T-6 |
| M1.3 | UI: the layout tree and its operations (move, remove, add, resize, normal form), the size resolver (pixels, weights, `min`, the collapse order of note 4.5) | Mila | — **(order: the schema of contract 7 only, on `main`; parallel with M1.1 and M1.2)** | L-1 (UI part), L-2, L-3 |
| M1.4 | UI: the layout host, the app bar (`TopStrip` and Settings move into it), the split of `Office.svelte` and `BuildingColumn.svelte` into the 8 panels, the terminal in the overlay layer, the toasts on the box of the terminal leaf; the clip of each content box and the scroll place after a reflow (spec 11.4 rules 11 and 13) | Mila | M1.1, M1.3, 0.8 **(order)** | L-5, L-6, L-8, L-9, L-12, L-14 |
| M1.5 | UI: the edit mode (`Ctrl+Shift+L`, headers, drag with a cover layer, drop preview, keyboard move, Undo, Cancel, `+ Add panel`, the locked terminal), the focus back to the terminal after `Done` and the sign of "no focus", a drag that ends outside the window is cancelled (spec 11.4 rules 10 and 12) | Mila | M1.4 | L-7, L-11, L-13 (the end of the edit mode), note M1 steps 9 to 15 |
| M1.6 | UI: `Layout ▾` (switch, Save as, Reset, delete), the store of the active layout, the focus back to the terminal after a layout switch (spec 11.4 rule 10) | Mila | M1.4, M1.2 **(order: parallel with M1.5)** | L-13 (the layout switch), note M1 steps 16 to 19 |
| M1.6b | UI: the Mods window shell (note 6.2, `note:447`): the tab `Mods` (the built-in panels) and the tab `Layouts` (the list, Remove, "Manage layouts..."). M2.5 adds the tab `Themes`; M3.5 adds the third-party mods, the review dialog and Remove of a mod | Mila | M1.6 | note M1 step 8 |
| M1.7 | Icons K1 to K9 in `ui/static/` | Kenji | 0.4 **(order: parallel from the start of M1)** | used by M1.5 |
| M1.8 | Probe P2b, part 2, in the real window (the checks 1 to 8 of spec 11.10, on the layout host; 6 to 8 from T-55) | Zoe or Mila | M1.5, M1.6 **(order: step 1 of P2b needs the layout switch of M1.6)** | L-10 |
| M1.11 | Test scripts: the `ui/e2e/` scripts of the mock e2e proofs L-5 to L-9, L-11, L-12, L-13 | Oskar | M1.4, M1.5, M1.6 | L-5 to L-9, L-11 to L-13 |
| M1.9 | Review of the milestone | Hugo | M1.1 to M1.8, M1.6b, M1.11 | — |
| M1.10 | Acceptance, note M1 steps 1 to 25 | Zoe | M1.9 | — |

## 5. V1-M2: themes

Acceptance: note 10, M2, steps 1 to 9. Proofs: T-1 to T-8.

| Step | Work | Owner | Depends on | Proof |
|---|---|---|---|---|
| M2.1 | IPC: `themes_list`, `theme_get`, `theme_delete`, `user_css_get`, `mods-changed` kinds `theme` and `user_css`, `safe` in `ui_state_get` | Tomas | M1.1 **(order: the same IPC files as M1.1; not all of M1)** | IPC test |
| M2.2 | Core and shell: the argument `--safe` (`src-tauri/src/main.rs:4-6`, `lib.rs:164-171`). The logic is in a core module; `src-tauri` only reads the argument and calls it ("src-tauri has no logic") | Tomas | M2.1 | T-8 |
| M2.3 | Core: the watcher for `themes/` and `user.css`; safe mode changes no setting; the app file `tokens.css` in the user folder at each start, from the token list of M2.4 | Lena | M2.1, M1.2 **(order: it extends the watcher of M1.2)** | T-6, T-8, S-13 (themes), S-19 (the layout, `layout_save` and `ui_state_set` part) |
| M2.4 | UI: the 54 tokens (contract 8.3) in `app.css` and each component; `tokens.css` generated from the list; no colour literal outside the allowed art files; the xterm theme from `--tower-term-*` | Mila | M2.1, M1.4 **(order: M1.4 splits the same components; tokens before the split give two edits of each file)** | T-2, T-3, T-4 |
| M2.5 | UI: the theme reader (only `--tower-*` of `:root`; refuse `url(` in any case, `image-set(`, `{ } ; <`; `setProperty` only), the contrast warnings, the tab `Themes` of the Mods window (M1.6b), the preview bar, live reload, the scene frame for the art (D11) | Mila | M2.4, M1.6b | T-1, T-5 |
| M2.6 | UI: safe mode (`Ctrl+Shift+0`, the safe-mode bar, no `user.css`, the built-in layout `default` with no changed copy) | Mila | M2.2, M2.5, M1.6 **(order: safe mode loads the built-in layout)** | T-7 |
| M2.7 | The built-in themes `night` and `pixel` | Mila, Kenji for the art frame | M2.4 | note M2 steps 1 and 2 |
| M2.8 | Texts E7, E8 (the preview and safe-mode bars), E10, E11 | Elise | 0.3 | — |
| M2.11 | Test scripts: the `ui/e2e/` script of the mock e2e proof T-7 | Oskar | M2.6 | T-7 |
| M2.9 | Review | Hugo | M2.1 to M2.8, M2.11, and M1 merged | — |
| M2.10 | Acceptance, note M2 steps 1 to 9 | Zoe | M2.9 | — |

Note: at V1-M2 the main window has no CSP (`src-tauri/tauri.conf.json:21`). The theme reader of M2.5 is the only control on a shared theme file (gate 1 finding 8). M2.5 is a security item for the review.

## 6. V1-M3: mods that read

Starts only when the work model (section 8) is merged on `main` (section 1a, step 5), P1b (0.2) has a result, and P7 (0.7) has a result. If P1b fails, M3 ships with the fallback texts of spec 11.6 (operator decision, 2026-11-24). Acceptance: note 10, M3, steps 1 to 13. Proofs: K-1 to K-4, S-1 to S-21 (S-18 and S-19 also have parts in M1 and M2; see the report of T-70).

| Step | Work | Owner | Depends on | Proof |
|---|---|---|---|---|
| M3.1 | IPC: `mods_list`, `mod_set_enabled`, `mod_remove`, `mod_storage_*`, `mods-changed` kind `mod`; the `check` argument; on the mock page, a dev-server route that serves mod files in the form of the scheme handler (`/mods/<id>/`, `/@tower/v1/`), for the mock e2e proofs | Tomas | M2 merged, P1b result, the work model (section 8) merged on `main` | IPC test |
| M3.2 | Core and shell: the scheme `tower-mod://`. The scheme handler logic (403 rules, the folder hash check, the mod CSP with path sources from the approved capabilities, `Access-Control-Allow-Origin`) is in a core module; `src-tauri` only registers the scheme. The CSP of the main window (from P1b), rule K6 (the key never in a response), rule K8; control N2 (the navigation handler with one allow list for the webview) and control N5 (the WebKit feature `LinkPreconnect` off at start through the C API of WebKitGTK, and the start check that selects text set B when the feature is missing; spec 11.6, T-62); control I1, the isolation pattern of Tauri (the feature `isolation` in the text of `src-tauri/Cargo.toml` for `tauri` and `tauri-build`, `app.security.pattern`, the isolation folder; spec 11.6, T-70; decision of Maya, 2026-11-25: in M3, not only before M4) | Tomas | M3.1, P1b, 0.7 | S-2, S-17, S-21 (S-4 in M3.6) |
| M3.3 | Core: the manifest validation (contract section 2), the approval record and its state table (contract section 3), the folder hash, the mod storage, the watcher for `mods/`, `check` with exit status 0, 1, 2 and the capability names of this build; the app files `AGENTS.md` (from the text of 0.5) and `tower.d.ts` in the user folder at each start | Lena | M3.1 | S-1, S-3, S-11 (Rust part), S-13 (mods), S-15, S-16, S-18 (the `mod_source_open` part), S-19 (the `mod_set_enabled` part), S-20 |
| M3.4 | UI: the broker module (rules K1 to K8: only plain JSON with `plain()` that refuses; the source check of each message; the mod id set by the broker; the fixed error texts; no event of another floor), the facade of `store.svelte.ts` (contract 5.3), the SDK `/@tower/v1/sdk.js`, `tower.css`, the generated `tower.d.ts` | Mila | M3.1, 0.7 **(order: the result of P7 can move the frames into a separate webview, and then the broker changes)** | K-2, K-3, K-4, S-7, S-10, S-11, S-12, S-14 |
| M3.5 | UI: the frame slot and the cards S2 to S10, the reload of one mod's frames, in the Mods window of M1.6b: the third-party mods, the review dialog, Remove of a mod; the toasts T1 to T12 and the grouped toast | Mila | M3.4, M3.2, 0.7 **(order: a frame loads from the scheme of M3.2)** | S-5, S-6, S-8, S-9, note M3 steps 2 to 13 |
| M3.6 | The hostile test mod and the app-level tests K-1 and S-4 (from the P1 harness, copied into the product tests) | Oskar | M3.2, M3.5 **(order: the host makes the frame in M3.5)** | K-1, S-4 |
| M3.7 | The `AGENTS.md` text in its final form for the build (the fixture mod is 0.6, Oskar) | Elise | 0.5 | note M3 step 6 |
| M3.8 | Icons K10 to K16; texts E1 to E6, E9, E12 | Kenji; Elise | 0.3, 0.4 | — |
| M3.11 | Test scripts: the `ui/e2e/` scripts of the mock e2e proofs S-5, S-6, S-8 | Oskar | M3.5 | S-5, S-6, S-8 |
| M3.9 | Review (lens: security, spec 11.6) | Hugo | M3.1 to M3.8, M3.11 | — |
| M3.10 | Acceptance, note M3 steps 1 to 13 | Zoe | M3.9 | — |

## 7. V1-M4: mods that act

Starts only when probe P7 (0.7) passes (it passed: T-48, control I1, built in M3.2). Without a pass, M4 does not ship rights that act and goes back to its own gate (operator decision, 2026-11-24). Acceptance: note 10, M4, steps 1 to 4 (step 5 was removed at gate 1). Proofs: W-1 to W-5.

| Step | Work | Owner | Depends on | Proof |
|---|---|---|---|---|
| M4.1 | IPC and shell: a check that control I1 (built in M3.2) is on in the build (S-21 passes); `connect-src` from the approved `net:` capabilities | Tomas | M3 merged, 0.7 pass **(order: P7 moved to 0.7)** | W-2, W-5 |
| M4.2 | Core: an update that adds `sessions:control` or `floor:control` turns the mod off; one that removes a capability keeps it on | Lena | M3 merged **(order: the approval rule does not need the second control)** | W-3 |
| M4.3 | UI: the write methods of the SDK (`tasks:write` level 3, `sessions:control`), each to exactly its command; `floors.open` only for a listed path | Mila | M4.1 | W-1, W-4 |
| M4.6 | Test scripts: the `ui/e2e/` script of the mock e2e proof W-4 | Oskar | M4.3 | W-4 |
| M4.4 | Review (lens: security) | Hugo | M4.1 to M4.3, M4.6 | — |
| M4.5 | Acceptance, note M4 steps 1 to 4 | Zoe | M4.4 | — |

## 8. The work model: V1-W1 (Part A + Part C) and V1-W2 (Part B)

Spec: `docs/spec-projects-delivery.md` ("the W spec", on `main`, merge `e329eb9`). Screens: `docs/design/operator-dialog-projects.md` ("the W note", on `main`, `dbedc2b`). Gate: `.swarm/reports/T-53.md` (PASS WITH CHANGES; the repairs are in the W spec). The operator decided G7 to G13 on 2026-11-25 ("accept all"; G13 with option B; W spec section 0). A G number in a step names the decision that the step rests on.

Order (section 1a): V1-W1, then V1-W2, then V1-M1. The pm checks that no task worktree is open before W2.2 (the migration).

The V0 fixes that W1 builds on (not merged on `main` at the time of writing): T-28 (no limit refuses a message, one notice), the fix of T-26 item 3 (a CLI change starts a fresh session), T-30 (the false "draft"). A step that names them does only what the fix did not do.

### 8.1 V1-W1: Part A (a message goes in at once) and Part C (the Floor Manager, the questions, the CLI and model, the Efficiency Officer)

Acceptance: W spec A.7 "Acceptance" steps 1 to 4; W note 1.6 steps 1 to 12 (the question dialog), and the acceptance tests of W note sections 2 (the CLI and the model), 3 (the Floor Manager) and 4 (the Efficiency Officer). Proofs: G-1 to G-10, D-3, D-4, D-7, M-1 to M-5, R-3, R-4, R-6, R-7, R-8, Q-1 to Q-3, C-1, C-2, E-1, O-1, O-2.

| Step | Work | Owner | Depends on | Proof |
|---|---|---|---|---|
| W1.1 | IPC: the commands and events of W1 (the question queue: list, answer, close, "Talk about it"; the notice `loop_suspected`; `cli`, `model`, `effort`, `reported_model` in the session view and `org_chart`; the CLI choice of the Floor Manager; the field `account_tools` of the employee view (G13); the state "a message is in the input box") in `docs/ipc-*.md`, `src-tauri`, `types.ts`, the mock | Tomas | the W spec on `main` | the IPC test of `src-tauri/tests/ipc.rs` |
| W1.2 | Runtime: the paste in `working` for Codex only (P8 passed; G7, D5); no paste into a working Claude, and no paste after a queued-watch `idle` of Claude (G-9); `SETTLE` 128 ms for Codex; the prompt gate (the hook asks a reply on `PermissionRequest` and on `PreToolUse` of a question tool; `question` under the session mutex; `SETTLE`); the mark `gate_pending` outside the mutex; the paste in parts of 4 KB with the final `\r` alone and last; a stopped paste leaves a draft; the hook program waits up to 20 s while the connection lives; no paste with a draft (G8); the first-turn guard at the first `working` | Priya (`session.rs`, `status.rs`, `hookrx.rs`, `crates/hook/`) | 0.9 (done), W1.3, T-30 **(order: core only, no IPC)** | G-1, G-2, G-3, G-4, G-6, G-8, G-9 |
| W1.3 | Test tools: a `fake-cli` mode that stops reading its input in the middle of a paste and sends `PermissionRequest`, and a mode that waits for the reply before it "draws" the dialog | Oskar (`crates/fakecli/`) | — | used by G-8 |
| W1.4 | Adapters: for each CLI, which hook events ask a reply (`PermissionRequest` for Codex, the question tools; `PostToolUse` for Claude only, for each waiting message, D-7); the hook command text does not change for the reply (G-10); the Codex hook time-out is more than 90 s (P8); the `model` field of the payloads (Claude `SessionStart`, Codex each event) to `reported_model`; OpenCode `promptAsync` if 0.12 passes | Dario (`crates/core/src/adapter/`) | 0.9 for the gate replies only (`PermissionRequest`, the question tools); the `PostToolUse` set-up for Claude and the `reported_model` field rest on P5 (T-35, done); 0.12 for OpenCode **(order: core only, no IPC)** | D-7, G-10, C-2 (the `reported_model` part) |
| W1.5 | Bus and store: the hook path for each waiting message of a working Claude, with or without a draft, and after a queued-watch `idle` (D5; the 8,000-character cut, marked delivered after the write: D-3, D-4, G-5; G8); no limit holds or refuses a message, a loop gives one notice and one check task, `START_LIMIT` stores the message, the task message limit is a signal, `employee_remove` with waiting messages is refused (G9; the part that T-28 did not do); `sessions.cli`, `model`, `effort` at each start, and a resume only with the same CLI (the part that the fix of T-26 item 3 did not do) | Lena (`bus.rs`, `store.rs`) | W1.1, W1.2, W1.4 (the Claude hook path needs the reply of W1.2 and the per-CLI set-up of W1.4), T-28 and T-29 merged (T-29 adds the store migration 4 to 5 with `sessions.cli`; T-34, when it merges, adds 5 to 6; W1.5 takes the next number) | D-3, D-4, G-5, M-1 to M-5, C-1, C-2 |
| W1.6 | Bus and store: the question queue in the store (`ask_operator` with `subject`, `context`, `choices`, `allow_text`, `task`; 3 open for each employee; the table `operator_questions`; `withdraw_question`; the answer and the close as operator messages) | Lena (`bus.rs`, `store.rs`) | W1.1 | Q-2, Q-3 |
| W1.6b | Attention: the queue of `attention.rs` reads and writes the store of W1.6 (no in-memory request any more), the announcement events, a CLI permission prompt as an item of the queue; "Talk about it" by the delivery of W1.2 and W1.5 (no paste into a working Claude) | Priya (`app/attention.rs`, `session.rs`) | W1.2, W1.6 | Q-1 |
| W1.7 | Tools and triggers: the MCP scope "floor" and the floor tools of the Floor Manager (`floor_get`, `floor_configure`, `project_list`, `employee_*`, the look tools); a policy raise is a proposal; the Efficiency Officer triggers with the daily limit and the `[efficiency]` settings; the Efficiency Officer in the team that the setup agent makes (its loop trigger rests on G9); the routing of task status messages: a status message of a task that `ceo` gave goes also to `pm`, and a status message of a child task goes also to the assignee of its parent task, with no copy to the actor, the operator or a name twice (`crates/core/src/app/tasks.rs:766-767` on `main` sends one message, to the assigner or the creator; `.swarm/reports/T-63.md` section 4 item 4) | Tomas (cross-area: `mcp.rs`, `tools.rs`, `bus.rs`; decision of Maya, T-59) | W1.1 (it runs beside W1.5 and W1.6) | R-3, R-4, R-6, E-1, T-STATUS-1 |
| W1.8 | The start of the Floor Manager: the `bwrap` view (`tmpfs` over each known floor, the app config folder, the user folder and the CLI folders; writable only the start folder and a private CLI home; the login file read-only; `--remount-ro` on each hidden folder, a missing one skipped; the start folder made with the mode 0700), Claude `--tools=""` and `--strict-mcp-config`, Codex `-c features.plugins=false -c features.apps=false`, the CLI choice in `programs.toml` | Dario (`adapter/`, `programs.rs`) | 0.10 and 0.14 (done), W1.7 | R-7, R-8 |
| W1.9 | UI: the question dialog and its announcement in the app bar, "Talk about it", the loop toast, the tab states "Waits: you have unsent text here." and "a message is in the input box; it was not sent" (W note 1) | Mila | W1.1 (the draft wait text rests on G8) | W note 1.6 steps 1 to 12 |
| W1.10 | UI: the CLI and the model of each employee and session (W note 2), the entry and the CLI picker of the Floor Manager with its lines (W note 3), the staff card of the Efficiency Officer (W note 4), the setting "online tools of the account" of an employee (G13) | Mila | W1.1 | the acceptance tests of W note 2, 3, 4 |
| W1.11 | Texts: the role texts of the Floor Manager and the Efficiency Officer (from `.swarm/reports/T-27.md`), the tool descriptions of `ask_operator` and `withdraw_question`, the instruction line about a message during a turn (W spec A.4) | Elise | — | — |
| W1.12 | Review (lens: security: the prompt gate, the Floor Manager view) | Hugo | W1.1 to W1.11, W1.6b, W1.14 | — |
| W1.13 | Acceptance | Zoe | W1.12 | — |
| W1.14 | Adapters: the account tools of employees (W spec C.6, G13): the field `account_tools` of the employee file (default `false`); with `false`, Codex gets `-c features.apps=false -c plugins._default.enabled=false`, and Claude gets `ENABLE_CLAUDEAI_MCP_SERVERS=false` in its environment; `SessionView` carries the value of the start; the setting is disabled for OpenCode | Dario (`adapter/`) | W1.1; 0.15 (done) **(order: core only, no IPC)** | O-1, O-2 |

Test T-STATUS-1 of W1.7 (Rust, `crates/core/tests/app_tasks.rs`): a task that `ceo` gave to an engineer goes to `review`: `pm` and `ceo` each get one status message; a child task of a parent that `pm` has goes to `review`: its assigner and `pm` each get one; the actor gets none, and no one gets two. It goes red on `main`, where only the assigner gets the message (`tasks.rs:766-767`).

Probe P8 (0.9) gated W1.2 for each CLI separately. Codex passed: it gets the paste in `working`. Claude failed: it gets no paste in `working` and gets each message by the hook path of W1.5 (D5). A CLI with no P8 pass (OpenCode today) keeps the delivery at the end of the turn (G3), and W1.2 turns the paste in `working` off for it (G-6). G-7 (P8 as a test after each CLI update), R-8 (P6b as a test, with `/mcp` of the Floor Manager after each update), P6c and O-2 (P6d as a test) are app tests that Dario keeps with the probes.

### 8.2 V1-W2: Part B (projects in a floor)

Acceptance: W spec B.11 steps 1 to 9; W note 5.6 steps 1 to 12. Proofs: J-1 to J-16.

| Step | Work | Owner | Depends on | Proof |
|---|---|---|---|---|
| W2.1 | IPC: the project commands (`projects_list`, `project_create(name, import_from)`, archive, restore, `project_merge`, `project_update`, the active project), the error of `floor_open` with the list of uncommitted changes and the flag `migrate_with_changes`, the project in each view and event; `worktree_mode` in the task view (D1); the mock with two projects | Tomas | W1 merged, the W spec on `main` (`project_merge`, `project_update` rest on G11) | the IPC test |
| W2.2 | Store: the data model `.swarm/projects/<slug>/` (`project.toml`, `employees/`, `reports/`, `state/project.db`); the migration with the check before step 0, the WAL steps, the "done" mark last, the run only in `floor_handle`; a project with no state gets a new database; "Import the team"; the setup agent writes into the project | Lena (`store.rs`, `model.rs`) | W2.1, W2.6 | J-1, J-2, J-8, J-9, J-16 |
| W2.3 | Git: the branch and the worktree of each project; the tool `commit` (it refuses `.swarm/` and uses the review file filter, G12); `project_merge` with step (c2) and `project_update` (G11); the task modes `project` and `own` (G10); archive | Lena (`tasks.rs`, `merge.rs`, `gitwork.rs`) | W2.2 | J-6, J-7, J-10, J-12, J-13, J-14 |
| W2.4 | The project key: the registry of live sessions keyed by (floor, project, slug), the token identity with the project, each MCP tool scoped to the project of the caller (W spec B.9) | Tomas (cross-area: `app/mod.rs`, `bus.rs`, `mcp.rs`) | W2.2 | J-3, J-4 |
| W2.5 | Adapters: the start folder in the project worktree (P9 passed for Claude and Codex: no new trust flag; Claude needs the main checkout trusted, as today), no `git` allow rule for any CLI, no resume across projects, the role instructions (the worktree, `commit`, the reports folder of the project) | Dario (`adapter/`), the instruction text with Lena (`bus.rs`) | 0.11 (done), W2.3 | J-5, J-15 |
| W2.6 | Test tools: the migration fixture (a copy of a real `.swarm/` with 3 tasks and reports, an open task worktree, a committed task only in `floor.db-wal`, tracked employee files, an uncommitted tracked change) | Oskar (`crates/core/tests/fixtures/`) | — | used by J-1, J-2, J-16 |
| W2.7 | UI: the project tabs, the dialog "New project" (the team choice, the branch line, the line for a floor with no git), the dialog of the uncommitted changes at the move, the right-click menu of the project tab (Merge, Update, Archive; Merge and Update show nowhere else, D2), the value `project` or `own` on the task card (D1), the store keyed by floor and project (the accessor of rule R1, section 1a) | Mila | W2.1 (G10, G11, D1, D2: decided by the operator, 2026-11-25) | W note 5.6 steps 1 to 12 |
| W2.8 | Texts of W note 5 (the move toast, the dialogs, the refusals of `commit` and the merges) | Elise | — | — |
| W2.9 | Test scripts: the `ui/e2e/` script of the mock e2e proof J-11 | Oskar | W2.7 | J-11 |
| W2.10 | Review (lens: data: the migration, the `.swarm/` rule) | Hugo | W2.1 to W2.9 | — |
| W2.11 | Acceptance, on a copy of a real floor before this floor | Zoe | W2.10 | — |

Technical points (tech lead; they stay true in this order):
- **The migration does not grow with M1 to M4.** Each new state file of M1 to M4 is outside `.swarm/` (`docs/ipc-mods.md` section 1). So the migration of W2 moves only the files of V0, in each order.
- **W2 before M1 builds M1.4 and M3.4 one time.** If M1 starts before W2 (section 1a, step 4), rules R1 and R2 of section 1a keep the second change of M1.4 to one store accessor and one place in the app bar.
- **The SDK freezes at M3.** W2 adds `tower.projects` and a `project` field (an addition, allowed in `api: 1`). Section 1a step 5 keeps M3 after the work model.
- **W1 is independent of M1 to M4.** It changes the delivery, the hook program, the bus and the store, not the layout.

V0 defect fixes that run now and are not part of this plan: T-26 (T-28, T-29, T-30, T-38) and T-34.

## 9. Open questions

1. Answered by the tech lead (technical order): steps can run at the same time where "Depends on" allows it (M1.3 beside M1.1 and M1.2; M1.6 beside M1.5; M1.7 from the start; M2.1 to M2.3 after M1.1, M2.4 only after M1.4). M2 can start beside M1 after M1.1, but its review needs M1 merged. M3 needs M2 (the tokens go to the frames) and P1b; M4 needs P7.
2. Answered by the tech lead: P2b runs in two parts. Part 1 (0.8) on the P2 probe page in the real window before M1.4, because the overlay layer and the DOM move are the risk of M1. Part 2 (M1.8) on the layout host, after M1.5 and M1.6.
3. Answered by the operator (2026-11-25, "A: yes"): 0.3 to 0.6 start now as spec work.
4. Answered by Ada (2026-11-25): the order of section 1a.
