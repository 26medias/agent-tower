// Team pulse: the tasks of the open floor by status, and the employees that ask a question.
// The contract is docs/ipc-mods.md: the SDK (section 5) and the capability `floor:read` (section 4).

import { tower } from "/@tower/v1/sdk.js";

const STATUSES = [
    ["todo", "To do"],
    ["in_progress", "In progress"],
    ["blocked", "Blocked"],
    ["review", "Review"],
    ["done", "Done"],
];

const state = { tasks: [], employees: [], questions: [] };

// A text from the app goes in with `textContent` only, never as HTML.
function element(tag, text, className) {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    if (className) node.className = className;
    return node;
}

function showFloor(floor) {
    document.getElementById("floor").textContent = floor ? floor.name : "No floor is open";
}

function showTasks() {
    const list = document.getElementById("tasks");
    const total = state.tasks.length;
    list.replaceChildren(
        ...STATUSES.map(([status, label]) => {
            const count = state.tasks.filter((task) => task.status === status).length;
            const fill = element("span", undefined, status);
            fill.style.width = total ? `${(100 * count) / total}%` : "0";
            const bar = element("div", undefined, "bar");
            bar.append(fill);
            const row = element("li");
            row.append(element("span", label), bar, element("span", String(count), "count"));
            return row;
        }),
    );
}

function showQuestions() {
    const list = document.getElementById("questions");
    list.replaceChildren(
        ...state.questions.map((question) => {
            const employee = state.employees.find((e) => e.slug === question.slug);
            const row = element("li", employee ? employee.name : question.slug);
            row.title = question.label;
            // A click makes the terminal tab of that session active.
            row.addEventListener("click", () => tower.ui.focusSession(question.sessionId));
            return row;
        }),
    );
    document.getElementById("no-questions").hidden = state.questions.length > 0;
    tower.ui.setBadge(state.questions.length || null);
}

async function readQuestions() {
    state.questions = await tower.attention.questions();
    showQuestions();
}

async function readAll() {
    const [floor, tasks, employees] = await Promise.all([
        tower.floors.current(),
        tower.tasks.list(),
        tower.employees.list(),
    ]);
    showFloor(floor);
    state.tasks = tasks;
    state.employees = employees;
    showTasks();
    await readQuestions();
}

await tower.ready();
await readAll();

// Another floor opens: read everything again.
tower.floors.onChange(() => readAll());
tower.tasks.onChange((tasks) => {
    state.tasks = tasks;
    showTasks();
});
tower.employees.onChange((employees) => {
    state.employees = employees;
    showQuestions();
});
// This event has no payload: read the questions again.
tower.attention.onChange(() => readQuestions());
