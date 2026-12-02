<script lang="ts">
    // The panel `builtin/office-header` ("Floor", design note 4.1): the logo, the description and the buttons of
    // the open floor.
    import OfficeHeader from "./OfficeHeader.svelte";
</script>

<div class="header-panel" data-testid="office-header-panel">
    <OfficeHeader />
</div>

<style>
    .header-panel {
        height: 100%;
        min-height: 0;
        overflow-y: auto;
        padding: 8px 10px;
    }
</style>
