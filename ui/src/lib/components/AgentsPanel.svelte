<script lang="ts">
    // The panel `builtin/agents` (design note 4.3): a title row, the employee bar at a fixed place, and the
    // roster under it. Only the roster scrolls. "<n> asks" scrolls the roster to the first employee that asks
    // or needs the operator, and selects it.
    import { store } from "$lib/store.svelte";
    import type { Employee } from "$lib/types";
    import EmployeeBar from "./EmployeeBar.svelte";
    import Roster from "./Roster.svelte";

    let { onedit, onadd }: { onedit: (employee: Employee) => void; onadd: () => void } = $props();

    let list = $state<HTMLElement | null>(null);
    const employees = $derived(store.orderedEmployees);
    const asking = $derived(
        employees.filter((e) => store.sessionOfEmployee(e.slug)?.status === "question" || store.requestOf(e.slug) !== undefined),
    );

    function goFirst(): void {
        const first = asking[0];
        if (!first) return;
        store.selectEmployee(first.slug);
        list?.querySelector(`[data-slug="${first.slug}"]`)?.scrollIntoView({ block: "nearest" });
    }
</script>

<section class="agents" aria-label="Agents" data-testid="agents-panel">
    <header class="title">
        <h3>Agents <span class="n">{employees.length}</span></h3>
        {#if asking.length > 0}
            <button type="button" class="ghost asks" data-testid="agents-asks" onclick={goFirst}>
                {asking.length} {asking.length === 1 ? "asks" : "ask"}
            </button>
        {/if}
    </header>
    {#if store.floorView}
        <div class="bar-place"><EmployeeBar {onedit} /></div>
    {/if}
    <div class="list" bind:this={list}><Roster {onadd} /></div>
</section>

<style>
    .agents {
        display: flex;
        flex-direction: column;
        gap: 6px;
        height: 100%;
        min-height: 0;
        padding: 0 10px 8px;
    }

    .title {
        display: flex;
        flex: none;
        align-items: center;
        justify-content: space-between;
        height: 24px;
    }

    h3 {
        color: var(--dim);
        font-size: 11px;
        letter-spacing: 0.1em;
    }

    .n {
        margin-left: 4px;
        color: var(--text);
    }

    .asks {
        padding: 0 4px;
        color: var(--st-question);
        font-size: 11px;
        font-weight: 700;
        text-transform: none;
        letter-spacing: normal;
    }

    .bar-place {
        flex: none;
        min-height: 56px;
    }

    .list {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
    }
</style>
