import { describe, expect, it } from "vitest";
import {
    askedItems,
    buildQueue,
    canSend,
    keepSelection,
    moveSelection,
    newQuestions,
    queueButtonText,
    type PromptItem,
} from "./question-queue";
import type { OperatorQuestion } from "./types";

function q(id: number, askedAt: number, extra: Partial<OperatorQuestion> = {}): OperatorQuestion {
    return {
        id,
        path: "/f",
        slug: "ceo",
        name: "Ada",
        role: "CEO",
        subject: `Subject ${id}`,
        context: "",
        choices: [],
        allowText: true,
        taskId: null,
        askedAt,
        state: "open",
        answer: null,
        answeredAt: null,
        ...extra,
    };
}

const prompt = (sessionId: string, at: number): PromptItem => ({
    kind: "prompt",
    key: `cli:${sessionId}`,
    path: "/g",
    floorName: "G",
    label: "Sam (Engineer)",
    at,
    sessionId,
    slug: "sam",
});

const name = (path: string) => path.slice(1).toUpperCase();

describe("the question queue (W1.7, W note 1)", () => {
    it("has the open questions of all floors and the CLI prompts, the oldest first", () => {
        const asked = askedItems(
            {
                "/f": [q(1, 30), q(2, 10, { state: "discussing" }), q(3, 5, { state: "answered" })],
                "/g": [q(1, 20, { name: "Lin", role: "Engineer" })],
            },
            name,
        );
        const queue = buildQueue(asked, [prompt("s-1", 15)]);
        expect(queue.map((i) => i.key)).toEqual(["q:/f:2", "cli:s-1", "q:/g:1", "q:/f:1"]);
        expect(queue[2]).toMatchObject({ label: "Lin (Engineer)", floorName: "G" });
    });

    it("names one item and counts several in the button", () => {
        const one = buildQueue(askedItems({ "/f": [q(1, 1)] }, name), []);
        expect(queueButtonText(one)).toBe("1 question: Ada (CEO)");
        expect(queueButtonText(buildQueue([], [prompt("s-1", 1)]))).toBe("1 question: Sam (Engineer)");
        expect(queueButtonText(buildQueue(askedItems({ "/f": [q(1, 1)] }, name), [prompt("s-1", 2)]))).toBe("2 questions");
        expect(queueButtonText([])).toBe("");
    });

    it("finds the new questions for the toast, and none at the first read", () => {
        expect(newQuestions(undefined, [q(1, 1)])).toEqual([]);
        expect(newQuestions([q(1, 1)], [q(1, 1), q(2, 2)]).map((x) => x.id)).toEqual([2]);
        expect(newQuestions([], [q(4, 1, { state: "withdrawn" })])).toEqual([]);
    });

    it("allows Send with a choice or a text", () => {
        expect(canSend(null, "  ")).toBe(false);
        expect(canSend("Blue", "")).toBe(true);
        expect(canSend(null, "ok")).toBe(true);
    });

    it("keeps the selection, or shows the item that took its place, and moves with the arrows", () => {
        const before = buildQueue(askedItems({ "/f": [q(1, 1), q(2, 2), q(3, 3)] }, name), []);
        const after = before.filter((i) => i.key !== "q:/f:2");
        expect(keepSelection(before, after, "q:/f:1")).toBe("q:/f:1");
        expect(keepSelection(before, after, "q:/f:2")).toBe("q:/f:3");
        expect(keepSelection(before, before.slice(0, 2), "q:/f:3")).toBe("q:/f:2");
        expect(keepSelection(before, [], "q:/f:1")).toBeNull();
        expect(keepSelection([], before, null)).toBe("q:/f:1");
        expect(moveSelection(before, "q:/f:1", 1)).toBe("q:/f:2");
        expect(moveSelection(before, "q:/f:1", -1)).toBe("q:/f:1");
        expect(moveSelection(before, "q:/f:3", 1)).toBe("q:/f:3");
    });
});
