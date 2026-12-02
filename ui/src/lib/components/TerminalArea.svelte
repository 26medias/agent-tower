<script lang="ts">
    import { terminalLine } from "$lib/floor-manager";
    import { store } from "$lib/store.svelte";
    import { FLOOR_MANAGER_SLUG } from "$lib/types";
    import TerminalPane from "./TerminalPane.svelte";

    // The line above the terminal of the Floor Manager (W note 3). Before the projects of Part B, the team that it edits
    // is the team of the floor, so the line names the floor.
    const fm = $derived(store.tabs.find((t) => t.sessionId === store.activeId && t.slug === FLOOR_MANAGER_SLUG) ?? null);
    const fmLine = $derived(fm ? terminalLine(fm.cli, fm.status, store.fmTurned[fm.sessionId] === true, store.floorView?.name ?? "this floor") : null);
</script>

<div class="area" class:with-line={fmLine !== null} data-testid="terminal-area">
    {#if fmLine}
        <p class="fm-line" class:warn={fmLine.warn} data-testid="fm-terminal-line">{fmLine.text}</p>
    {/if}
    <div class="stack">
        {#each store.allTabSessions as s (s.sessionId)}
            {@const who = store.describeSession(s)}
            <TerminalPane
                sessionId={s.sessionId}
                live={s.status !== "stopped"}
                active={s.sessionId === store.activeId && s.path === store.openPath}
                status={s.status}
                cli={who.cli}
                name={who.name}
            />
        {/each}
        {#if !store.activeId}
            <div class="empty">
                <p>No session open.</p>
                <p class="dim">Click a character, then press "start".</p>
            </div>
        {/if}
    </div>
</div>

<style>
    .area {
        min-height: 0;
        padding: 6px;
        background: var(--bg-deep);
    }

    .stack {
        position: relative;
        height: 100%;
    }

    .area.with-line .stack {
        height: calc(100% - 24px);
    }

    .fm-line {
        height: 24px;
        margin: 0;
        overflow: hidden;
        font-size: 12px;
        line-height: 24px;
        color: var(--dim);
        white-space: nowrap;
        text-overflow: ellipsis;
    }

    .fm-line.warn {
        color: var(--st-question);
    }

    .empty {
        position: absolute;
        inset: 0;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        color: var(--dim);
    }

    .empty p {
        margin: 2px;
    }

    .dim {
        font-size: 12px;
    }
</style>
