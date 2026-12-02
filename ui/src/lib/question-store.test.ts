import { describe, expect, it } from "vitest";
import type { MockControl } from "./mock";
import { store } from "./store.svelte";
import { queueButtonText } from "./question-queue";

// The store with the mock backend (ipc.ts picks the mock outside Tauri). The mock floor has 2 open questions.
const FLOOR = "/home/demo/tower";
const control = () => (globalThis as unknown as { __towerMock: MockControl }).__towerMock;
const asked = () => store.queue.filter((i) => i.kind === "asked");

describe("the store: the question queue (W1.7)", () => {
    it("reads the stored questions, toasts a new one, answers, closes and drops a withdrawn one", async () => {
        await store.loadQuestions(FLOOR);
        const first = asked().length;
        expect(first).toBe(2);
        // The first read gives no toast.
        expect(store.toasts.filter((t) => t.text.includes(" asks: "))).toEqual([]);

        const id = control().askQuestion(FLOOR, "eng-lin", { subject: "Pick the colour", context: "Blue or green?", choices: ["Blue", "Green", "Keep it"] });
        await store.loadQuestions(FLOOR);
        expect(asked().length).toBe(first + 1);
        expect(queueButtonText(store.queue)).toBe(`${first + 1} questions`);
        const toast = store.toasts.find((t) => t.text.endsWith("asks: Pick the colour"));
        expect(toast?.action?.label).toBe("Answer");
        toast?.action?.run();
        expect(store.questionDialogOpen).toBe(true);
        store.closeQuestionDialog();

        expect(await store.answerQuestion(FLOOR, id, "Green", "and keep the border")).toBeNull();
        expect(asked().some((i) => i.kind === "asked" && i.question.id === id)).toBe(false);
        expect(await store.answerQuestion(FLOOR, id, "Green", null)).toMatch(/^The question \d+ is answered\.$/);

        const [a, b] = asked().map((i) => (i.kind === "asked" ? i.question.id : 0));
        expect(await store.closeQuestion(FLOOR, a)).toBeNull();
        control().withdrawQuestion(FLOOR, b);
        await store.loadQuestions(FLOOR);
        expect(asked()).toEqual([]);
        expect(store.queue).toEqual([]);
    });
});
