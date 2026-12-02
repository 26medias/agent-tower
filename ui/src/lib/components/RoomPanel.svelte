<script lang="ts">
    // The panel `builtin/office-room` ("Floor view", design note 2): the room of the open floor, or the card of
    // the first start when no floor is open.
    import { store } from "$lib/store.svelte";
    import EmptyOffice from "./EmptyOffice.svelte";
    import OfficeRoom from "./OfficeRoom.svelte";
</script>

<div class="room-panel" data-testid="room-panel">
    {#if !store.floorView && store.ready}
        <EmptyOffice />
    {:else}
        <OfficeRoom />
    {/if}
</div>

<style>
    .room-panel {
        position: relative;
        height: 100%;
        min-height: 0;
        overflow: hidden;
        background: var(--bg);
    }
</style>
