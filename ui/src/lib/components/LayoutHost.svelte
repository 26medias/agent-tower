<script lang="ts">
    // The layout host (docs/spec.md 11.4; design note 4). It draws the tree of the active layout in two layers:
    // - the chrome: the tab row of each stack with 2 or more tabs, the strip of a collapsed stack, and a resize
    //   handle between two children of a row or a column;
    // - ONE flat overlay layer with the content of each leaf (a built-in panel, a frame, the terminal). Each
    //   content box sits over the place of its leaf (rule 2).
    // The overlay list keeps its order: a new leaf goes at the end, and a change of the tree only changes the
    // style of a box. So no content node moves in the DOM: a frame does not reload (rule 3), and the terminal is
    // never mounted again (rule 4). A leaf of a tab that is not active keeps its last box with
    // `visibility: hidden` (rule 5). Each content box clips its content (rule 13).
    // The edit mode (design note 5.3 to 5.5; rules 6, 7 and 12): each stack, and each leaf in a row or a column, has a
    // header with a grip, its tab titles and `×` (the terminal: "(locked)"). The content is inert at 40 % opacity.
    // A drag of a tab title, a grip or a catalog card shows the cover layer, a preview of the drop place and a ghost.
    import { onDestroy, onMount } from "svelte";
    import { onDragChange } from "$lib/drag";
    import { type Unit, type Zone, ZONES, edgeZone, unitZone, zoneAt } from "$lib/drop-zones";
    import { editMode } from "$lib/edit-mode.svelte";
    import { layoutHost } from "$lib/layout-host.svelte";
    import { HEADER, type Rect, type Resolved, leafBoxes, resolveLayout } from "$lib/layout-size";
    import { type Drop, type Path, type Side, addPanel, isSplit, isStack, isTerminal, leafMin, moveNode, nodeAt } from "$lib/layout-tree";
    import { type DragSource, panelDrag } from "$lib/panel-drag.svelte";
    import { PANELS, leafIcon, leafTitle } from "$lib/panel-titles";
    import { store } from "$lib/store.svelte";
    import { openCount } from "$lib/tasks";
    import type { Employee, LayoutLeaf, LayoutNode, LayoutPanel, LayoutStack } from "$lib/types";
    import AgentsPanel from "./AgentsPanel.svelte";
    import BuildingPanel from "./BuildingPanel.svelte";
    import FloorsPanel from "./FloorsPanel.svelte";
    import HierarchyChart from "./HierarchyChart.svelte";
    import OfficeHeaderPanel from "./OfficeHeaderPanel.svelte";
    import ResizeHandle from "./ResizeHandle.svelte";
    import RoomPanel from "./RoomPanel.svelte";
    import TaskBoard from "./TaskBoard.svelte";
    import TeamActivityPanel from "./TeamActivityPanel.svelte";
    import TerminalLeaf from "./TerminalLeaf.svelte";

    let { onedit, onadd }: { onedit: (employee: Employee) => void; onadd: () => void } = $props();

    /** The panels of the office: the overlay of a gone folder dims them (as the office of today). */
    const OFFICE = new Set(["builtin/office-header", "builtin/agents", "builtin/team-activity", "builtin/office-room", "builtin/hierarchy"]);
    /** The test frame of the proofs L-6 and L-7 (`ui/vite.config.js`). Only the mock page has it. */
    const TEST_FRAME = "test/frame";

    const title = leafTitle;
    const icon = (leaf: LayoutLeaf): string => leafIcon(leaf, 16);
    /** The tooltip of `(locked)` (docs/guide/v1-texts.md E8). */
    const LOCKED = "The terminal is a part of the app. You can move it. You cannot remove it.";
    void PANELS;

    let width = $state(0);
    let height = $state(0);
    const resolution = $derived(width > 0 && height > 0 ? resolveLayout(layoutHost.root, width, height, { editMode: editMode.on }) : null);

    type Item = { key: string; leaf: LayoutLeaf; rect: Rect; visible: boolean };
    // The order of the overlay list and the last box of each leaf. Plain values: only `items` reads them.
    let order: string[] = [];
    const lastBox = new Map<string, Rect>();
    let previous: Item[] = [];

    /** The key of a leaf: the terminal, or the panel id (and its `id` for a panel that can show more than once). */
    function keyOf(leaf: LayoutLeaf, seen: Map<string, number>): string {
        const base = isTerminal(leaf) ? "terminal" : leaf.id ? `${leaf.panel}#${leaf.id}` : leaf.panel;
        const n = seen.get(base) ?? 0;
        seen.set(base, n + 1);
        return n === 0 ? base : `${base}#${n}`;
    }

    const items = $derived.by((): Item[] => {
        // No box yet (the host has no size): keep the list, so nothing is mounted again.
        if (!resolution) return previous;
        const seen = new Map<string, number>();
        const now = new Map<string, Item>();
        for (const box of leafBoxes(resolution)) {
            const key = keyOf(box.leaf, seen);
            // A hidden leaf keeps its last box: it is not resized, so nothing fits again at the return.
            if (box.visible || !lastBox.has(key)) lastBox.set(key, box.rect);
            now.set(key, { key, leaf: box.leaf, rect: box.visible ? box.rect : lastBox.get(key)!, visible: box.visible });
        }
        order = order.filter((key) => now.has(key));
        for (const key of now.keys()) if (!order.includes(key)) order.push(key);
        for (const key of [...lastBox.keys()]) if (!now.has(key)) lastBox.delete(key);
        previous = order.map((key) => now.get(key)!);
        return previous;
    });

    /** A header: of a stack, or in the edit mode of a leaf in a row or a column (`stack` is null). */
    type Header = { path: Path; rect: Rect; stack: LayoutStack | null; leaf: LayoutLeaf | null };
    type Strip = { path: Path; rect: Rect; stack: LayoutStack; auto: boolean };
    type Handle = { path: Path; index: number; row: boolean; at: number; rect: Rect; pixels: number[]; mins: number[] };

    const chrome = $derived.by(() => {
        const headers: Header[] = [];
        const strips: Strip[] = [];
        const handles: Handle[] = [];
        const units: Unit[] = [];
        if (!resolution) return { headers, strips, handles, units };
        const auto = new Set(resolution.autoCollapsed.map((p) => p.join("/")));
        const walk = (r: Resolved) => {
            if (isStack(r.node)) {
                const stack = r.node as LayoutStack;
                if (r.collapsed) strips.push({ path: r.path, rect: r.rect, stack, auto: auto.has(r.path.join("/")) });
                else if (r.header > 0) headers.push({ path: r.path, rect: { ...r.rect, h: r.header }, stack, leaf: null });
                if (!r.collapsed && r.header > 0) units.push(unitOf(r));
                return;
            }
            if (!isSplit(r.node)) {
                if (r.header > 0) {
                    headers.push({ path: r.path, rect: { ...r.rect, h: r.header }, stack: null, leaf: r.node as LayoutLeaf });
                    units.push(unitOf(r));
                }
                return;
            }
            const row = r.node.type === "row";
            const pixels = r.children.map((c) => (row ? c.rect.w : c.rect.h));
            const mins = r.children.map((c) => c.min);
            for (let i = 0; i + 1 < r.children.length; i += 1) {
                const a = r.children[i];
                // No handle beside a collapsed strip: its width is fixed.
                if (a.collapsed || r.children[i + 1].collapsed) continue;
                handles.push({ path: r.path, index: i, row, at: row ? a.rect.x + a.rect.w : a.rect.y + a.rect.h, rect: r.rect, pixels, mins });
            }
            r.children.forEach(walk);
        };
        walk(resolution.root);
        return { headers, strips, handles, units };
    });

    /** The minimum size of a node: its largest leaf minimum. */
    function minOf(node: LayoutNode): { w: number; h: number } {
        const all = isStack(node) ? node.children : [node as LayoutLeaf];
        const mins = all.map((l) => leafMin(l));
        return { w: Math.max(...mins.map((m) => m.w)), h: Math.max(...mins.map((m) => m.h)) };
    }

    function unitOf(r: Resolved): Unit {
        return { path: r.path, rect: r.rect, header: { ...r.rect, h: r.header }, min: minOf(r.node) };
    }

    // ---- The edit mode: the drop place of a drag (design note 5.5) ----

    let hostEl = $state<HTMLElement | null>(null);

    function movingMin(source: DragSource): { w: number; h: number } {
        if (source.kind === "add") return leafMin({ type: "panel", panel: source.panel });
        const node = nodeAt(layoutHost.root, source.from);
        return node ? minOf(node) : { w: 0, h: 0 };
    }

    /** A zone is shown only when its operation works on the tree now (the terminal shares no stack, and so on). */
    function works(source: DragSource, drop: Drop): boolean {
        return source.kind === "move" ? moveNode(layoutHost.root, source.from, drop).ok : addPanel(layoutHost.root, { type: "panel", panel: source.panel }, drop).ok;
    }

    /** A tab drop on a header goes at the place of the pointer among the tab titles. */
    function tabIndexAt(unit: Unit, clientX: number): number | undefined {
        const head = hostEl?.querySelector(`[data-testid="edit-head"][data-path="${unit.path.join("/")}"]`);
        if (!head) return undefined;
        const tabs = [...head.querySelectorAll<HTMLElement>('[data-testid="edit-tab"]')];
        const at = tabs.findIndex((t) => {
            const r = t.getBoundingClientRect();
            return clientX < r.left + r.width / 2;
        });
        return at === -1 ? tabs.length : at;
    }

    panelDrag.zoneFor = (source, clientX, clientY) => {
        if (!hostEl || !resolution) return null;
        const box = hostEl.getBoundingClientRect();
        const x = clientX - box.left;
        const y = clientY - box.top;
        const zone = zoneAt(chrome.units, { w: width, h: height }, x, y, movingMin(source));
        if (!zone) return null;
        if (zone.drop.kind === "tab") {
            const unit = chrome.units.find((u) => u.path.join("/") === (zone.drop as { target: Path }).target.join("/"));
            const onHead = unit && y >= unit.header.y && y < unit.header.y + unit.header.h;
            if (unit && onHead) zone.drop = { ...zone.drop, index: tabIndexAt(unit, clientX) };
        }
        return works(source, zone.drop) ? zone : null;
    };

    panelDrag.drop = (source, zone) => {
        if (source.kind === "move") editMode.move(source.from, zone.drop);
        else if (!editMode.add(source.panel, zone.drop)) store.toast(`The panel cannot go there.`);
    };

    // ---- The edit mode: a keyboard move (design note 5.4) ----

    /** The zone of the picked panel now, or null when it is not possible. */
    const pickedZone = $derived.by((): Zone | null => {
        const p = editMode.picked;
        if (!p || !editMode.on) return null;
        const source: DragSource = { kind: "move", from: p.from };
        const moving = movingMin(source);
        const zone = p.edge ? edgeZone(p.edge, { w: width, h: height }, moving) : chrome.units[p.target] ? unitZone(chrome.units[p.target], p.zone, moving) : null;
        return zone && works(source, zone.drop) ? zone : null;
    });

    function unitIndexOf(path: Path): number {
        const key = path.join("/");
        const own = chrome.units.findIndex((u) => u.path.join("/") === key);
        if (own !== -1) return own;
        // A tab of a stack: the unit of its stack.
        return Math.max(0, chrome.units.findIndex((u) => u.path.join("/") === path.slice(0, -1).join("/")));
    }

    function pickUp(from: Path, label: string): void {
        editMode.pick({ from, label, target: unitIndexOf(from), zone: "centre", edge: null });
    }

    const EDGE_KEYS: Record<string, Side> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "top", ArrowDown: "bottom" };

    /** The keys while a panel is picked up. `Esc` puts it back (the page does not cancel the mode then). */
    function pickedKey(e: KeyboardEvent): void {
        const p = editMode.picked;
        if (!p || !editMode.on) return;
        const count = chrome.units.length;
        if (e.key in EDGE_KEYS && e.shiftKey) {
            editMode.pick({ ...p, edge: EDGE_KEYS[e.key] });
        } else if (e.key === "ArrowRight" || e.key === "ArrowDown") {
            editMode.pick({ ...p, edge: null, target: (p.target + 1) % count });
        } else if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
            editMode.pick({ ...p, edge: null, target: (p.target - 1 + count) % count });
        } else if (e.key === "Tab") {
            const step = e.shiftKey ? -1 : 1;
            const at = ZONES.indexOf(p.zone);
            editMode.pick({ ...p, edge: null, zone: ZONES[(at + step + ZONES.length) % ZONES.length] });
        } else if (e.key === "Enter" || e.key === " ") {
            const zone = pickedZone;
            if (zone) {
                editMode.putBack();
                editMode.move(p.from, zone.drop);
            }
        } else if (e.key === "Escape") {
            editMode.putBack();
        } else {
            return;
        }
        e.preventDefault();
        e.stopPropagation();
    }

    /** The keys on a tab title in the edit mode: pick up, remove, change the tab order. */
    function editTabKey(e: KeyboardEvent, header: Header, index: number, path: Path, leaf: LayoutLeaf): void {
        if (editMode.picked) return;
        if (e.key === "Enter" || e.key === " ") {
            pickUp(path, title(leaf));
        } else if (e.key === "Delete") {
            if (!isTerminal(leaf)) editMode.remove(path);
        } else if (e.ctrlKey && (e.key === "ArrowLeft" || e.key === "ArrowRight") && header.stack) {
            const to = index + (e.key === "ArrowLeft" ? -1 : 1);
            if (to < 0 || to >= header.stack.children.length) return;
            if (editMode.move(path, { kind: "tab", target: header.path, index: to })) {
                queueMicrotask(() => hostEl?.querySelector<HTMLElement>(`[data-testid="edit-head"][data-path="${header.path.join("/")}"] [data-testid="edit-tab"]:nth-of-type(${to + 1})`)?.focus());
            }
        } else {
            return;
        }
        e.preventDefault();
        e.stopPropagation();
    }

    function gripKey(e: KeyboardEvent, header: Header): void {
        if (editMode.picked || (e.key !== "Enter" && e.key !== " ")) return;
        e.preventDefault();
        e.stopPropagation();
        pickUp(header.path, headerLabel(header));
    }

    /** The leaves of a header with their paths. */
    function headerLeaves(header: Header): Array<{ leaf: LayoutLeaf; path: Path }> {
        if (header.stack) return header.stack.children.map((leaf, i) => ({ leaf, path: [...header.path, i] }));
        return header.leaf ? [{ leaf: header.leaf, path: header.path }] : [];
    }

    function headerLabel(header: Header): string {
        return headerLeaves(header).map((l) => title(l.leaf)).join(" | ");
    }

    function headerActive(header: Header): { leaf: LayoutLeaf; path: Path } | undefined {
        const all = headerLeaves(header);
        return all[header.stack ? (header.stack.active ?? 0) : 0] ?? all[0];
    }

    /** The tree at the start of a drag of a line: a cancel puts it back. */
    let lineStart: LayoutNode | null = null;

    // The cover layer (rule 6): over the whole window from the start to the end of each drag.
    let dragOn = $state(false);
    const offDrag = onDragChange((on) => (dragOn = on));
    onDestroy(offDrag);

    const ghost = $derived(panelDrag.current);
    const preview = $derived(ghost ? ghost.zone?.preview : pickedZone?.preview);

    function handlePlace(h: Handle): string {
        return h.row
            ? `left: ${h.at - 3}px; top: ${h.rect.y}px; height: ${h.rect.h}px; bottom: auto;`
            : `top: ${h.at - 3}px; left: ${h.rect.x}px; width: ${h.rect.w}px; right: auto;`;
    }

    function tabKey(e: KeyboardEvent, header: Header): void {
        if (!header.stack) return;
        const count = header.stack.children.length;
        const at = header.stack.active ?? 0;
        let to = at;
        if (e.key === "ArrowRight") to = (at + 1) % count;
        else if (e.key === "ArrowLeft") to = (at - 1 + count) % count;
        else if (e.key === "Home") to = 0;
        else if (e.key === "End") to = count - 1;
        else return;
        e.preventDefault();
        layoutHost.setActive(header.path, to);
        const row = (e.currentTarget as HTMLElement).parentElement;
        queueMicrotask(() => row?.querySelectorAll<HTMLButtonElement>("button")[to]?.focus());
    }

    const openTasks = $derived(openCount(store.tasks));

    function stripActive(strip: Strip): LayoutLeaf {
        return strip.stack.children[strip.stack.active ?? 0] ?? strip.stack.children[0];
    }

    // A folder with no floor: the "Create one?" form is in the panel `builtin/floors`, so its tab comes to the front.
    $effect(() => {
        if (store.pendingCreate) layoutHost.reveal("builtin/floors");
    });

    onMount(() => {
        void layoutHost.init();
    });

    // The mock page gets a test hook for the layout proofs (spec 11.9). The menu `Layout ▾` comes with M1.6.
    $effect(() => {
        if (store.backend !== "mock") return;
        (globalThis as Record<string, unknown>).__towerLayout = {
            name: () => layoutHost.name,
            tree: () => JSON.parse(JSON.stringify(layoutHost.root)),
            switchTo: (name: string) => layoutHost.switchTo(name),
            move: (from: Path, drop: Parameters<typeof layoutHost.move>[1]) => layoutHost.move(from, drop),
            remove: (path: Path) => layoutHost.remove(path),
            add: (panel: string, drop: Parameters<typeof layoutHost.add>[1]) => layoutHost.add({ type: "panel", panel }, drop),
            setActive: (path: Path, index: number) => layoutHost.setActive(path, index),
            pathOf: (panel: string) => layoutHost.pathOf(panel),
        };
    });

    // An error of a load or a save of the layout is a toast.
    $effect(() => {
        const error = layoutHost.error;
        if (error === null) return;
        store.toast(error);
        layoutHost.error = null;
    });
</script>

<svelte:window onkeydown={pickedKey} />

<div
    class="host"
    class:editing={editMode.on}
    data-testid="layout-host"
    data-layout={layoutHost.name}
    data-edit={editMode.on}
    bind:this={hostEl}
    bind:clientWidth={width}
    bind:clientHeight={height}
>
    {#each chrome.headers as header (header.path.join("/"))}
        {#if editMode.on}
            {@const all = headerLeaves(header)}
            {@const active = headerActive(header)}
            {@const locked = all.some((l) => isTerminal(l.leaf))}
            {@const picked = editMode.picked?.from.join("/")}
            <div
                class="edit-head"
                data-testid="edit-head"
                data-path={header.path.join("/")}
                style:left="{header.rect.x}px"
                style:top="{header.rect.y}px"
                style:width="{header.rect.w}px"
                style:height="{HEADER}px"
            >
                <button
                    type="button"
                    class="grip ghost"
                    class:picked={picked === header.path.join("/")}
                    data-testid="edit-grip"
                    aria-label="Move {headerLabel(header)}"
                    title="Drag to move the whole stack. Enter picks it up."
                    onpointerdown={(e) => panelDrag.down(e, { kind: "move", from: header.path }, headerLabel(header))}
                    onpointermove={(e) => panelDrag.move(e)}
                    onpointerup={(e) => panelDrag.up(e)}
                    onpointercancel={() => panelDrag.cancel()}
                    onlostpointercapture={() => panelDrag.cancel()}
                    onkeydown={(e) => gripKey(e, header)}>::</button
                >
                {#each all as item, i (i)}
                    <button
                        type="button"
                        class="edit-tab ghost"
                        class:active={active?.path.join("/") === item.path.join("/")}
                        class:picked={picked === item.path.join("/")}
                        data-testid="edit-tab"
                        data-panel={isTerminal(item.leaf) ? "terminal" : item.leaf.panel}
                        title="Drag to move {title(item.leaf)}. Enter picks it up.{isTerminal(item.leaf) ? '' : ' Delete removes it.'}"
                        onpointerdown={(e) =>
                            panelDrag.down(e, { kind: "move", from: item.path }, title(item.leaf), () => {
                                if (header.stack) layoutHost.setActive(header.path, i);
                            })}
                        onpointermove={(e) => panelDrag.move(e)}
                        onpointerup={(e) => panelDrag.up(e)}
                        onpointercancel={() => panelDrag.cancel()}
                        onlostpointercapture={() => panelDrag.cancel()}
                        onkeydown={(e) => editTabKey(e, header, i, item.path, item.leaf)}
                    >
                        <img src={icon(item.leaf)} alt="" width="16" height="16" />
                        <span>{title(item.leaf)}</span>
                    </button>
                {/each}
                <span class="head-space"></span>
                {#if locked}
                    <span class="locked" data-testid="edit-locked" title={LOCKED}>(locked)</span>
                {:else if active}
                    <button
                        type="button"
                        class="remove ghost"
                        data-testid="edit-remove"
                        aria-label="Remove {title(active.leaf)}"
                        title="Remove {title(active.leaf)}. Undo brings it back."
                        onclick={() => editMode.remove(active.path)}>×</button
                    >
                {/if}
            </div>
        {:else if header.stack}
        <div
            class="stack-head"
            role="tablist"
            aria-label="Tabs of a panel stack"
            data-testid="stack-head"
            style:left="{header.rect.x}px"
            style:top="{header.rect.y}px"
            style:width="{header.rect.w}px"
            style:height="{HEADER}px"
        >
            {#each header.stack.children as leaf, i (i)}
                {@const active = (header.stack.active ?? 0) === i}
                <button
                    type="button"
                    role="tab"
                    class="stack-tab ghost"
                    aria-selected={active}
                    tabindex={active ? 0 : -1}
                    data-testid="stack-tab"
                    data-panel={isTerminal(leaf) ? "terminal" : leaf.panel}
                    onclick={() => layoutHost.setActive(header.path, i)}
                    onkeydown={(e) => tabKey(e, header)}
                >
                    <img src={icon(leaf)} alt="" width="16" height="16" />
                    <span>{title(leaf)}</span>
                </button>
            {/each}
        </div>
        {/if}
    {/each}

    {#each chrome.strips as strip (strip.path.join("/"))}
        {@const leaf = stripActive(strip)}
        {@const board = !isTerminal(leaf) && leaf.panel === "builtin/task-board"}
        <button
            type="button"
            class="strip"
            data-testid="stack-strip"
            data-panel={isTerminal(leaf) ? "terminal" : leaf.panel}
            style:left="{strip.rect.x}px"
            style:top="{strip.rect.y}px"
            style:width="{strip.rect.w}px"
            style:height="{strip.rect.h}px"
            disabled={strip.auto}
            title={strip.auto ? `${title(leaf)}: the window is too small to show it` : board ? `Open the task board (${openTasks} open)` : `Open ${title(leaf)}`}
            aria-label={board ? `Open the task board. ${openTasks} open tasks.` : `Open ${title(leaf)}`}
            onclick={() => layoutHost.setCollapsed(strip.path, false)}
        >
            <img src={icon(leaf)} alt="" width="16" height="16" />
            {#if board}
                <span class="count" data-testid="board-count">{openTasks}</span>
            {/if}
            <span class="vlabel">{title(leaf)}</span>
        </button>
    {/each}

    <div class="overlay" data-testid="overlay">
        {#each items as item (item.key)}
            {@const panel = isTerminal(item.leaf) ? null : (item.leaf as LayoutPanel).panel}
            <div
                class="content"
                class:hidden={!item.visible}
                class:flash={panel !== null && editMode.flash === panel}
                inert={editMode.on}
                data-leaf={item.key}
                data-testid="leaf-box"
                style:left="{item.rect.x}px"
                style:top="{item.rect.y}px"
                style:width="{item.rect.w}px"
                style:height="{item.rect.h}px"
            >
                {#if panel === null}
                    <TerminalLeaf />
                {:else}
                    <svelte:boundary>
                        {#if panel === "builtin/office-header"}
                            <OfficeHeaderPanel />
                        {:else if panel === "builtin/agents"}
                            <AgentsPanel {onedit} {onadd} />
                        {:else if panel === "builtin/team-activity"}
                            <TeamActivityPanel />
                        {:else if panel === "builtin/building"}
                            <BuildingPanel />
                        {:else if panel === "builtin/floors"}
                            <FloorsPanel />
                        {:else if panel === "builtin/office-room"}
                            <RoomPanel />
                        {:else if panel === "builtin/hierarchy"}
                            <div class="fill"><HierarchyChart visible={item.visible} /></div>
                        {:else if panel === "builtin/task-board"}
                            <TaskBoard />
                        {:else if panel === TEST_FRAME && store.backend === "mock"}
                            <iframe class="fill" title="Test frame" src="/__test/frame.html" data-testid="test-frame"></iframe>
                        {:else}
                            <div class="card" data-testid="panel-missing">
                                <img src="/art/icons/state-missing-32.png" alt="" width="32" height="32" />
                                <strong>{panel}</strong>
                                <p>It is not installed.</p>
                            </div>
                        {/if}
                        {#snippet failed(error, reset)}
                            <div class="card" role="alert" data-testid="panel-error">
                                <img src="/art/icons/state-broken-32.png" alt="" width="32" height="32" />
                                <strong>{title(item.leaf)} stopped</strong>
                                <p>This is a part of Agent Tower.</p>
                                <div class="buttons">
                                    <button type="button" onclick={reset}>Reload</button>
                                    <button type="button" onclick={() => void navigator.clipboard?.writeText(String(error))}>Copy error</button>
                                </div>
                            </div>
                        {/snippet}
                    </svelte:boundary>
                    {#if store.gone && OFFICE.has(panel)}
                        <!-- The folder of the floor is gone: dim the office panels. It takes no pointer event. -->
                        <div class="dim" data-testid="gone-dim" aria-hidden="true"></div>
                    {/if}
                {/if}
            </div>
        {/each}
    </div>

    {#each chrome.handles as handle (`${handle.path.join("/")}:${handle.index}`)}
        {@const value = handle.pixels[handle.index]}
        <ResizeHandle
            orientation={handle.row ? "vertical" : "horizontal"}
            label="Resize the panels"
            {value}
            min={handle.mins[handle.index]}
            max={value + handle.pixels[handle.index + 1] - handle.mins[handle.index + 1]}
            place={handlePlace(handle)}
            onchange={(px) => layoutHost.resize(handle.path, handle.index, px - value, handle.pixels, handle.mins)}
            onreset={() => void layoutHost.resetSizes(handle.path)}
            onstart={() => (lineStart = layoutHost.root)}
            oncancel={() => {
                // Rule 12: the tree of the start comes back exactly (no rounding of a pixel delta).
                if (lineStart && lineStart !== layoutHost.root) layoutHost.apply({ ok: true, root: lineStart });
                lineStart = null;
            }}
        />
    {/each}

    {#if preview}
        <!-- The place and the size that the panel gets (design note 5.5). -->
        <div
            class="preview"
            data-testid="drop-preview"
            style:left="{preview.x}px"
            style:top="{preview.y}px"
            style:width="{preview.w}px"
            style:height="{preview.h}px"
        ></div>
    {/if}
</div>

{#if dragOn}
    <!-- Rule 6: the cover layer. A frame under the pointer does not take the pointer events of the drag. -->
    <div class="cover" data-testid="drag-cover" aria-hidden="true"></div>
{/if}
{#if ghost}
    <div class="drag-ghost" data-testid="drag-ghost" style:left="{ghost.x + 8}px" style:top="{ghost.y + 8}px">{ghost.label}</div>
{/if}

<style>
    .host {
        position: relative;
        overflow: hidden;
        height: calc(100vh - var(--strip-h));
        background: var(--bg);
    }

    .overlay {
        position: absolute;
        inset: 0;
    }

    /* Rule 13: a content box clips its content. */
    .content {
        position: absolute;
        overflow: hidden;
        box-shadow: inset -1px -1px 0 var(--line);
    }

    /* Rule 5: a hidden leaf keeps its box and its size. */
    .content.hidden {
        visibility: hidden;
    }

    .fill {
        width: 100%;
        height: 100%;
        border: 0;
    }

    .stack-head {
        position: absolute;
        z-index: 5;
        display: flex;
        align-items: stretch;
        gap: 2px;
        padding: 0 6px;
        overflow: hidden;
        border-bottom: 1px solid var(--line);
        box-shadow: inset -1px 0 0 var(--line);
        background: var(--panel);
    }

    .stack-tab {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 0 8px;
        border-radius: 0;
        border-bottom: 2px solid transparent;
        font-size: 12px;
        text-transform: none;
        letter-spacing: normal;
        white-space: nowrap;
    }

    .stack-tab img,
    .strip img {
        image-rendering: pixelated;
    }

    .stack-tab[aria-selected="true"] {
        color: var(--accent);
        border-bottom-color: var(--accent);
    }

    .strip {
        position: absolute;
        z-index: 5;
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 10px 0;
        border: 0;
        border-left: 1px solid var(--line);
        border-radius: 0;
        background: var(--panel);
        color: var(--dim);
    }

    .strip:disabled {
        opacity: 1;
        cursor: default;
    }

    .count {
        min-width: 22px;
        padding: 1px 4px;
        border-radius: 10px;
        background: var(--accent);
        color: var(--accent-ink);
        font-size: 11px;
        font-weight: 700;
    }

    .vlabel {
        writing-mode: vertical-rl;
        font-size: 11px;
        letter-spacing: 0.15em;
        text-transform: uppercase;
    }

    .card {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 6px;
        height: 100%;
        padding: 12px;
        color: var(--dim);
        text-align: center;
    }

    .card strong {
        color: var(--text);
        overflow-wrap: anywhere;
    }

    .card p {
        margin: 0;
    }

    .card .buttons {
        display: flex;
        gap: 6px;
    }

    .dim {
        position: absolute;
        inset: 0;
        z-index: 2;
        background: rgba(11, 17, 28, 0.55);
        pointer-events: none;
    }

    /* ---- The edit mode (design note 5.3 to 5.5) ---- */

    /* The content of each panel is inert (the attribute) and at 40 % opacity. */
    .host.editing .content {
        opacity: 0.4;
    }

    /* A click on a card "in the layout": the panel flashes (design note 5.7). */
    .content.flash {
        opacity: 1;
        outline: 2px solid var(--accent);
        outline-offset: -2px;
    }

    .edit-head {
        position: absolute;
        z-index: 5;
        display: flex;
        align-items: stretch;
        gap: 2px;
        overflow: hidden;
        border-bottom: 1px solid var(--line);
        box-shadow: inset -1px 0 0 var(--line);
        background: var(--panel-2, var(--panel));
    }

    .edit-head button {
        border-radius: 0;
        text-transform: none;
        letter-spacing: normal;
        touch-action: none;
    }

    .grip {
        flex: none;
        width: 16px;
        padding: 0;
        color: var(--dim);
        font: 700 12px var(--mono, monospace);
        cursor: grab;
    }

    .edit-tab {
        display: inline-flex;
        align-items: center;
        gap: 5px;
        min-width: 0;
        padding: 0 8px;
        border-bottom: 2px solid transparent;
        font-size: 12px;
        white-space: nowrap;
        cursor: grab;
    }

    .edit-tab img {
        image-rendering: pixelated;
    }

    .edit-tab.active {
        color: var(--accent);
        border-bottom-color: var(--accent);
    }

    .grip.picked,
    .edit-tab.picked {
        outline: 2px solid var(--accent);
        outline-offset: -2px;
    }

    .head-space {
        flex: 1;
    }

    .remove {
        flex: none;
        width: 24px;
        padding: 0;
        font-size: 15px;
    }

    .locked {
        flex: none;
        align-self: center;
        padding: 0 8px;
        color: var(--dim);
        font-size: 12px;
        cursor: help;
    }

    /* The place and the size that the panel gets: no animation. */
    .preview {
        position: absolute;
        z-index: 21;
        border: 2px solid var(--accent);
        background: color-mix(in srgb, var(--accent) 20%, transparent);
        pointer-events: none;
    }

    /* Rule 6: over the whole window, also over a frame. It shows nothing. */
    .cover {
        position: fixed;
        inset: 0;
        z-index: 32;
        cursor: grabbing;
    }

    .drag-ghost {
        position: fixed;
        z-index: 33;
        padding: 3px 8px;
        border: 1px solid var(--accent);
        border-radius: 4px;
        background: var(--panel);
        color: var(--text);
        font-size: 12px;
        opacity: 0.8;
        pointer-events: none;
        white-space: nowrap;
    }
</style>
