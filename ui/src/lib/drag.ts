// A drag of a handle of the layout (docs/spec.md 11.4). While it runs, a terminal does not send its size to the
// process: the CLI gets one `pty_resize` at the end of the drag, not one at each pause of the pointer (T-125: a slow
// drag in the real app sent a resize at each pause longer than RESIZE_SEND_MS).

const ends = new Set<() => void>();
let active = false;

/** True while a handle is dragged. */
export function isDragging(): boolean {
    return active;
}

/** The handle calls this at the start (true) and at each kind of end (false) of a drag. */
export function setDragging(on: boolean): void {
    if (active === on) return;
    active = on;
    if (!on) for (const end of [...ends]) end();
}

/** Run `end` after each drag. Returns the function that stops it. */
export function onDragEnd(end: () => void): () => void {
    ends.add(end);
    return () => {
        ends.delete(end);
    };
}
