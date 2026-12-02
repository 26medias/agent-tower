<script lang="ts">
    // The panel catalog of the edit mode (design note 5.7). A drawer at the right of the window, 320 px wide, over the
    // layout. It stays open until `×` or `Done`. The layout stays in view and takes drops.
    // In M1 and M2 it has only the group "AGENT TOWER": the built-in panels. `Add`, or a drop of a card, adds the panel.
    // A built-in panel has no `place` hint, so `Add` uses the default `right`: a new stack at the right window edge.
    // A click on a card that is "in the layout" flashes that panel.
    import { editMode } from "$lib/edit-mode.svelte";
    import { layoutHost } from "$lib/layout-host.svelte";
    import { panelDrag } from "$lib/panel-drag.svelte";
    import { PANELS, panelIcon } from "$lib/panel-titles";
    import { store } from "$lib/store.svelte";

    let search = $state("");

    const cards = $derived(
        Object.entries(PANELS)
            .map(([panel, info]) => ({ panel, title: info.title, placed: layoutHost.pathOf(panel) !== undefined }))
            .filter((c) => {
                const q = search.trim().toLowerCase();
                return q === "" || c.title.toLowerCase().includes(q) || "agent tower".includes(q);
            }),
    );

    function add(panel: string, title: string): void {
        if (!editMode.add(panel, { kind: "edge", side: "right" })) store.toast(`${title} cannot go into the layout now.`);
    }

    function show(panel: string): void {
        layoutHost.reveal(panel);
        editMode.showFlash(panel);
    }
</script>

<aside class="catalog" data-testid="panel-catalog" aria-label="Add a panel">
    <div class="head">
        <h2>Add a panel</h2>
        <button type="button" class="ghost close" aria-label="Close" title="Close" onclick={() => (editMode.catalogOpen = false)}>×</button>
    </div>
    <input type="search" class="search" placeholder="Search panels" aria-label="Search panels" bind:value={search} data-testid="catalog-search" />

    {#if cards.length === 0}
        <p class="none" data-testid="catalog-none">No panel has this name.</p>
    {:else}
        <h3 class="group">Agent Tower</h3>
        <ul class="cards">
            {#each cards as card (card.panel)}
                <li>
                <div
                    class="card"
                    class:placed={card.placed}
                    data-testid="catalog-card"
                    data-panel={card.panel}
                    title={card.placed ? `${card.title} is in the layout. Click to show it.` : `Drag ${card.title} to a place in the layout, or click Add.`}
                    onpointerdown={(e) => {
                        if ((e.target as HTMLElement).closest("button")) return;
                        if (card.placed) {
                            // A placed card is not dragged. A press on it selects no text (rule 12); the click still runs.
                            e.preventDefault();
                            return;
                        }
                        panelDrag.down(e, { kind: "add", panel: card.panel }, card.title);
                    }}
                    onpointermove={(e) => panelDrag.move(e)}
                    onpointerup={(e) => panelDrag.up(e)}
                    onpointercancel={() => panelDrag.cancel()}
                    onlostpointercapture={() => panelDrag.cancel()}
                    onclick={() => {
                        if (card.placed) show(card.panel);
                    }}
                    onkeydown={(e) => {
                        if (e.key !== "Enter") return;
                        e.preventDefault();
                        if (card.placed) show(card.panel);
                        else add(card.panel, card.title);
                    }}
                    role="button"
                    tabindex="0"
                >
                    <img src={panelIcon(card.panel, 32)} alt="" width="32" height="32" />
                    <span class="title">{card.title}</span>
                    {#if card.placed}
                        <span class="state">in the layout</span>
                    {:else}
                        <button type="button" class="add" data-testid="catalog-add" onclick={() => add(card.panel, card.title)}>Add</button>
                    {/if}
                </div>
                </li>
            {/each}
        </ul>
    {/if}
</aside>

<style>
    .catalog {
        position: fixed;
        z-index: 24;
        top: var(--strip-h);
        right: 0;
        bottom: 0;
        width: 320px;
        max-width: 100vw;
        display: flex;
        flex-direction: column;
        gap: 10px;
        padding: 12px;
        overflow-y: auto;
        background: var(--panel);
        border-left: 1px solid var(--line);
        box-shadow: -8px 0 20px rgba(0, 0, 0, 0.4);
    }

    .head {
        display: flex;
        align-items: center;
        justify-content: space-between;
    }

    h2 {
        margin: 0;
        font: 700 13px var(--display);
        letter-spacing: 0.12em;
        text-transform: uppercase;
    }

    .close {
        width: 24px;
        height: 24px;
        padding: 0;
    }

    .group {
        margin: 4px 0 0;
        color: var(--dim);
        font-size: 11px;
        letter-spacing: 0.1em;
        text-transform: uppercase;
    }

    .cards {
        display: flex;
        flex-direction: column;
        gap: 6px;
        margin: 0;
        padding: 0;
        list-style: none;
    }

    .card {
        display: flex;
        align-items: center;
        gap: 10px;
        height: 56px;
        padding: 0 10px;
        border: 1px solid var(--line);
        border-radius: 6px;
        background: var(--bg-deep);
        cursor: grab;
        touch-action: none;
    }

    .card.placed {
        cursor: pointer;
    }

    .card img {
        image-rendering: pixelated;
    }

    .title {
        flex: 1;
        min-width: 0;
    }

    .state,
    .none {
        color: var(--dim);
        font-size: 12px;
    }
</style>
