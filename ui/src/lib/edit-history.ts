// The steps of the edit mode (design note 5.4): `Undo` holds each step since the mode started, `Redo` takes back an
// `Undo`. A new step clears the redo list. Pure: no Svelte, no DOM. A step is the whole tree before the change.

export class EditHistory<T> {
    private undos: T[] = [];
    private redos: T[] = [];

    get canUndo(): boolean {
        return this.undos.length > 0;
    }

    get canRedo(): boolean {
        return this.redos.length > 0;
    }

    /** Note the state before a change. */
    push(before: T): void {
        this.undos.push(before);
        this.redos = [];
    }

    /** The state to go back to, or `undefined`. `now` goes to the redo list. */
    undo(now: T): T | undefined {
        const back = this.undos.pop();
        if (back !== undefined) this.redos.push(now);
        return back;
    }

    /** The state to go forward to, or `undefined`. `now` goes to the undo list. */
    redo(now: T): T | undefined {
        const next = this.redos.pop();
        if (next !== undefined) this.undos.push(now);
        return next;
    }

    clear(): void {
        this.undos = [];
        this.redos = [];
    }
}
