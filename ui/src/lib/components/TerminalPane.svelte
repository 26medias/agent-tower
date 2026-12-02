<script lang="ts">
    // One terminal for one session. It stays mounted while its tab is hidden.
    // While the session has the status "starting", an overlay shows that the app works: in the
    // centre while the terminal has no output, and as a small strip at the top right from the first
    // output byte on (the CLI can show a trust dialog during the start, and the overlay must not
    // hide it). The overlay takes no pointer events, so the terminal stays usable.
    import { onDestroy, untrack } from "svelte";
    import { editMode } from "$lib/edit-mode.svelte";
    import { mayFocusTerminal } from "$lib/focus";
    import { modalOpen, onModalChange } from "$lib/modal";
    import { store } from "$lib/store.svelte";
    import {
        SLOW_HINT_TEXT,
        STUCK_TEXT,
        elapsedSeconds,
        formatElapsed,
        startingTitle,
        startingView,
        stripText,
    } from "$lib/starting";
    import { SessionTerminal } from "$lib/terminal";
    import type { Status } from "$lib/types";
    import Spinner from "./Spinner.svelte";

    let {
        sessionId,
        live,
        active,
        status,
        cli,
        name,
    }: {
        sessionId: string;
        live: boolean;
        active: boolean;
        status: Status;
        cli: string | null;
        name: string;
    } = $props();

    // "resume" exists only for a session that had a turn (the app says so in `canResume`).
    const canResume = $derived(store.sessionCanResume(sessionId));

    // A prop getter re-runs its effect each time the parent object changes, even when the value
    // is the same. A $derived compares values, so the effects below run only on a real change.
    // Without this, each status change would rebuild the terminal and steal the focus.
    const id = untrack(() => sessionId);
    const isLive = $derived(live);
    const isActive = $derived(active);
    const isStarting = $derived(status === "starting");

    let host: HTMLDivElement;
    let controller = $state.raw<SessionTerminal | null>(null);
    let hasOutput = $state(false);

    // The clock of the overlay. It runs only while the status is "starting".
    let since = $state(Date.now());
    let now = $state(Date.now());
    $effect(() => {
        if (!isStarting) return;
        since = now = Date.now();
        const timer = setInterval(() => (now = Date.now()), 1000);
        return () => clearInterval(timer);
    });
    const elapsed = $derived(elapsedSeconds(since, now));
    const view = $derived(startingView(status, hasOutput, elapsed));

    $effect(() => {
        const c = new SessionTerminal(id, host, {
            // A session that is not live is replaced when its employee starts again (for example at
            // the resume of the last team). A late call for the old ID is then not an error for
            // the operator.
            onError: (text) => {
                if (!untrack(() => live) && text.startsWith("There is no session with the ID")) return;
                store.toast(text);
            },
            onSize: (rows, cols) => store.reportSize(rows, cols),
            onOutput: () => (hasOutput = true),
            onInput: () => store.noteInput(id),
        });
        controller = c;
        return () => {
            c.dispose();
            controller = null;
        };
    });

    $effect(() => {
        controller?.setLive(isLive);
    });

    // ---- The "no focus" sign (design note 5.1; docs/spec.md 11.4 rule 10) ----
    // It shows 300 ms after the focus leaves the terminal, when typed keys would go to no field: the window has the
    // focus, the tab is active and live (not starting, not stopped), the edit mode is off, no modal is open, and the
    // focus is not in the terminal but the terminal may take it. It goes at once when the terminal gets the focus.
    const SIGN_MS = 300;
    let noFocus = $state(false);
    let signTimer: ReturnType<typeof setTimeout> | undefined;

    function wantSign(): boolean {
        if (!isActive || !isLive || isStarting || editMode.on || modalOpen() || !host) return false;
        if (typeof document === "undefined" || !document.hasFocus()) return false;
        const active = document.activeElement;
        if (active && host.contains(active)) return false;
        return mayFocusTerminal(active, false);
    }

    function checkSign(): void {
        if (!wantSign()) {
            clearTimeout(signTimer);
            signTimer = undefined;
            noFocus = false;
            return;
        }
        if (noFocus || signTimer) return;
        signTimer = setTimeout(() => {
            signTimer = undefined;
            noFocus = wantSign();
        }, SIGN_MS);
    }

    $effect(() => {
        // The state that the sign reads: a change of it checks again.
        void [isActive, isLive, isStarting, editMode.on];
        checkSign();
    });

    const later = (): void => void setTimeout(checkSign, 0);
    $effect(() => {
        document.addEventListener("focusin", checkSign);
        document.addEventListener("focusout", later);
        window.addEventListener("focus", checkSign);
        window.addEventListener("blur", checkSign);
        const offModal = onModalChange(later);
        return () => {
            document.removeEventListener("focusin", checkSign);
            document.removeEventListener("focusout", later);
            window.removeEventListener("focus", checkSign);
            window.removeEventListener("blur", checkSign);
            offModal();
        };
    });
    onDestroy(() => clearTimeout(signTimer));

    $effect(() => {
        const c = controller;
        if (isActive && c) {
            void c.show().then(() => {
                // A modal that is open keeps the focus, and so does a field that the operator types in.
                if (isActive && mayFocusTerminal(document.activeElement, modalOpen())) c.focus();
            });
        }
    });
</script>

<div class="pane" class:hidden={!isActive} bind:this={host} data-session={id}></div>

{#if noFocus && isActive}
    <!-- Keys do not go to the agent now. An outline, not a border: the box keeps its size. -->
    <div class="no-focus" data-testid="no-focus" aria-hidden="true"></div>
    <button
        type="button"
        class="no-focus-chip"
        data-testid="no-focus-chip"
        title="Keys do not go to {name} now. Click to type to {name}."
        onclick={() => controller?.focus()}
    >
        Click here to type
    </button>
{/if}

{#if status === "stopped"}
    <!-- The CLI prints its own "resume with" line. This line says what to do in the app. -->
    <div class="stopped-note" class:hidden={!isActive} data-role="stopped-note" role="status">
        {#if canResume}
            Stopped. Use "resume" or "start" in the bar of the employee to continue.
        {:else}
            Stopped before its first answer, so it cannot resume. Press "start" in the bar of the employee for a new session.
        {/if}
    </div>
{/if}

{#if view.mode === "centre"}
    <div class="starting centre" class:hidden={!isActive} data-starting="centre" data-session-overlay={id}>
        <Spinner size={30} />
        <p class="title" role="status">{startingTitle(cli, name)}</p>
        <p class="time" data-role="elapsed">{formatElapsed(elapsed)}</p>
        {#if view.slowHint}
            <p class="note" data-role="slow-hint">{SLOW_HINT_TEXT}</p>
        {/if}
        {#if view.stuckLine}
            <p class="note stuck" data-role="stuck">{STUCK_TEXT}</p>
        {/if}
    </div>
{:else if view.mode === "strip"}
    <div class="starting strip" class:hidden={!isActive} data-starting="strip" data-session-overlay={id}>
        <div class="line">
            <Spinner size={11} />
            <span data-role="elapsed">{stripText(elapsed)}</span>
        </div>
        {#if view.stuckLine}
            <div class="note stuck" data-role="stuck">{STUCK_TEXT}</div>
        {/if}
    </div>
{/if}

<style>
    .pane {
        position: absolute;
        inset: 0;
    }

    .pane.hidden {
        visibility: hidden;
    }

    .no-focus {
        position: absolute;
        inset: 0;
        z-index: 4;
        outline: 1px dashed var(--dim);
        outline-offset: -1px;
        pointer-events: none;
    }

    .no-focus-chip {
        position: absolute;
        z-index: 5;
        top: 8px;
        right: 18px;
        padding: 3px 9px;
        background: rgba(16, 24, 38, 0.92);
        border: 1px solid var(--line);
        border-radius: 6px;
        color: var(--dim);
        font-size: 12px;
        text-transform: none;
        letter-spacing: normal;
    }

    .no-focus-chip:hover {
        color: var(--text);
    }

    .stopped-note {
        position: absolute;
        z-index: 5;
        left: 50%;
        bottom: 14px;
        transform: translateX(-50%);
        max-width: 90%;
        padding: 3px 12px;
        border: 1px solid var(--line);
        border-radius: 12px;
        background: rgba(24, 35, 58, 0.95);
        color: var(--dim);
        font-size: 12px;
        pointer-events: none;
    }

    .stopped-note.hidden {
        visibility: hidden;
    }

    .starting {
        position: absolute;
        z-index: 5;
        pointer-events: none;
        color: var(--text);
    }

    .starting.hidden {
        visibility: hidden;
    }

    .centre {
        inset: 0;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 6px;
        padding: 16px;
        text-align: center;
    }

    .centre p {
        margin: 0;
    }

    .title {
        font-family: var(--display);
        font-size: 15px;
        margin-top: 6px;
    }

    .time {
        color: var(--dim);
        font-variant-numeric: tabular-nums;
    }

    .note {
        max-width: 460px;
        color: var(--dim);
        font-size: 12px;
    }

    .note.stuck {
        color: var(--st-question);
    }

    .strip {
        top: 8px;
        right: 18px;
        max-width: min(360px, 70%);
        padding: 3px 9px;
        background: rgba(16, 24, 38, 0.92);
        border: 1px solid var(--line);
        border-radius: 6px;
        font-size: 12px;
    }

    .strip .line {
        display: flex;
        align-items: center;
        gap: 6px;
        font-variant-numeric: tabular-nums;
    }

    .strip .note {
        margin-top: 2px;
        font-size: 11px;
    }
</style>
