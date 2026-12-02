<script lang="ts">
    // The CLI picker of the Floor Manager (W note 3). A modal, 440 px wide. One radio button for each CLI, with the
    // line that says what that CLI can and cannot read (`pickerLine`). The operator's choice is saved
    // for the floor in the app config. Before the first start the button is `Start`. From the menu of its tab the
    // button is `Save`; with a live session there is also `Save and restart`, with the "Sure?" step.
    import { PICKER_CLIS, firstChoice, pickerLine } from "$lib/floor-manager";
    import { CLI_NAMES } from "$lib/models";
    import { modal } from "$lib/modal";
    import { store } from "$lib/store.svelte";
    import { FLOOR_MANAGER_SLUG, type CliKind } from "$lib/types";
    import ConfirmButton from "./ConfirmButton.svelte";

    const picker = $derived(store.fmPicker);
    // Null `programs`: not loaded yet, so each CLI counts as installed. The core refuses a start of a missing CLI.
    function installed(cli: CliKind): boolean {
        return store.programs === null || store.programs[cli] !== null;
    }
    // The view of the app works when `bwrap` works. `null` until the probe answers.
    const viewWorks = $derived(store.sandboxProbe === null ? null : store.sandboxProbe.state === "works");
    // A CLI that the operator can choose: installed, and not disabled (Codex and OpenCode need the view).
    function available(cli: CliKind): boolean {
        return !pickerLine(cli, viewWorks, installed(cli)).disabled;
    }
    // The first selection: the saved CLI, else the floor default CLI, else Claude.
    let chosen = $state<CliKind>(firstChoice(store.fmPicker?.cli ?? null, store.floorView?.defaults.cli ?? null, available));
    const live = $derived(store.isLive(store.sessionOfEmployee(FLOOR_MANAGER_SLUG)));

    // The view of the app works when `bwrap` works: the probe of the Codex sandbox tells it.
    if (store.sandboxProbe === null) void store.testSandbox(false);

    function close(): void {
        store.fmPicker = null;
    }
</script>

{#if picker}
    <div class="backdrop" role="presentation" use:modal={{ onclose: close }} onclick={(e) => e.target === e.currentTarget && close()}>
        <div class="panel" role="dialog" aria-modal="true" aria-labelledby="fm-picker-title" data-testid="fm-picker" data-mode={picker.mode}>
            <h2 id="fm-picker-title">Which CLI runs the Floor Manager?</h2>
            <div class="choices" role="radiogroup" aria-labelledby="fm-picker-title">
                {#each PICKER_CLIS as cli (cli)}
                    {@const line = pickerLine(cli, viewWorks, installed(cli))}
                    <label class="choice" class:off={line.disabled} data-cli={cli}>
                        <input type="radio" name="fm-cli" value={cli} bind:group={chosen} disabled={line.disabled} data-autofocus={cli === chosen ? "" : undefined} />
                        <span class="texts">
                            <span class="name">{CLI_NAMES[cli]}</span>
                            <span class="line" class:warn={line.warn} data-testid="fm-line">{line.text}</span>
                        </span>
                    </label>
                {/each}
            </div>
            {#if store.sandboxTesting && store.sandboxProbe === null}
                <p class="note">Testing the file system view...</p>
            {/if}
            <p class="note">Saved for this floor. You can change it in the menu of its tab.</p>
            {#if picker.mode === "change" && live}
                <p class="note">It applies at the next start.</p>
            {/if}
            <div class="actions">
                <button type="button" class="ghost" onclick={close}>Cancel</button>
                {#if picker.mode === "start"}
                    <button type="button" class="primary" data-testid="fm-start" disabled={!available(chosen)} onclick={() => store.pickFloorManagerCli(chosen, "start")}>Start</button>
                {:else}
                    {#if live}
                        <ConfirmButton label="Save and restart" disabled={!available(chosen)} onconfirm={() => store.pickFloorManagerCli(chosen, "restart")} />
                    {/if}
                    <button type="button" class="primary" data-testid="fm-save" disabled={!available(chosen)} onclick={() => store.pickFloorManagerCli(chosen, "save")}>Save</button>
                {/if}
            </div>
        </div>
    </div>
{/if}

<style>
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
        width: min(440px, 94vw);
        padding: 16px;
        background: var(--panel);
        border: 1px solid var(--accent);
        border-radius: 8px;
        box-shadow: 0 8px 28px rgba(0, 0, 0, 0.6);
    }

    h2 {
        margin: 0 0 12px;
        font-size: 15px;
    }

    .choices {
        display: flex;
        flex-direction: column;
        gap: 10px;
    }

    .choice {
        display: flex;
        gap: 8px;
        align-items: flex-start;
        cursor: pointer;
    }

    .choice.off {
        cursor: default;
        opacity: 0.6;
    }

    .choice input {
        margin-top: 3px;
    }

    .texts {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .name {
        font-weight: 600;
    }

    .line {
        font-size: 12px;
        color: var(--dim);
    }

    .line.warn {
        color: var(--st-question);
    }

    .note {
        margin: 12px 0 0;
        font-size: 12px;
        color: var(--dim);
    }

    .actions {
        display: flex;
        gap: 8px;
        justify-content: flex-end;
        margin-top: 16px;
    }
</style>
