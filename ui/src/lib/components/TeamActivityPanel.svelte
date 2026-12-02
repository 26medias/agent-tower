<script lang="ts">
    // The panel `builtin/team-activity`. It always shows (design note 4.1): the list scrolls in the panel.
    import TeamActivity from "./TeamActivity.svelte";
</script>

<div class="activity-panel">
    <TeamActivity />
</div>

<style>
    .activity-panel {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-height: 0;
        overflow: hidden;
        padding: 0 10px 8px;
    }
</style>
