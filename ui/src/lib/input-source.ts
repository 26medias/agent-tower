// Where does a chunk of xterm `onData` come from: the operator, or the terminal itself?
//
// xterm.js sends two kinds of data on `onData`:
//   - operator input: a key (keydown / keypress), text input (input, IME composition) and a paste;
//   - automatic data: the answers to the queries of the program (DA1 `ESC[?1;2c`, colour `ESC]11;rgb:…`,
//     DECRQSS `ESC P…`), focus reports (`ESC[I`, `ESC[O`), mouse reports and the wheel in the alternate
//     screen (`ESC[A`, an Up arrow).
// The core classifies the bytes of `pty_write` as operator input (crates/core/src/session.rs:110-162). An
// automatic answer such as `ESC]11;rgb:…` has printable bytes, so it sets the draft flag with no key (T-30).
//
// xterm.js calls `onData` synchronously inside the DOM event of a key, of a text input and of a paste, but
// for an IME composition it waits one timer turn. So a chunk counts as operator input when it comes less
// than `OPERATOR_WINDOW_MS` after one of those DOM events on the terminal. A mouse event and a focus event
// do not count: a click or a scroll is not typing.

/** The DOM events of the xterm helper textarea that mean "the operator types or pastes". */
export const OPERATOR_EVENTS = ["keydown", "keypress", "beforeinput", "input", "compositionend", "paste"] as const;

/** How long after an operator event a chunk of `onData` still counts as operator input. */
export const OPERATOR_WINDOW_MS = 50;

export class InputSource {
    private lastOperatorEvent = -Infinity;

    constructor(private readonly now: () => number = () => performance.now()) {}

    /** An operator event (one of `OPERATOR_EVENTS`) happened on the terminal. */
    noteOperatorEvent(): void {
        this.lastOperatorEvent = this.now();
    }

    /** True when a chunk of `onData` that comes now is operator input. */
    isOperator(): boolean {
        return this.now() - this.lastOperatorEvent <= OPERATOR_WINDOW_MS;
    }
}

/**
 * Should a chunk of `onData` go to the process?
 * - A stopped session has no process: nothing goes.
 * - While the terminal parses the replayed scrollback (`session_attach`), xterm answers the OLD queries in
 *   that scrollback again (and sends focus reports). The program asked them long ago, so those answers
 *   are dropped. Operator input in that time still goes.
 * - Else everything goes: a live program needs the answers to its live queries.
 */
export function forwardInput(live: boolean, replaying: boolean, fromOperator: boolean): boolean {
    if (!live) return false;
    if (replaying) return fromOperator;
    return true;
}
