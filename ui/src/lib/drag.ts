// A drag of the layout (docs/spec.md 11.4): a resize handle, or in the edit mode a tab title, a grip or a catalog card.
// - While it runs, a terminal does not send its size to the process: the CLI gets one `pty_resize` at the end of the
//   drag, not one at each pause of the pointer (T-125: a slow drag in the real app sent a resize at each pause longer
//   than RESIZE_SEND_MS).
// - While it runs, the layout host shows the cover layer (rule 6) and the page has `user-select: none` (rule 12).

const ends = new Set<() => void>();
const changes = new Set<(on: boolean) => void>();
let active = false;

/** True while a drag runs. */
export function isDragging(): boolean {
    return active;
}

/** The dragged element calls this at the start (true) and at each kind of end (false) of a drag. */
export function setDragging(on: boolean): void {
    if (active === on) return;
    active = on;
    if (typeof document !== "undefined") document.documentElement.classList.toggle("tower-dragging", on);
    for (const change of [...changes]) change(on);
    if (!on) for (const end of [...ends]) end();
}

/** Run `end` after each drag. Returns the function that stops it. */
export function onDragEnd(end: () => void): () => void {
    ends.add(end);
    return () => {
        ends.delete(end);
    };
}

/** Run `change` at the start and at the end of each drag. Returns the function that stops it. */
export function onDragChange(change: (on: boolean) => void): () => void {
    changes.add(change);
    return () => {
        changes.delete(change);
    };
}

/** True when a pointer event is outside the window (a release there cancels the drag, rule 12). */
export function outsideWindow(e: { clientX: number; clientY: number }): boolean {
    return e.clientX < 0 || e.clientY < 0 || e.clientX >= window.innerWidth || e.clientY >= window.innerHeight;
}
