<script lang="ts">
    // The question dialog (W note 1.2, docs/ipc-w1.md section 2). The queue at the left: the stored
    // questions of the agents (`ask_operator`) of all floors and the CLI prompts, the oldest first.
    // The detail at the right: the subject, the context, the choices, the text field and the buttons.
    // The dialog never opens by itself (W note 1.1). `Esc`, `x` and the backdrop close it; the items stay.
    import { onDestroy, untrack } from "svelte";
    import { modal } from "$lib/modal";
    import { canSend, clock, keepSelection, moveSelection, type QueueItem } from "$lib/question-queue";
    import { store } from "$lib/store.svelte";
    import { terminalTail } from "$lib/terminal";
    import ConfirmButton from "./ConfirmButton.svelte";

    let { onclose }: { onclose: () => void } = $props();

    const items = $derived(store.queue);
    let selectedKey = $state<string | null>(untrack(() => store.queue[0]?.key ?? null));
    /** The queue at the last change, to find the item that took the place of a gone one. */
    let before: QueueItem[] = untrack(() => store.queue);
    let choice = $state<string | null>(null);
    let text = $state("");
    let busy = $state(false);
    let error = $state<string | null>(null);
    /** A short text in place of the detail: "Sent to Ada.", "Ada withdrew this question.", "No question waits." */
    let notice = $state<{ text: string; kind: "done" | "info" } | null>(null);
    /** While a notice shows, a change of the queue does not move the selection. */
    let hold = false;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const selected = $derived(items.find((i) => i.key === selectedKey) ?? null);
    const tail = $derived(selected?.kind === "prompt" ? terminalTail(selected.sessionId, 6) : []);

    function select(key: string | null): void {
        selectedKey = key;
        choice = null;
        text = "";
        error = null;
    }

    /** Show `message` for `ms`, then show the next item; with none left, "No question waits." and close. */
    function pause(message: string, kind: "done" | "info", ms: number, snapshot: QueueItem[]): void {
        hold = true;
        notice = { text: message, kind };
        clearTimeout(timer);
        timer = setTimeout(() => {
            hold = false;
            notice = null;
            const next = keepSelection(snapshot, store.queue, selectedKey);
            before = store.queue;
            if (next === null) {
                notice = { text: "No question waits.", kind: "info" };
                timer = setTimeout(onclose, 1500);
                return;
            }
            select(next);
        }, ms);
    }

    // The queue changed (an event, an answer of this dialog, a withdraw of the agent).
    $effect(() => {
        const next = items;
        untrack(() => {
            if (hold) return;
            if (selectedKey !== null && !next.some((i) => i.key === selectedKey)) {
                const gone = before.find((i) => i.key === selectedKey);
                if (gone?.kind === "asked") {
                    pause(`${gone.question.name} withdrew this question.`, "info", 2000, before);
                    before = next;
                    return;
                }
            }
            const key = keepSelection(before, next, selectedKey);
            if (key !== selectedKey) select(key);
            before = next;
        });
    });

    onDestroy(() => clearTimeout(timer));

    async function send(): Promise<void> {
        if (selected?.kind !== "asked" || busy || !canSend(choice, text)) return;
        const item = selected;
        busy = true;
        error = null;
        const snapshot = items;
        hold = true;
        const reason = await store.answerQuestion(item.path, item.question.id, choice, text.trim() === "" ? null : text);
        busy = false;
        if (reason !== null) {
            hold = false;
            error = `The answer did not go: ${reason}`;
            return;
        }
        pause(`Sent to ${item.question.name}.`, "done", 1000, snapshot);
    }

    async function closeIt(): Promise<void> {
        if (selected?.kind !== "asked" || busy) return;
        const item = selected;
        busy = true;
        error = null;
        const snapshot = items;
        hold = true;
        const reason = await store.closeQuestion(item.path, item.question.id);
        busy = false;
        if (reason !== null) {
            hold = false;
            error = `The question did not close: ${reason}`;
            return;
        }
        pause(`Sent to ${item.question.name}.`, "done", 1000, snapshot);
    }

    async function talk(): Promise<void> {
        if (selected?.kind !== "asked" || busy) return;
        busy = true;
        error = null;
        const reason = await store.talkAboutQuestion(selected.path, selected.question.id, selected.question.slug, selected.question.name);
        busy = false;
        if (reason !== null) error = `The message did not go: ${reason}`;
    }

    function openTerminal(sessionId: string): void {
        onclose();
        void store.openQuestion(sessionId);
    }

    function openTask(path: string, id: number): void {
        if (path !== store.openPath) return;
        onclose();
        store.openTask(id);
    }

    function onListKey(e: KeyboardEvent): void {
        if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
        e.preventDefault();
        select(moveSelection(items, selectedKey, e.key === "ArrowDown" ? 1 : -1));
    }

    function onDialogKey(e: KeyboardEvent): void {
        if (e.key === "Enter" && e.ctrlKey) {
            e.preventDefault();
            void send();
        }
    }

    /** The context as parts: text, and `code` between backticks. */
    function parts(context: string): { code: boolean; text: string }[] {
        return context.split("`").map((t, i) => ({ code: i % 2 === 1, text: t }));
    }

    function where(item: QueueItem): string {
        return item.path === store.openPath ? "" : item.floorName;
    }
</script>

<div class="backdrop" role="presentation" use:modal={{ onclose }} onclick={(e) => e.target === e.currentTarget && onclose()}>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="questions-title" tabindex="-1" data-testid="question-dialog" onkeydown={onDialogKey}>
        <header>
            <h2 id="questions-title">Questions for you <span class="count" data-testid="question-count">{items.length}</span></h2>
            <button type="button" class="x ghost" aria-label="Close the dialog" onclick={onclose}>x</button>
        </header>

        {#if items.length === 0 && notice === null}
            <div class="empty" data-testid="question-empty">
                <p>No question waits.</p>
                <button type="button" data-autofocus onclick={onclose}>Close</button>
            </div>
        {:else}
            <div class="body">
                <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                <ul class="list" role="listbox" aria-label="Questions" tabindex="0" onkeydown={onListKey}>
                    {#each items as item (item.key)}
                        <li
                            role="option"
                            aria-selected={item.key === selectedKey}
                            class:selected={item.key === selectedKey}
                            data-testid="question-row"
                            data-key={item.key}
                        >
                            <button type="button" class="row" onclick={() => select(item.key)}>
                                <span class="who">
                                    {#if item.kind === "prompt"}<span class="chip">CLI</span>{/if}
                                    <strong>{item.label}</strong>
                                    {#if item.kind === "asked" && item.question.state === "discussing"}
                                        <span class="badge">discussing</span>
                                    {/if}
                                    <span class="time">{clock(item.at)}</span>
                                </span>
                                {#if where(item)}<span class="where">{where(item)}</span>{/if}
                                <span class="subject">{item.kind === "asked" ? item.question.subject : "asks in the terminal"}</span>
                            </button>
                        </li>
                    {/each}
                </ul>

                <section class="detail" aria-live="polite">
                    {#if notice}
                        <p class="notice" class:done={notice.kind === "done"} data-testid="question-notice">{notice.text}</p>
                    {:else if selected?.kind === "asked"}
                        {@const q = selected.question}
                        <p class="meta">
                            {selected.floorName}{#if q.taskId !== null}
                                ·
                                <button type="button" class="link" disabled={selected.path !== store.openPath} onclick={() => openTask(selected.path, q.taskId!)}>T-{q.taskId}</button>{/if}
                        </p>
                        <p class="meta">{q.name} ({q.role}) asked at {clock(q.askedAt)}</p>
                        <h3 class="subject-big" data-testid="question-subject">{q.subject}</h3>
                        {#if q.context}
                            <p class="context" data-testid="question-context">
                                {#each parts(q.context) as part, i (i)}{#if part.code}<code>{part.text}</code>{:else}{part.text}{/if}{/each}
                            </p>
                        {/if}
                        {#if q.choices.length > 0}
                            <div class="choices" role="group" aria-label="Choices">
                                {#each q.choices as c (c)}
                                    <button
                                        type="button"
                                        class="choice"
                                        class:picked={choice === c}
                                        aria-pressed={choice === c}
                                        data-testid="question-choice"
                                        onclick={() => (choice = choice === c ? null : c)}
                                    >
                                        {c}
                                    </button>
                                {/each}
                            </div>
                        {/if}
                        <!-- Always there: with choices it is under them (W note 1.2, step 4 of 1.6). The core accepts a text also when allowText is false. -->
                        <label class="answer">
                            {#if q.choices.length > 0}<span>Or type your answer</span>{/if}
                            <textarea
                                rows="3"
                                maxlength="2000"
                                placeholder={q.choices.length > 0 ? "" : "Type your answer"}
                                data-testid="question-text"
                                bind:value={text}
                            ></textarea>
                        </label>
                        {#if error}<p class="error" role="alert" data-testid="question-error">{error}</p>{/if}
                        <div class="buttons">
                            <button type="button" data-testid="question-talk" disabled={busy || store.gone} onclick={() => void talk()}>Talk about it</button>
                            <span class="grow"></span>
                            <ConfirmButton label="Close it" confirmLabel="Sure?" disabled={busy || store.gone} onconfirm={() => void closeIt()} />
                            <button
                                type="button"
                                class="primary"
                                data-testid="question-send"
                                title="Send the answer (Ctrl+Enter)"
                                disabled={busy || store.gone || !canSend(choice, text)}
                                onclick={() => void send()}
                            >
                                Send
                            </button>
                        </div>
                    {:else if selected?.kind === "prompt"}
                        <p class="meta">{selected.floorName}</p>
                        <h3 class="subject-big">{selected.label} asks in the terminal</h3>
                        {#if tail.length > 0}
                            <pre class="tail" data-testid="question-tail">{tail.join("\n")}</pre>
                        {/if}
                        <p class="meta">The app never answers a prompt of the CLI. Answer it in its terminal.</p>
                        <div class="buttons">
                            <span class="grow"></span>
                            <button type="button" class="primary" data-testid="question-open-terminal" onclick={() => openTerminal(selected.sessionId)}>
                                Open the terminal
                            </button>
                        </div>
                    {/if}
                </section>
            </div>
        {/if}
    </div>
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

    .dialog {
        display: flex;
        flex-direction: column;
        width: min(760px, calc(100vw - 96px));
        height: min(520px, calc(100vh - 96px));
        background: var(--panel);
        border: 1px solid var(--line);
        border-radius: 8px;
        overflow: hidden;
    }

    header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 8px 12px;
        border-bottom: 1px solid var(--line);
    }

    h2 {
        margin: 0;
        font-size: 13px;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--accent);
    }

    .count {
        margin-left: 6px;
        color: var(--st-question);
    }

    .empty {
        display: flex;
        flex: 1;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 12px;
        color: var(--dim);
    }

    .body {
        display: flex;
        flex: 1;
        min-height: 0;
    }

    .list {
        flex: none;
        width: 240px;
        margin: 0;
        padding: 0;
        overflow-y: auto;
        list-style: none;
        border-right: 1px solid var(--line);
    }

    .list li {
        border-left: 2px solid transparent;
    }

    .list li.selected {
        border-left-color: var(--st-question);
        background: var(--panel-2);
    }

    .row {
        display: flex;
        flex-direction: column;
        gap: 2px;
        width: 100%;
        padding: 8px 10px;
        border: 0;
        border-radius: 0;
        background: transparent;
        text-align: left;
        text-transform: none;
        letter-spacing: normal;
    }

    .who {
        display: flex;
        align-items: center;
        gap: 6px;
        font-size: 12px;
    }

    .time {
        margin-left: auto;
        color: var(--dim);
        font-size: 11px;
    }

    .chip {
        padding: 0 4px;
        border: 1px solid var(--dim);
        border-radius: 4px;
        color: var(--dim);
        font-size: 10px;
    }

    .badge {
        padding: 0 4px;
        border: 1px solid var(--st-working);
        border-radius: 4px;
        color: var(--st-working);
        font-size: 11px;
    }

    .where {
        color: var(--dim);
        font-size: 11px;
    }

    .subject {
        display: -webkit-box;
        overflow: hidden;
        font-size: 12px;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
    }

    .detail {
        display: flex;
        flex: 1;
        flex-direction: column;
        gap: 8px;
        min-width: 0;
        padding: 12px 16px;
        overflow-y: auto;
    }

    .meta {
        margin: 0;
        color: var(--dim);
        font-size: 11px;
    }

    .link {
        padding: 0;
        border: 0;
        background: none;
        color: var(--accent);
        font-size: 11px;
        text-transform: none;
        text-decoration: underline;
    }

    .link:disabled {
        color: var(--dim);
        text-decoration: none;
    }

    .subject-big {
        margin: 4px 0 0;
        color: var(--text);
        font-size: 14px;
        font-weight: 700;
    }

    .context {
        margin: 0;
        color: var(--text);
        font-size: 13px;
        line-height: 1.5;
        white-space: pre-wrap;
    }

    .context code,
    .tail {
        font-family: var(--mono);
    }

    .tail {
        margin: 0;
        padding: 6px 8px;
        background: var(--bg-deep);
        border-radius: 4px;
        font-size: 12px;
        white-space: pre-wrap;
    }

    .choices {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }

    .choice {
        height: 32px;
        padding: 0 12px;
        border: 1px solid var(--line);
        text-transform: none;
        letter-spacing: normal;
    }

    .choice.picked {
        border: 2px solid var(--accent);
    }

    .answer {
        display: flex;
        flex-direction: column;
        gap: 4px;
        font-size: 12px;
        color: var(--dim);
    }

    textarea {
        min-height: calc(3 * 1.5em + 12px);
        max-height: calc(8 * 1.5em + 12px);
        resize: vertical;
        field-sizing: content;
    }

    .buttons {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: auto;
        padding-top: 8px;
    }

    .grow {
        flex: 1;
    }

    .error {
        margin: 0;
        color: var(--danger);
        font-size: 12px;
    }

    .notice {
        margin: auto;
        color: var(--dim);
        font-size: 14px;
    }

    .notice.done {
        color: var(--st-done);
    }
</style>
