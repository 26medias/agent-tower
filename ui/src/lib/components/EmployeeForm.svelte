<script lang="ts">
    import { onMount, untrack } from "svelte";
    import {
        afterCliChange,
        afterModelChange,
        defaultModelFor,
        effortChoices,
        effortList,
        floorDefaultLabel,
        listFor,
        modelChoices,
    } from "$lib/models";
    import { modal } from "$lib/modal";
    import ActionError from "./ActionError.svelte";
    import ConfirmButton from "./ConfirmButton.svelte";
    import { OPENCODE_POLICY_HELP, POLICY_IDS, POLICY_INFO, defaultManager } from "$lib/policies";
    import { isValidSlug, slugify, uniqueSlug } from "$lib/slug";
    import { store } from "$lib/store.svelte";
    import type { CliKind, Employee, Policy } from "$lib/types";

    let { employee, onclose }: { employee: Employee | null; onclose: () => void } = $props();

    // The form edits a copy. The parent re-creates the form when it needs another employee.
    const initial = untrack(() => employee);
    const editing = initial !== null;
    const taken = (store.floorView?.employees ?? []).map((e) => e.slug);

    let name = $state(initial?.name ?? "");
    let role = $state(initial?.role ?? "Engineer");
    // A new employee reports to the Project Manager (else the CEO) by default.
    let manager = $state<string>(initial ? (initial.manager ?? "") : defaultManager(store.floorView?.employees ?? []));
    let cli = $state<CliKind>(initial?.cli ?? "claude");
    let model = $state(initial?.model ?? "");
    let effort = $state(initial?.effort ?? "");
    let codeMode = $state(initial?.codeMode ?? false);
    // The online tools of the account (W spec C.6, W note 2.1). Off by default; not checked yet for OpenCode.
    let accountTools = $state(initial?.accountTools ?? false);
    let policy = $state<Policy>(initial?.policy ?? "read_only");
    let roleText = $state(initial?.roleText ?? "");
    let busy = $state(false);

    // A new employee gets the slug from the name. An existing slug never changes.
    const slug = $derived(editing ? initial.slug : uniqueSlug(slugify(name), taken));
    const managers = $derived((store.floorView?.employees ?? []).filter((e) => e.slug !== slug));
    // The model select shows the list of the selected CLI. The effort select shows the efforts of
    // the selected model, or of the floor default model when the model is "floor default".
    const defaults = $derived(store.floorView?.defaults ?? null);
    const list = $derived(listFor(store.models, cli));
    const fallbackModel = $derived(defaultModelFor(defaults, cli));
    const modelOptions = $derived(modelChoices(list, model));
    const effortOptions = $derived(effortChoices(effortList(list, model, fallbackModel, cli), effort));
    // The texts of the setting follow the CLI of the form (W note 2.1).
    const shownName = $derived(name.trim() === "" ? "this employee" : name.trim());
    const accountToolsHelp = $derived(
        cli === "claude"
            ? `Lets ${shownName} use the connectors of your claude.ai account (mail, documents, calendars). They act outside the floor, and Agent Tower does not check them.`
            : cli === "codex"
              ? `Lets ${shownName} use the plugins and apps of your ChatGPT account. They act outside the floor, and Agent Tower does not check them. While it is off, a plugin of your own Codex config stays on only with the line \`enabled = true\`.`
              : "Not checked yet for OpenCode.",
    );
    // The changes that the Floor Manager proposed for this employee wait for the operator (W note 3, test R-6, T-123).
    const proposal = $derived(editing ? ((store.floorView?.proposals ?? []).find((p) => p.slug === slug) ?? null) : null);
    /** The name of an employee for the proposal box, "no manager" for null. */
    function personName(who: string | null): string {
        if (who === null) return "no manager";
        return (store.floorView?.employees ?? []).find((e) => e.slug === who)?.name ?? who;
    }

    async function answerProposal(accept: boolean): Promise<void> {
        const raise = proposal;
        if (!raise || busy || store.gone) return;
        busy = true;
        const done = await store.answerProposal(slug, accept);
        busy = false;
        // The form keeps its copy: after "Accept" it shows the accepted values, so a later "save" keeps them.
        if (done && accept) {
            if (raise.permission) policy = raise.permission.to;
            if (raise.accountTools && cli !== "opencode") accountTools = true;
            if (raise.manager) manager = raise.manager.to ?? "";
            if (raise.roleText != null) roleText = raise.roleText;
        }
    }

    // A live session keeps the value of its start: the change applies at the next start.
    const live = $derived(
        editing && (store.floorView?.sessions ?? []).some((s) => s.slug === slug && s.status !== "stopped"),
    );

    onMount(() => {
        // The Codex file can change while the app runs: read the lists again.
        void store.loadModels();
    });

    function changeCli(value: CliKind): void {
        cli = value;
        // "Code Mode" is a Claude option. Another CLI has it off.
        if (value !== "claude") codeMode = false;
        const next = defaultModelFor(defaults, value);
        const fixed = afterCliChange(listFor(store.models, value), model, effort, next, value);
        model = fixed.model;
        effort = fixed.effort;
    }

    function changeModel(value: string): void {
        model = value;
        effort = afterModelChange(list, value, effort, fallbackModel, cli);
    }

    // What blocks the button, as text. The operator reads it next to the button and under the field.
    const nameProblem = $derived(
        name.trim() === "" ? "Write a name." : !isValidSlug(slug) ? "The name needs at least one letter or digit." : null,
    );
    const roleProblem = $derived(role.trim() === "" ? "Write a role." : null);
    const valid = $derived(nameProblem === null && roleProblem === null);
    const blocked = $derived(nameProblem ?? roleProblem);

    // A name that is used twice is allowed, but tabs and tags then look alike.
    const sameName = $derived(
        name.trim() === ""
            ? null
            : ((store.floorView?.employees ?? []).find(
                  (e) => e.slug !== slug && e.name.trim().toLowerCase() === name.trim().toLowerCase(),
              ) ?? null),
    );
    const noInstructions = $derived(roleText.trim() === "");

    async function submit(): Promise<void> {
        if (!valid || busy || store.gone) return;
        busy = true;
        const saved = await store.saveEmployee({
            slug,
            name: name.trim(),
            role: role.trim(),
            manager: manager === "" ? null : manager,
            cli,
            model: model === "" ? null : model,
            effort: effort === "" ? null : effort,
            codeMode: cli === "claude" && codeMode,
            accountTools: cli !== "opencode" && accountTools,
            // A staff position (W note 4) stays one: the form has no field for it.
            staff: initial?.staff ?? false,
            policy,
            roleText,
        });
        busy = false;
        if (saved) onclose();
    }
</script>

<div class="backdrop" role="presentation" use:modal={{ onclose }} onclick={(e) => e.target === e.currentTarget && onclose()}>
    <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
    <form
        class="panel"
        role="dialog"
        aria-modal="true"
        aria-label={editing ? "Edit employee" : "Add employee"}
        onsubmit={(e) => {
            e.preventDefault();
            void submit();
        }}
    >
        <h2>{editing ? "Edit employee" : "Add employee"}</h2>

        {#if proposal}
            <div class="proposal" role="group" aria-label="Proposal of the Floor Manager" data-testid="proposal">
                {#if proposal.permission}
                    <p data-testid="proposal-policy">
                        Proposed by the Floor Manager: {POLICY_INFO[proposal.permission.from].label} → {POLICY_INFO[proposal.permission.to].label}.
                    </p>
                {/if}
                {#if proposal.accountTools}
                    <p data-testid="proposal-account-tools">Proposed by the Floor Manager: online tools of your account off → on.</p>
                {/if}
                {#if proposal.manager}
                    <p data-testid="proposal-manager">
                        Proposed by the Floor Manager: manager {personName(proposal.manager.from)} → {personName(proposal.manager.to)}.
                    </p>
                {/if}
                {#if proposal.roleText != null}
                    <p data-testid="proposal-role-text">Proposed by the Floor Manager: role text changed.</p>
                    <details data-testid="proposal-role-text-details">
                        <summary>The new role text</summary>
                        <pre>{proposal.roleText}</pre>
                    </details>
                {/if}
                <div class="proposal-buttons">
                    <ConfirmButton label="Accept" confirmLabel="Sure?" disabled={busy || store.gone} onconfirm={() => void answerProposal(true)} />
                    <button type="button" disabled={busy || store.gone} onclick={() => void answerProposal(false)}>Refuse</button>
                </div>
            </div>
        {/if}

        <label>
            <span>Name</span>
            <input type="text" name="name" placeholder="Name, for example Lena" autocomplete="off" aria-invalid={nameProblem !== null && name !== ""} bind:value={name} />
        </label>
        {#if name !== "" && nameProblem}
            <p class="problem" role="alert" data-testid="name-problem">{nameProblem}</p>
        {/if}
        {#if sameName}
            <p class="warn" role="status" data-testid="name-duplicate">
                {sameName.name} ({sameName.role}) has this name already. You can save, but the tabs and the name tags will look alike.
            </p>
        {/if}
        <div class="slug" title="The app keeps this employee in the file .swarm/employees/{slug || 'name'}.md. The file name does not change later.">
            File name: <code>{slug ? `${slug}.md` : "(from the name)"}</code>
        </div>

        <div class="two">
            <label>
                <span>Role</span>
                <input type="text" name="role" placeholder="Engineer" autocomplete="off" bind:value={role} />
            </label>
            <label>
                <span>Manager</span>
                <select name="manager" bind:value={manager}>
                    <option value="">(none)</option>
                    {#each managers as m (m.slug)}
                        <option value={m.slug}>{m.name} ({m.role})</option>
                    {/each}
                </select>
            </label>
        </div>

        <div class="two">
            <label>
                <span>CLI</span>
                <select name="cli" value={cli} onchange={(e) => changeCli(e.currentTarget.value as CliKind)}>
                    <option value="claude">claude</option>
                    <option value="codex">codex</option>
                    <option value="opencode">OpenCode</option>
                </select>
            </label>
            <label>
                <span>Policy</span>
                <select name="policy" bind:value={policy}>
                    {#each POLICY_IDS as id (id)}
                        <option value={id}>{POLICY_INFO[id].label}</option>
                    {/each}
                </select>
            </label>
        </div>

        <p class="help" data-testid="policy-help">{POLICY_INFO[policy].help}</p>
        {#if cli === "opencode"}
            <p class="help" data-testid="opencode-policy-help">{OPENCODE_POLICY_HELP[policy]}</p>
        {/if}

        <div class="two">
            <label>
                <span>Model</span>
                <select name="model" value={model} onchange={(e) => changeModel(e.currentTarget.value)}>
                    <option value="">{floorDefaultLabel(defaults, cli)}</option>
                    {#each modelOptions as choice (choice.value)}
                        <option value={choice.value}>{choice.label}</option>
                    {/each}
                </select>
            </label>
            <label>
                <span>Effort</span>
                <select name="effort" value={effort} onchange={(e) => (effort = e.currentTarget.value)}>
                    <option value="">default</option>
                    {#each effortOptions as choice (choice.value)}
                        <option value={choice.value}>{choice.label}</option>
                    {/each}
                </select>
            </label>
        </div>

        {#if cli === "claude"}
            <label class="check" data-testid="code-mode">
                <input type="checkbox" name="codeMode" bind:checked={codeMode} />
                <span>Code Mode</span>
            </label>
            <p class="help">Starts Claude with CLAUDE_CODE_EXPERIMENTAL_CODE_MODE=1. It applies at the next start or resume.</p>
        {/if}

        <label class="check" data-testid="account-tools">
            <input
                type="checkbox"
                name="accountTools"
                checked={cli !== "opencode" && accountTools}
                disabled={cli === "opencode"}
                onchange={(e) => (accountTools = e.currentTarget.checked)}
            />
            <span>Online tools of your account</span>
        </label>
        <p class="help" data-testid="account-tools-help">{accountToolsHelp}</p>
        {#if cli !== "opencode" && accountTools}
            <p class="warn" data-testid="account-tools-warn">{shownName} can then send your floor's tasks and messages to these services.</p>
        {/if}
        {#if cli !== "opencode" && live && accountTools !== (initial?.accountTools ?? false)}
            <p class="help" data-testid="account-tools-next-start">It applies at the next start of {shownName}.</p>
        {/if}

        <label>
            <span>Role text (instructions)</span>
            <textarea name="roleText" rows="6" placeholder="You are the engineer. You write small, tested changes." bind:value={roleText}></textarea>
        </label>
        {#if noInstructions}
            <p class="warn" role="status" data-testid="no-instructions">This employee has no instructions. You can save, but it will not know its job.</p>
        {/if}

        <ActionError area="employee" />
        <div class="buttons">
            {#if blocked}
                <span class="reason" data-testid="form-reason">{blocked}</span>
            {/if}
            <button type="submit" class="primary" disabled={!valid || busy || store.gone} title={store.goneTitle()}>{editing ? "save" : "add"}</button>
            <button type="button" onclick={onclose}>cancel</button>
        </div>
    </form>
</div>

<style>
    .backdrop {
        position: fixed;
        inset: 0;
        z-index: 40;
        display: flex;
        align-items: center;
        justify-content: center;
        background: rgba(6, 10, 18, 0.7);
    }

    .panel {
        width: min(520px, 94vw);
        max-height: 92vh;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding: 12px;
        background: var(--panel);
        border: 1px solid var(--accent);
        border-radius: 6px;
        box-shadow: 0 8px 28px rgba(0, 0, 0, 0.6);
    }

    h2 {
        color: var(--accent);
        font-size: 14px;
    }

    label {
        display: flex;
        flex-direction: column;
        gap: 2px;
        flex: 1;
    }

    label span {
        font-size: 11px;
        color: var(--dim);
        text-transform: uppercase;
        letter-spacing: 0.1em;
    }

    /* A checkbox and its label on one line (the pattern of SettingsPanel.svelte). */
    label.check {
        flex-direction: row;
        align-items: center;
        gap: 8px;
        flex: none;
    }

    .two {
        display: flex;
        gap: 8px;
    }

    .slug {
        color: var(--dim);
        font-size: 12px;
    }

    code {
        color: var(--accent);
    }

    textarea {
        resize: vertical;
    }

    .buttons {
        display: flex;
        align-items: center;
        gap: 6px;
        justify-content: flex-end;
    }

    .reason {
        margin-right: auto;
        color: var(--danger);
        font-size: 12px;
    }

    .problem {
        margin: -4px 0 0;
        color: var(--danger);
        font-size: 12px;
    }

    /* The proposal of the Floor Manager (W note 3): a box at the top, border 1 px --st-question. */
    .proposal {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 6px 8px;
        border: 1px solid var(--st-question);
        border-radius: 6px;
        font-size: 12px;
    }

    .proposal p {
        margin: 0;
    }

    .proposal pre {
        max-height: 160px;
        margin: 4px 0 0;
        overflow: auto;
        white-space: pre-wrap;
        font-size: 11px;
    }

    .proposal-buttons {
        display: flex;
        gap: 6px;
        justify-content: flex-end;
    }

    .warn {
        margin: 0;
        padding: 4px 8px;
        border: 1px solid var(--st-question);
        border-radius: 6px;
        background: rgba(255, 197, 107, 0.08);
        color: var(--st-question);
        font-size: 12px;
    }

    /* The help line sits under the two rows of selects. */
    .help {
        margin: -2px 0 0;
        color: var(--dim);
        font-size: 12px;
    }

    input[aria-invalid="true"] {
        border-color: var(--danger);
    }
</style>
