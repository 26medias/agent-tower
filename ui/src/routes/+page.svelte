<script lang="ts">
    import { onDestroy, onMount } from "svelte";
    import EmployeeForm from "$lib/components/EmployeeForm.svelte";
    import LayoutHost from "$lib/components/LayoutHost.svelte";
    import PanelCatalog from "$lib/components/PanelCatalog.svelte";
    import { editMode } from "$lib/edit-mode.svelte";
    import { isTextField } from "$lib/focus";
    import { modalOpen } from "$lib/modal";
    import { panelDrag } from "$lib/panel-drag.svelte";
    import SettingsPanel from "$lib/components/SettingsPanel.svelte";
    import QuestionDialog from "$lib/components/QuestionDialog.svelte";
    import FloorManagerPicker from "$lib/components/FloorManagerPicker.svelte";
    import TaskReader from "$lib/components/TaskReader.svelte";
    import Toasts from "$lib/components/Toasts.svelte";
    import TopStrip from "$lib/components/TopStrip.svelte";
    import { setWindowTitle } from "$lib/ipc";
    import { store } from "$lib/store.svelte";
    import type { Employee } from "$lib/types";

    // `undefined`: no form. `null`: the form for a new employee.
    let form = $state<Employee | null | undefined>(undefined);

    onMount(() => {
        void store.init();
    });

    onDestroy(() => store.dispose());

    // The window title shows how many sessions ask a question: "(2) Agent Tower".
    $effect(() => {
        void setWindowTitle(store.windowTitle);
    });

    // Ctrl+Shift+D shows or hides the debug paste bar. The capture phase keeps the key from the
    // terminal: xterm would send it to the CLI as a control character.
    function onKeyCapture(e: KeyboardEvent): void {
        if (e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "d") {
            e.preventDefault();
            e.stopPropagation();
            store.setDebugVisible(!store.debugVisible);
        }
        // Ctrl+Shift+Q opens the question dialog (W note 1.1). The capture phase keeps the key from the terminal.
        if (e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "q") {
            e.preventDefault();
            e.stopPropagation();
            store.openQuestionDialog();
        }
        // Ctrl+Shift+L starts or ends the edit mode of the layout (design note 9; the end is `Done`).
        if (e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "l") {
            e.preventDefault();
            e.stopPropagation();
            if (editMode.on) editMode.done();
            else if (!modalOpen()) editMode.enter();
            return;
        }
        if (editMode.on && !modalOpen()) editKey(e);
        // Ctrl+Shift+M opens the tab of the Floor Manager, or starts it (W note 3).
        if (e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "m") {
            e.preventDefault();
            e.stopPropagation();
            if (store.floorView && store.floorView.description) void store.openFloorManager();
        }
    }

    // The keys of the edit mode (design note 9). In the mode the terminal is inert, so no key goes to the CLI. A key in
    // a text field (the search of the catalog) stays there. `Esc` with a panel picked up is for the layout host.
    function editKey(e: KeyboardEvent): void {
        const inField = document.activeElement instanceof Element && isTextField(document.activeElement);
        const ctrl = e.ctrlKey && !e.altKey && !e.metaKey;
        if (e.key === "Escape") {
            if (editMode.picked) return;
            e.preventDefault();
            e.stopPropagation();
            // A drag that runs is cancelled first; the next Esc cancels the mode.
            if (panelDrag.current) panelDrag.cancel();
            else editMode.cancel();
        } else if (ctrl && !inField && e.key.toLowerCase() === "z") {
            e.preventDefault();
            e.stopPropagation();
            if (e.shiftKey) editMode.redo();
            else editMode.undo();
        }
    }
</script>

<svelte:head>
    <title>{store.windowTitle}</title>
</svelte:head>

<svelte:window onkeydowncapture={onKeyCapture} />

<TopStrip />
<!-- The layout host draws the active layout under the app bar (docs/spec.md 11.4). -->
<LayoutHost onedit={(emp) => (form = emp)} onadd={() => (form = null)} />

{#if editMode.on && editMode.catalogOpen}
    <PanelCatalog />
{/if}

<Toasts />

{#if store.reader !== null}
    <TaskReader />
{/if}

{#if store.fmPicker !== null}
    <FloorManagerPicker />
{/if}

{#if store.questionDialogOpen}
    <QuestionDialog onclose={() => store.closeQuestionDialog()} />
{/if}

{#if store.settingsOpen}
    <SettingsPanel onclose={() => (store.settingsOpen = false)} />
{/if}

{#if form !== undefined}
    {#key form?.slug ?? "new"}
        <EmployeeForm employee={form} onclose={() => (form = undefined)} />
    {/key}
{/if}
