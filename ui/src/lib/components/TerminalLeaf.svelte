<script lang="ts">
    // The core leaf `{"core": "terminal"}` of a layout (docs/spec.md 11.3): the session tabs, the terminal of each
    // session, and the debug paste bar. The host mounts it one time and never again (spec 11.4 rule 4).
    import { store } from "$lib/store.svelte";
    import DebugPaste from "./DebugPaste.svelte";
    import Tabs from "./Tabs.svelte";
    import TerminalArea from "./TerminalArea.svelte";
</script>

<div class="terminal-leaf" data-testid="terminal-leaf">
    <Tabs />
    <TerminalArea />
    {#if store.debugVisible}
        <DebugPaste />
    {/if}
</div>

<style>
    .terminal-leaf {
        display: grid;
        grid-template-rows: auto minmax(0, 1fr) auto;
        height: 100%;
        min-width: 0;
        min-height: 0;
    }
</style>
