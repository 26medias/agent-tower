<script lang="ts">
    // The menu `Layout ▾` of the app bar (design note `docs/design/v1-layout-mods-theme.md` 4.6, D8), 260 px wide.
    //   - A row for each layout of `layouts_list`. `●` marks the active one. `changed` (--dim) when a changed copy
    //     exists, `changed on disk` (--st-question) when the source changed after the copy. A click applies it at once.
    //   - `Edit layout   Ctrl+Shift+L` starts the edit mode.
    //   - `Save as a new layout...` asks for a title in a small dialog. The line under the field shows the file name.
    //   - `Reset "<layout>"` deletes the changed copy of the active layout ("Sure?" pattern of ConfirmButton). It is
    //     disabled when the layout has no change.
    //   - `Remove "<layout>"` deletes the file of the active layout when it is a user layout (texts E5). Built-in
    //     layouts cannot be removed. (M1.6b moves it to the tab Layouts of the Mods window, with `Manage layouts...`.)
    // Spec 11.4 rule 10: the menu notes at its pointer-down whether the terminal had the focus, and gives it back
    // after a switch, a reset, a removal, a save, and after the edit mode that it starts.
    // Keys: Up and Down move, Enter picks, Esc closes.
    import { tick } from "svelte";
    import { editMode } from "$lib/edit-mode.svelte";
    import { layoutHost } from "$lib/layout-host.svelte";
    import { NO_LETTER, freeName, nameFromTitle } from "$lib/layout-names";
    import { modal } from "$lib/modal";
    import type { LayoutEntry } from "$lib/types";
    import ConfirmButton from "./ConfirmButton.svelte";

    let open = $state(false);
    let button = $state<HTMLButtonElement | null>(null);
    let menu = $state<HTMLDivElement | null>(null);
    let place = $state({ left: 0, top: 0 });
    /** The terminal had the focus before the gesture that opened the menu. */
    let hadFocus = false;

    // The dialog of "Save as a new layout...".
    let saving = $state(false);
    let title = $state("");
    let saveError = $state<string | null>(null);
    let busy = $state(false);
    const fileName = $derived.by(() => {
        const base = nameFromTitle(title);
        return base === "" ? "" : freeName(base, layoutHost.layouts.map((l) => l.name));
    });

    const active = $derived(layoutHost.entry);
    const activeTitle = $derived(active ? layoutHost.titleOf(active) : layoutHost.name);

    function items(): HTMLButtonElement[] {
        return menu ? [...menu.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")] : [];
    }

    async function show(): Promise<void> {
        if (!button) return;
        hadFocus = layoutHost.focusBefore();
        void layoutHost.refreshList();
        const r = button.getBoundingClientRect();
        place = { left: Math.max(4, Math.min(r.right - 260, window.innerWidth - 264)), top: r.bottom + 2 };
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
            close(!hadFocus);
            if (hadFocus) layoutHost.giveFocusBack();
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

    function pick(entry: LayoutEntry): void {
        close(false);
        if (entry.name === layoutHost.name) {
            if (hadFocus) layoutHost.giveFocusBack();
            return;
        }
        void layoutHost.switchTo(entry.name, hadFocus);
    }

    function edit(): void {
        close(false);
        editMode.enter(hadFocus);
    }

    function reset(): void {
        close(false);
        void layoutHost.resetActive(hadFocus);
    }

    function remove(): void {
        close(false);
        void layoutHost.removeActive(hadFocus);
    }

    function startSave(): void {
        close(false);
        title = "";
        saveError = null;
        saving = true;
    }

    function stopSave(): void {
        saving = false;
    }

    async function save(e: SubmitEvent): Promise<void> {
        e.preventDefault();
        if (busy) return;
        if (fileName === "") {
            saveError = NO_LETTER;
            return;
        }
        busy = true;
        // The focus goes back after the dialog closes: while it is open the modal owns the focus.
        const error = await layoutHost.saveAs(title, false);
        busy = false;
        if (error) {
            saveError = error;
            return;
        }
        saving = false;
        if (hadFocus) {
            await tick();
            layoutHost.giveFocusBack();
        }
    }
</script>

<svelte:window onpointerdown={onWindowDown} onresize={() => open && close(false)} />

<button
    type="button"
    class="ghost layout-button"
    bind:this={button}
    aria-haspopup="menu"
    aria-expanded={open}
    data-testid="layout-menu"
    title={open ? undefined : `Layout: ${activeTitle}`}
    onclick={() => (open ? close(false) : void show())}
>
    <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
        <path fill="none" stroke="currentColor" stroke-width="1.6" d="M1.8 2.8h12.4v10.4H1.8zM6.2 2.8v10.4M6.2 8h8" />
    </svg>
    <span class="label">Layout</span>
    <span class="caret" aria-hidden="true">▾</span>
</button>

{#if open}
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div
        class="menu"
        role="menu"
        aria-label="Layouts"
        tabindex="-1"
        data-testid="layout-menu-list"
        bind:this={menu}
        style:left="{place.left}px"
        style:top="{place.top}px"
        onkeydown={onMenuKey}
    >
        {#each layoutHost.layouts as entry (entry.name)}
            {@const current = entry.name === layoutHost.name}
            <button
                type="button"
                role="menuitemradio"
                aria-checked={current}
                class="row"
                class:current
                disabled={!entry.valid}
                data-current={current}
                data-layout={entry.name}
                data-testid="layout-row"
                title={entry.valid ? (entry.path ?? `${layoutHost.titleOf(entry)} (built in)`) : (entry.error ?? "")}
                onclick={() => pick(entry)}
            >
                <span class="dot" aria-hidden="true">{current ? "●" : ""}</span>
                <span class="name">{layoutHost.titleOf(entry)}</span>
                {#if entry.sourceChanged}
                    <span class="state disk" data-testid="layout-state">changed on disk</span>
                {:else if entry.changed}
                    <span class="state" data-testid="layout-state">changed</span>
                {:else if !entry.valid}
                    <span class="state">not valid</span>
                {/if}
            </button>
        {/each}
        <hr />
        <button type="button" role="menuitem" class="row" data-testid="layout-edit" onclick={edit}>
            <span class="dot" aria-hidden="true"></span>
            <span class="name">Edit layout</span>
            <span class="state">Ctrl+Shift+L</span>
        </button>
        <button type="button" role="menuitem" class="row" data-testid="layout-save-as" onclick={startSave}>
            <span class="dot" aria-hidden="true"></span>
            <span class="name">Save as a new layout...</span>
        </button>
        <ConfirmButton
            class="row confirm"
            role="menuitem"
            data-testid="layout-reset"
            label={`Reset "${activeTitle}"`}
            confirmLabel={`Reset "${activeTitle}"? Click again`}
            title={active?.changed ? "Delete your changes to this layout. Its source applies again." : "This layout has no change."}
            disabled={!active?.changed}
            onconfirm={reset}
        />
        {#if active?.origin === "user"}
            <ConfirmButton
                class="row confirm"
                role="menuitem"
                data-testid="layout-remove"
                label={`Remove "${activeTitle}"`}
                confirmLabel={`Remove "${activeTitle}"? Click again`}
                title="This deletes the layout file and your changes to it."
                onconfirm={remove}
            />
        {/if}
    </div>
{/if}

{#if saving}
    <div class="backdrop" role="presentation" use:modal={{ onclose: stopSave }} onclick={(e) => e.target === e.currentTarget && stopSave()}>
        <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
        <form class="panel" role="dialog" aria-modal="true" aria-labelledby="save-as-title" data-testid="save-as-dialog" onsubmit={save}>
            <h2 id="save-as-title">Save as a new layout</h2>
            <label>
                <span>Title</span>
                <input type="text" bind:value={title} maxlength="80" data-testid="save-as-title" oninput={() => (saveError = null)} />
            </label>
            {#if saveError}
                <p class="error" role="alert" data-testid="save-as-error">{saveError}</p>
            {:else if fileName !== ""}
                <p class="file" data-testid="save-as-file">File: layouts/{fileName}.json</p>
            {:else}
                <p class="file">&nbsp;</p>
            {/if}
            <div class="buttons">
                <button type="button" class="ghost" onclick={stopSave}>Cancel</button>
                <button type="submit" class="primary" disabled={busy} data-testid="save-as-save">Save</button>
            </div>
        </form>
    </div>
{/if}

<style>
    .layout-button {
        display: inline-flex;
        flex: none;
        align-items: center;
        gap: 4px;
        margin-left: auto;
        padding: 1px 6px;
        color: inherit;
    }

    .caret {
        font-size: 11px;
        opacity: 0.8;
    }

    /* A narrow window: the button shows its icon only. The text is in the tooltip. */
    @media (max-width: 899px) {
        .layout-button .label {
            display: none;
        }
    }

    .menu {
        position: fixed;
        z-index: 60;
        display: flex;
        flex-direction: column;
        width: 260px;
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

    .row,
    .menu :global(.row.confirm) {
        display: flex;
        align-items: center;
        gap: 6px;
        width: 100%;
        padding: 5px 6px;
        border: none;
        border-radius: 4px;
        background: transparent;
        color: var(--text);
        text-align: left;
        text-transform: none;
        letter-spacing: normal;
        font-size: 12px;
    }

    .menu :global(.row.confirm) {
        padding-left: 24px;
    }

    .row:hover:not(:disabled),
    .row:focus-visible,
    .menu :global(.row.confirm:hover:not(:disabled)),
    .menu :global(.row.confirm:focus-visible) {
        background: var(--bg-deep);
    }

    .row:disabled,
    .menu :global(.row.confirm:disabled) {
        cursor: default;
        opacity: 0.5;
    }

    .menu :global(.row.confirm.armed) {
        color: var(--danger);
    }

    .dot {
        flex: none;
        width: 12px;
        color: var(--accent);
        font-size: 10px;
    }

    .name {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .current .name {
        font-weight: 700;
    }

    .state {
        flex: none;
        color: var(--dim);
        font-size: 11px;
    }

    .state.disk {
        color: var(--st-question);
    }

    hr {
        width: 100%;
        margin: 4px 0;
        border: none;
        border-top: 1px solid var(--line);
    }

    .backdrop {
        position: fixed;
        inset: 0;
        z-index: 40;
        display: flex;
        align-items: center;
        justify-content: center;
        background: rgba(6, 10, 18, 0.75);
    }

    .panel {
        display: flex;
        flex-direction: column;
        gap: 8px;
        width: min(360px, 94vw);
        padding: 16px;
        background: var(--panel);
        border: 1px solid var(--accent);
        border-radius: 8px;
        box-shadow: 0 8px 28px rgba(0, 0, 0, 0.6);
    }

    h2 {
        margin: 0 0 4px;
        font-size: 15px;
    }

    label {
        display: flex;
        flex-direction: column;
        gap: 4px;
        font-size: 12px;
    }

    .file,
    .error {
        margin: 0;
        min-height: 14px;
        font: 11px var(--mono);
        color: var(--dim);
    }

    .error {
        color: var(--danger);
        font-family: inherit;
    }

    .buttons {
        display: flex;
        justify-content: flex-end;
        gap: 8px;
    }
</style>
