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
    import { onMount } from "svelte";
    import { layoutHost } from "$lib/layout-host.svelte";
    import { HEADER, type Rect, type Resolved, leafBoxes, resolveLayout } from "$lib/layout-size";
    import { type Path, isSplit, isStack, isTerminal } from "$lib/layout-tree";
    import { store } from "$lib/store.svelte";
    import { openCount } from "$lib/tasks";
    import type { Employee, LayoutLeaf, LayoutPanel, LayoutStack } from "$lib/types";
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

    /** The titles of design note 2, and the icons of `ui/static/art/icons/`. */
    const PANELS: Record<string, { title: string; icon: string }> = {
        "builtin/office-header": { title: "Floor", icon: "office-header" },
        "builtin/agents": { title: "Agents", icon: "agents" },
        "builtin/team-activity": { title: "Team activity", icon: "team-activity" },
        "builtin/building": { title: "Building", icon: "building" },
        "builtin/floors": { title: "Floors", icon: "floors" },
        "builtin/office-room": { title: "Floor view", icon: "office-room" },
        "builtin/hierarchy": { title: "Hierarchy", icon: "hierarchy" },
        "builtin/task-board": { title: "Tasks", icon: "task-board" },
    };
    /** The panels of the office: the overlay of a gone folder dims them (as the office of today). */
    const OFFICE = new Set(["builtin/office-header", "builtin/agents", "builtin/team-activity", "builtin/office-room", "builtin/hierarchy"]);
    /** The test frame of the proofs L-6 and L-7 (`ui/vite.config.js`). Only the mock page has it. */
    const TEST_FRAME = "test/frame";

    const title = (leaf: LayoutLeaf): string => (isTerminal(leaf) ? "Terminal" : (PANELS[leaf.panel]?.title ?? leaf.panel));
    const icon = (leaf: LayoutLeaf): string => `/art/icons/${isTerminal(leaf) ? "panel-terminal" : PANELS[leaf.panel] ? `panel-${PANELS[leaf.panel].icon}` : "mod-default"}-16.png`;

    let width = $state(0);
    let height = $state(0);
    const resolution = $derived(width > 0 && height > 0 ? resolveLayout(layoutHost.root, width, height) : null);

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

    type Header = { path: Path; rect: Rect; stack: LayoutStack };
    type Strip = { path: Path; rect: Rect; stack: LayoutStack; auto: boolean };
    type Handle = { path: Path; index: number; row: boolean; at: number; rect: Rect; pixels: number[]; mins: number[] };

    const chrome = $derived.by(() => {
        const headers: Header[] = [];
        const strips: Strip[] = [];
        const handles: Handle[] = [];
        if (!resolution) return { headers, strips, handles };
        const auto = new Set(resolution.autoCollapsed.map((p) => p.join("/")));
        const walk = (r: Resolved) => {
            if (isStack(r.node)) {
                const stack = r.node as LayoutStack;
                if (r.collapsed) strips.push({ path: r.path, rect: r.rect, stack, auto: auto.has(r.path.join("/")) });
                else if (r.header > 0) headers.push({ path: r.path, rect: { ...r.rect, h: r.header }, stack });
                return;
            }
            if (!isSplit(r.node)) return;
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
        return { headers, strips, handles };
    });

    function handlePlace(h: Handle): string {
        return h.row
            ? `left: ${h.at - 3}px; top: ${h.rect.y}px; height: ${h.rect.h}px; bottom: auto;`
            : `top: ${h.at - 3}px; left: ${h.rect.x}px; width: ${h.rect.w}px; right: auto;`;
    }

    function tabKey(e: KeyboardEvent, header: Header): void {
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

<div class="host" data-testid="layout-host" data-layout={layoutHost.name} bind:clientWidth={width} bind:clientHeight={height}>
    {#each chrome.headers as header (header.path.join("/"))}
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
        />
    {/each}
</div>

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
</style>
