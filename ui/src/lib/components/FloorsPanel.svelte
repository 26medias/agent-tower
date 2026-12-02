<script lang="ts">
    // The panel `builtin/floors` (design note 4.2): the "Open folder" form, the "Create one?" form, and the
    // list of floors (with "forget"). The list is always open. This panel and the floor menu are the two
    // places that read `store.openPath` (rule R1): a floor is not a project.
    import { store } from "$lib/store.svelte";
    import BrowseButton from "./BrowseButton.svelte";
    import ConfirmButton from "./ConfirmButton.svelte";

    let pathInput = $state("");
    let createName = $state("");

    function basename(path: string): string {
        const parts = path.split(/[\\/]/).filter((p) => p !== "");
        return parts.length > 0 ? parts[parts.length - 1] : path;
    }

    $effect(() => {
        // Offer the folder name as the default name of a new floor.
        const pending = store.pendingCreate;
        if (pending) createName = basename(pending.path);
    });

    // The error of a bad path shows under the field that the path was typed in (the empty office has its own field).
    const showError = $derived(store.openError?.source === "column");

    async function open(): Promise<void> {
        if (await store.openFloor(pathInput, "column")) pathInput = "";
    }

    async function create(): Promise<void> {
        const pending = store.pendingCreate;
        if (!pending || createName.trim() === "") return;
        if (await store.createFloor(pending.path, createName)) pathInput = "";
    }
</script>

<div class="toolbar" data-testid="floors-panel">
    <form
        class="open"
        onsubmit={(e) => {
            e.preventDefault();
            void open();
        }}
    >
        <label for="floor-path">Open folder</label>
        <div class="line">
            <input
                id="floor-path"
                type="text"
                placeholder="/path/to/project"
                autocomplete="off"
                spellcheck="false"
                aria-invalid={showError ? "true" : undefined}
                aria-describedby={showError ? "floor-path-error" : undefined}
                bind:value={pathInput}
                oninput={() => store.clearOpenError()}
            />
            <BrowseButton
                onpick={(picked) => {
                    pathInput = picked;
                    store.clearOpenError();
                }}
            />
            <button type="submit" class="primary">open</button>
        </div>
        {#if showError && store.openError}
            <!-- The typed path stays in the field, so that the operator can correct it. No "create" is offered. -->
            <p class="error" id="floor-path-error" role="alert" data-testid="open-error">{store.openError.text}</p>
        {/if}
    </form>

    {#if store.pendingCreate && store.floorView}
        <form
            class="create"
            onsubmit={(e) => {
                e.preventDefault();
                void create();
            }}
        >
            <p>
                No floor in <code>{store.pendingCreate.path}</code>. Create one?
            </p>
            <label for="floor-name">Floor name</label>
            <input id="floor-name" type="text" autocomplete="off" bind:value={createName} />
            <div class="line">
                <button type="submit" class="primary" disabled={createName.trim() === ""}>create</button>
                <button type="button" onclick={() => store.cancelCreate()}>cancel</button>
            </div>
        </form>
    {/if}

    <section class="floors" aria-label="Floors">
        <h3>Floors ({store.floors.length})</h3>
        <ul class="list" aria-label="Floors">
            {#each store.floors as floor (floor.path)}
                {@const live = store.liveIn(floor.path)}
                {@const asks = store.questionsIn(floor.path)}
                <li class:open={floor.path === store.openPath} class:missing={floor.missing} data-path={floor.path}>
                    <!-- A click on the row opens the floor. "forget" has its own click. -->
                    <button
                        type="button"
                        class="floor-text ghost"
                        title={floor.missing ? `${floor.path} (the folder is missing)` : `Open ${floor.name ?? basename(floor.path)}\n${floor.path}`}
                        disabled={floor.missing}
                        aria-current={floor.path === store.openPath}
                        data-testid="floor-open"
                        onclick={() => void store.openFloor(floor.path)}
                    >
                        <span class="floor-name">{floor.name ?? basename(floor.path)}</span>
                        <span class="floor-path">{floor.missing ? "missing" : floor.path}</span>
                        {#if !floor.missing && (live > 0 || asks > 0)}
                            <span class="floor-live" data-testid="floor-live">
                                {live} live{#if asks > 0}, <span class="floor-asks">{asks} {asks === 1 ? "asks" : "ask"}</span>{/if}
                            </span>
                        {/if}
                    </button>
                    <ConfirmButton
                        class="ghost"
                        label="forget"
                        confirmLabel="sure?"
                        title="Forget this floor (no file is deleted)"
                        onconfirm={() => store.forgetFloor(floor.path)}
                    />
                </li>
            {:else}
                <li class="none">No floor yet.</li>
            {/each}
        </ul>
    </section>

</div>

<style>
    .toolbar {
        display: flex;
        flex-direction: column;
        gap: 8px;
        height: 100%;
        min-height: 0;
        overflow-y: auto;
        padding: 8px 12px 10px;
        background: var(--panel);
    }

    h3 {
        margin: 0;
        color: var(--dim);
        font-size: 11px;
        letter-spacing: 0.12em;
    }

    form {
        display: flex;
        flex-direction: column;
        gap: 4px;
    }

    label {
        font-size: 11px;
        color: var(--dim);
        text-transform: uppercase;
        letter-spacing: 0.1em;
    }

    .line {
        display: flex;
        gap: 4px;
    }

    .line input {
        flex: 1;
    }

    .create {
        padding: 6px;
        border: 1px solid var(--accent);
        border-radius: 6px;
        background: var(--bg-deep);
    }

    .create p {
        margin: 0;
        overflow-wrap: anywhere;
    }

    code {
        color: var(--accent);
    }

    .error {
        margin: 0;
        color: var(--danger);
        font-size: 12px;
        overflow-wrap: anywhere;
        user-select: text;
    }

    .floors {
        font-size: 12px;
    }

    .list {
        list-style: none;
        margin: 4px 0 0;
        padding: 0;
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .list li {
        display: flex;
        align-items: center;
        gap: 4px;
        padding: 1px 4px;
        border: 1px solid transparent;
        border-radius: 6px;
    }

    .list li.open {
        border-color: var(--accent);
    }

    .list li.missing .floor-name {
        color: var(--dim);
    }

    .floor-text {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        padding: 1px 4px;
        text-align: left;
        text-transform: none;
        color: var(--text);
    }

    .floor-text:disabled {
        opacity: 1;
        cursor: default;
    }

    .floor-live {
        color: var(--dim);
        font-size: 11px;
    }

    .floor-asks {
        color: var(--st-question);
        font-weight: 700;
    }

    .floor-name {
        font-weight: 700;
    }

    .floor-path {
        max-width: 100%;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--dim);
        font-size: 11px;
    }

    .none {
        color: var(--dim);
    }
</style>
