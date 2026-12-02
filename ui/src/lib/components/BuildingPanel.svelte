<script lang="ts">
    // The panel `builtin/building`: the building of the known floors. The first floor is at the bottom, so the
    // building sits at the bottom of the panel. A tall building scrolls.
    import { tick } from "svelte";
    import { buildingScale } from "$lib/sizes";
    import { store } from "$lib/store.svelte";
    import Building from "./Building.svelte";

    let scroller: HTMLDivElement;
    let areaW = $state(0);
    let areaH = $state(0);
    const scale = $derived(buildingScale(areaW - 16, areaH, store.floors.length));

    $effect(() => {
        // A tall building scrolls. Start at the bottom, where the first floor is.
        void store.floors.length;
        void tick().then(() => {
            if (scroller) scroller.scrollTop = scroller.scrollHeight;
        });
    });
</script>

<div class="scroll" data-testid="building-panel" bind:this={scroller} bind:clientWidth={areaW} bind:clientHeight={areaH}>
    <div class="tower">
        <Building {scale} />
    </div>
</div>

<style>
    .scroll {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-height: 0;
        overflow-y: auto;
        scrollbar-gutter: stable;
        padding: 0 8px;
        background: var(--panel);
    }

    .tower {
        /* At the bottom of the panel, centred in the width. */
        margin: auto auto 0;
    }
</style>
