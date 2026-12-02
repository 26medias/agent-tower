// The queue of the question dialog (W note 1, docs/ipc-w1.md section 2). Two kinds of items:
// the stored questions of the agents (`ask_operator`), and the CLI permission prompts (a session
// in `question`), which only open their terminal and never answer (G6). Pure functions, so that
// the store and the dialog share them and a unit test reads them.
import type { OperatorQuestion } from "./types";

/** One stored question, with the words that the dialog shows. */
export interface AskedItem {
    kind: "asked";
    /** A key that is unique in the queue: `q:<path>:<id>`. */
    key: string;
    path: string;
    floorName: string;
    /** "Ada (CEO)". */
    label: string;
    at: number;
    question: OperatorQuestion;
}

/** One CLI permission prompt. */
export interface PromptItem {
    kind: "prompt";
    /** `cli:<sessionId>`. */
    key: string;
    path: string;
    floorName: string;
    label: string;
    at: number;
    sessionId: string;
    slug: string;
}

export type QueueItem = AskedItem | PromptItem;

/** The stored questions of each floor as items. */
export function askedItems(
    byPath: Record<string, OperatorQuestion[]>,
    floorName: (path: string) => string,
): AskedItem[] {
    const items: AskedItem[] = [];
    for (const [path, list] of Object.entries(byPath)) {
        for (const q of list) {
            if (q.state !== "open" && q.state !== "discussing") continue;
            items.push({
                kind: "asked",
                key: `q:${path}:${q.id}`,
                path,
                floorName: floorName(path),
                label: `${q.name} (${q.role})`,
                at: q.askedAt,
                question: q,
            });
        }
    }
    return items;
}

/** All items, the oldest first. Equal times keep the stored questions first, then by key. */
export function buildQueue(asked: AskedItem[], prompts: PromptItem[]): QueueItem[] {
    return [...asked, ...prompts].sort(
        (a, b) => a.at - b.at || (a.kind === b.kind ? a.key.localeCompare(b.key) : a.kind === "asked" ? -1 : 1),
    );
}

/** The text of the amber button: "1 question: Ada (CEO)", or "3 questions". Empty with no item. */
export function queueButtonText(items: QueueItem[]): string {
    if (items.length === 0) return "";
    if (items.length === 1) return `1 question: ${items[0].label}`;
    return `${items.length} questions`;
}

/** The questions of `next` that `prev` did not have. With no `prev` (the first read), none: no toast at load. */
export function newQuestions(prev: OperatorQuestion[] | undefined, next: OperatorQuestion[]): OperatorQuestion[] {
    if (prev === undefined) return [];
    const seen = new Set(prev.map((q) => q.id));
    return next.filter((q) => !seen.has(q.id) && (q.state === "open" || q.state === "discussing"));
}

/** `Send` is possible with a choice, or with a text that is not empty. */
export function canSend(choice: string | null, text: string): boolean {
    return choice !== null || text.trim() !== "";
}

/**
 * The item to show after a change of the queue. The same key when it is still there; else the item
 * that took its place (the same index), or the last one; null with no item.
 */
export function keepSelection(prev: QueueItem[], next: QueueItem[], key: string | null): string | null {
    if (next.length === 0) return null;
    if (key !== null && next.some((i) => i.key === key)) return key;
    const index = key === null ? 0 : prev.findIndex((i) => i.key === key);
    return next[Math.min(Math.max(index, 0), next.length - 1)].key;
}

/** `↑` and `↓` in the list: the key of the item before or after, at the ends the same item. */
export function moveSelection(items: QueueItem[], key: string | null, step: 1 | -1): string | null {
    if (items.length === 0) return null;
    const index = items.findIndex((i) => i.key === key);
    if (index < 0) return items[0].key;
    return items[Math.min(Math.max(index + step, 0), items.length - 1)].key;
}

/** "12:41": the hour and the minute of a time, in the local zone. */
export function clock(at: number): string {
    const d = new Date(at);
    return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}
