// The scroll place of a terminal across a reflow (docs/spec.md 11.4 rule 11; probe P2b part 1, T-49).
// When the width of a terminal changes, xterm wraps the lines again, so the row number of the view
// (`viewportY`) points at other text after it. The host keeps the first LOGICAL line of the view
// (a line with its wrapped parts, `isWrapped`) at the top of the view. A view at the bottom stays at
// the bottom.
// The functions take the small part of the xterm API that they use, so a unit test can give a real
// xterm (`@xterm/xterm` runs in node) or a fake one.

export interface PlaceLine {
    isWrapped: boolean;
}

export interface PlaceBuffer {
    viewportY: number;
    baseY: number;
    length: number;
    getLine(row: number): PlaceLine | undefined;
}

export interface PlaceTerminal {
    buffer: { active: PlaceBuffer };
    scrollToLine(row: number): void;
    scrollToBottom(): void;
}

/** `bottom`: the view shows the last rows. Else `line`: the number of the logical line at the top of the view, from 0. */
export type ScrollPlace = { bottom: true } | { bottom: false; line: number };

/** The row where the logical line of `row` starts. */
function lineStart(buffer: PlaceBuffer, row: number): number {
    let at = row;
    while (at > 0 && buffer.getLine(at)?.isWrapped) at -= 1;
    return at;
}

/** Note the place of the view before a reflow. */
export function scrollPlace(buffer: PlaceBuffer): ScrollPlace {
    if (buffer.viewportY >= buffer.baseY) return { bottom: true };
    const start = lineStart(buffer, buffer.viewportY);
    let line = 0;
    for (let row = 1; row <= start; row += 1) if (!buffer.getLine(row)?.isWrapped) line += 1;
    return { bottom: false, line };
}

/** Put the view back at the noted place after a reflow. */
export function restorePlace(term: PlaceTerminal, place: ScrollPlace): void {
    if (place.bottom) {
        term.scrollToBottom();
        return;
    }
    const buffer = term.buffer.active;
    let line = 0;
    for (let row = 0; row < buffer.length; row += 1) {
        if (row > 0 && !buffer.getLine(row)?.isWrapped) line += 1;
        if (line === place.line) {
            term.scrollToLine(Math.min(row, buffer.baseY));
            return;
        }
    }
    term.scrollToBottom();
}
