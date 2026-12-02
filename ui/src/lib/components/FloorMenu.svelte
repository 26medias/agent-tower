<script lang="ts">
    // The floor menu of the app bar (design note `docs/design/v1-layout-mods-theme.md` 3.2, D9). A click on
    // the floor name opens a list of the known floors, 320 px wide. It is there in each layout, so the
    // operator can always change the floor. "forget" is not here: it stays in the list of floors.
    // Keys: Up and Down move, Enter opens, Esc closes.
    // This component and the list of floors are the two places that read `store.openPath` (rule R1).
    import { tick } from "svelte";
    import { BROWSE_MOCK_TITLE, browseFolder, browseStart, canBrowse } from "$lib/browse";
    import { errorText } from "$lib/ipc";
    import { store } from "$lib/store.svelte";
    import type { FloorEntry } from "$lib/types";

    let open = $state(false);
    let button = $state<HTMLButtonElement | null>(null);
    let menu = $state<HTMLDivElement | null>(null);
    let place = $state({ left: 0, top: 0 });
    let busy = $state(false);
    const available = canBrowse();

    const view = $derived(store.floorView);

    function basename(path: string): string {
        const parts = path.split(/[\\/]/).filter((p) => p !== "");
        return parts.length > 0 ? parts[parts.length - 1] : path;
    }

    function nameOf(floor: FloorEntry): string {
        return floor.name ?? basename(floor.path);
    }

    function initial(name: string): string {
        return (name.trim()[0] ?? "?").toUpperCase();
    }

    function items(): HTMLButtonElement[] {
        return menu ? [...menu.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")] : [];
    }

    async function show(): Promise<void> {
        if (!button) return;
        // The bar clips what goes out of it, so the menu is fixed to the window, under the button.
        const r = button.getBoundingClientRect();
        place = { left: Math.max(4, Math.min(r.left, window.innerWidth - 324)), top: r.bottom + 2 };
        open = true;
        await tick();
        const all = items();
        (all.find((b) => b.dataset.current === "true") ?? all[0])?.focus();
    }

    function close(focusButton: boolean): void {
        open = false;
        if (focusButton) button?.focus();
    }

    function onMenuKey(e: KeyboardEvent): void {
        if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            close(true);
            return;
        }
        if (e.key !== "ArrowDown" && e.key !== "ArrowUp" && e.key !== "Home" && e.key !== "End") return;
        e.preventDefault();
        const all = items();
        if (all.length === 0) return;
        const at = all.indexOf(document.activeElement as HTMLButtonElement);
        let to = 0;
        if (e.key === "ArrowDown") to = at < 0 ? 0 : (at + 1) % all.length;
        else if (e.key === "ArrowUp") to = at < 0 ? all.length - 1 : (at - 1 + all.length) % all.length;
        else if (e.key === "End") to = all.length - 1;
        all[to].focus();
    }

    function onWindowDown(e: PointerEvent): void {
        if (!open) return;
        const target = e.target as Node;
        if (menu?.contains(target) || button?.contains(target)) return;
        close(false);
    }

    function pick(floor: FloorEntry): void {
        close(false);
        void store.openFloor(floor.path);
    }

    async function browse(): Promise<void> {
        if (busy) return;
        busy = true;
        close(false);
        try {
            const path = await browseFolder(undefined, browseStart(store.floors, store.settings?.homeDir ?? null));
            // A folder with no floor gives the "Create one?" form of the list of floors. An error is a toast.
            if (typeof path === "string") await store.openFloor(path);
        } catch (e) {
            store.toast(errorText(e));
        } finally {
            busy = false;
        }
    }
</script>

<svelte:window onpointerdown={onWindowDown} onresize={() => open && close(false)} />

<button
    type="button"
    class="ghost floor-button"
    bind:this={button}
    aria-haspopup="menu"
    aria-expanded={open}
    data-testid="floor-menu"
    title={view ? `${view.name}\n${view.path}\nChange the floor` : "Open a floor"}
    onclick={() => (open ? close(false) : void show())}
>
    {#if view}
        {@const logo = store.logos[view.path]}
        {#if logo}
            <img class="tile" src={logo} alt="" />
        {:else}
            <span class="tile letter" aria-hidden="true">{initial(view.name)}</span>
        {/if}
        <span class="name">{view.name}</span>
    {:else}
        <span class="name none">No floor is open</span>
    {/if}
    <span class="caret" aria-hidden="true">▾</span>
</button>

{#if open}
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div
        class="menu"
        role="menu"
        aria-label="Floors"
        tabindex="-1"
        data-testid="floor-menu-list"
        bind:this={menu}
        style:left="{place.left}px"
        style:top="{place.top}px"
        onkeydown={onMenuKey}
    >
        {#each store.floors as floor (floor.path)}
            {@const live = store.liveIn(floor.path)}
            {@const asks = store.questionsIn(floor.path)}
            {@const current = floor.path === store.openPath}
            {@const logo = store.logos[floor.path]}
            <button
                type="button"
                role="menuitem"
                class="row"
                class:current
                class:missing={floor.missing}
                disabled={floor.missing}
                data-current={current}
                data-path={floor.path}
                title={floor.missing ? `${floor.path} (the folder is missing)` : floor.path}
                onclick={() => pick(floor)}
            >
                {#if logo && !floor.missing}
                    <img class="tile" src={logo} alt="" />
                {:else}
                    <span class="tile letter" aria-hidden="true">{initial(nameOf(floor))}</span>
                {/if}
                <span class="text">
                    <span class="line">
                        <span class="floor-name">{nameOf(floor)}</span>
                        {#if floor.missing}
                            <span class="count">missing</span>
                        {:else if live > 0 || asks > 0}
                            <span class="count">
                                {live} live{#if asks > 0}, <span class="asks">{asks} {asks === 1 ? "asks" : "ask"}</span>{/if}
                            </span>
                        {/if}
                    </span>
                    <span class="floor-path">{floor.path}</span>
                </span>
            </button>
        {:else}
            <p class="none-row">No floor yet.</p>
        {/each}
        <hr />
        <button
            type="button"
            role="menuitem"
            class="row open-folder"
            disabled={!available || busy}
            title={available ? "Choose the folder in the system dialog" : BROWSE_MOCK_TITLE}
            onclick={() => void browse()}
        >
            <span class="tile" aria-hidden="true"></span>
            <span class="text">Open a folder...</span>
        </button>
    </div>
{/if}

<style>
    .floor-button {
        display: inline-flex;
        flex: 0 1 auto;
        align-items: center;
        gap: 6px;
        min-width: 0;
        max-width: 30%;
        height: 24px;
        padding: 0 6px;
        color: inherit;
        text-transform: none;
        letter-spacing: normal;
    }

    .name {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-family: var(--display);
        font-size: 15px;
        letter-spacing: 0.02em;
    }

    .name.none {
        color: var(--dim);
        font-family: inherit;
        font-size: 12px;
    }

    .caret {
        flex: none;
        font-size: 11px;
        opacity: 0.8;
    }

    .tile {
        flex: none;
        width: 18px;
        height: 18px;
        border-radius: 3px;
        image-rendering: pixelated;
    }

    .letter {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        background: var(--line);
        color: var(--text);
        font: 700 11px var(--display);
    }

    .menu {
        position: fixed;
        z-index: 60;
        display: flex;
        flex-direction: column;
        width: 320px;
        max-height: 70vh;
        overflow-y: auto;
        padding: 4px;
        border: 1px solid var(--line);
        border-radius: 6px;
        background: var(--panel);
        color: var(--text);
        box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
        font-size: 12px;
    }

    .row {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        width: 100%;
        padding: 4px 6px;
        border: none;
        border-left: 2px solid transparent;
        border-radius: 4px;
        background: transparent;
        color: var(--text);
        text-align: left;
        text-transform: none;
        letter-spacing: normal;
    }

    .row:hover:not(:disabled),
    .row:focus-visible {
        background: var(--bg-deep);
    }

    .row.current {
        border-left-color: var(--accent);
    }

    .row.missing {
        opacity: 0.55;
    }

    .row:disabled {
        cursor: default;
    }

    .text {
        display: flex;
        flex: 1;
        flex-direction: column;
        min-width: 0;
    }

    .line {
        display: flex;
        justify-content: space-between;
        gap: 8px;
    }

    .floor-name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-weight: 700;
    }

    .count {
        flex: none;
        color: var(--dim);
        font-size: 11px;
    }

    .asks {
        color: var(--st-question);
        font-weight: 700;
    }

    .floor-path {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--dim);
        font-size: 11px;
    }

    .open-folder .text {
        justify-content: center;
        min-height: 18px;
    }

    hr {
        width: 100%;
        margin: 4px 0;
        border: none;
        border-top: 1px solid var(--line);
    }

    .none-row {
        margin: 4px 8px;
        color: var(--dim);
    }
</style>
