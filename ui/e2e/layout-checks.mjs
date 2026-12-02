// Checks of the layout host of V1-M1 (docs/spec.md 11.4 and 11.9; T-124): the proofs L-5, L-6, L-8, L-9 and L-12.
// The menu `Layout ▾` (M1.6) and the edit mode (M1.5) are not built yet, so the checks change the layout through the
// test hook `window.__towerLayout` of the mock page (`LayoutHost.svelte`). It calls the same store methods as the
// menus will. `mock-page.mjs` calls `layoutChecks` with its own page and the mock backend.
import { join } from "node:path";

const TOWER = "/home/demo/tower";
const SECOND = "/home/demo/second";

export async function layoutChecks({ page, check, url, shots }) {
    const M = (name, ...args) => page.evaluate(([n, a]) => window.__towerMock[n](...a), [name, args]);
    const L = (name, ...args) => page.evaluate(([n, a]) => window.__towerLayout[n](...a), [name, args]);
    const calls = (command) => page.evaluate((c) => window.__towerMockCalls.filter((x) => x.command === c).length, command);
    const rgb = (css) => (css.match(/\d+(\.\d+)?/g) ?? []).slice(0, 3).map(Number);
    const isAmber = (css) => {
        const [r, g, b] = rgb(css);
        return r >= 240 && g >= 180 && g <= 235 && b >= 90 && b <= 175;
    };
    const fresh = async () => {
        await page.evaluate(() => localStorage.clear());
        await page.setViewportSize({ width: 1280, height: 800 });
        await page.goto(url);
        await page.waitForSelector(".storey.on");
        await page.waitForFunction(() => window.__towerLayout !== undefined);
    };
    const boxes = () =>
        page.evaluate(() =>
            Object.fromEntries(
                [...document.querySelectorAll('[data-testid="leaf-box"]')].map((e) => {
                    const r = e.getBoundingClientRect();
                    return [e.dataset.leaf, { x: r.x, y: r.y, w: r.width, h: r.height, hidden: e.classList.contains("hidden") }];
                }),
            ),
        );

    // ---- L-9: the first start shows the default layout. ----
    await fresh();
    const first = await boxes();
    const left = Object.entries(first)
        .filter(([, b]) => b.x === 0 && !b.hidden)
        .sort((a, b) => a[1].y - b[1].y)
        .map(([k]) => k);
    check("L-9: the left column has office-header, agents, team-activity, building from the top",
        JSON.stringify(left) === JSON.stringify(["builtin/office-header", "builtin/agents", "builtin/team-activity", "builtin/building"]), JSON.stringify(left));
    check("L-9: the layout is default, with the room and the terminal in the centre and the task board at the right",
        (await L("name")) === "default" && first["builtin/office-room"]?.x === 320 && first.terminal?.x === 320 && first["builtin/task-board"]?.x === 1020 && first["builtin/task-board"]?.w === 260,
        JSON.stringify({ room: first["builtin/office-room"], terminal: first.terminal, board: first["builtin/task-board"] }));
    check("L-9: the floors list and the hierarchy are hidden tabs of their stacks", first["builtin/floors"]?.hidden === true && first["builtin/hierarchy"]?.hidden === true);
    const tabs = await page.locator('[data-testid="stack-tab"]').evaluateAll((els) => els.map((e) => e.textContent.trim()));
    check("L-9: the tab rows read Building, Floors and Floor view, Hierarchy", JSON.stringify(tabs) === JSON.stringify(["Building", "Floors", "Floor view", "Hierarchy"]), JSON.stringify(tabs));
    await page.screenshot({ path: join(shots, "layout-default-1280.png") });

    // A click on a tab shows its panel. The hidden panel keeps its box (rule 5).
    await page.locator('[data-testid="stack-tab"][data-panel="builtin/hierarchy"]').click();
    await page.waitForFunction(() => !document.querySelector('[data-leaf="builtin/hierarchy"]').classList.contains("hidden"));
    const afterTab = await boxes();
    check("layout: a tab click shows Hierarchy and hides Floor view in the same box",
        afterTab["builtin/office-room"].hidden && JSON.stringify({ ...afterTab["builtin/office-room"], hidden: 0 }) === JSON.stringify({ ...afterTab["builtin/hierarchy"], hidden: 0 }));
    await page.locator('[data-testid="stack-tab"][data-panel="builtin/office-room"]').click();

    // ---- L-5: a switch of the layout and 3 moves with a live session. ----
    const ceo = await M("startSession", TOWER, "ceo");
    await page.waitForSelector(`.pane[data-session="${ceo}"] .xterm`);
    await page.waitForFunction(() => window.__towerMockCalls.some((c) => c.command === "session_attach"));
    await page.waitForFunction((id) => document.querySelector(`.pane[data-session="${id}"] .xterm-rows`)?.textContent.includes("Agent Tower mock terminal"), ceo, { timeout: 10000 });
    await page.evaluate((id) => (document.querySelector(`.pane[data-session="${id}"] .xterm`).__towerMark = "L-5"), ceo);
    const attach0 = await calls("session_attach");
    check("L-5: one attach for the live session before the changes", attach0 === 1, String(attach0));
    check("L-5: the switch to focus works", (await L("switchTo", "focus")) === true && (await L("name")) === "focus");
    await page.waitForFunction(() => document.querySelector('[data-testid="layout-host"]')?.dataset.layout === "focus");
    const moves = [
        await L("move", [2], { kind: "edge", side: "left" }),
        await L("move", await L("pathOf", "builtin/team-activity"), { kind: "edge", side: "right" }),
        await L("move", await L("pathOf", "builtin/agents"), { kind: "tab", target: await L("pathOf", "builtin/task-board") }),
    ];
    await page.waitForTimeout(300);
    const term = await page.evaluate((id) => {
        const all = document.querySelectorAll(`.pane[data-session="${id}"] .xterm`);
        return { count: all.length, mark: all[0]?.__towerMark ?? null, text: document.querySelector(`.pane[data-session="${id}"] .xterm-rows`)?.textContent ?? "" };
    }, ceo);
    check("L-5: the 3 moves happen", moves.every((m) => m === true), JSON.stringify(moves));
    check("L-5: session_attach was called 1 time in total, and the xterm instance is the same",
        (await calls("session_attach")) === 1 && term.count === 1 && term.mark === "L-5", JSON.stringify({ attach: await calls("session_attach"), ...term, text: undefined }));
    check("L-5: the terminal keeps its text", term.text.includes("Agent Tower mock terminal"), term.text.slice(0, 80));
    await page.screenshot({ path: join(shots, "layout-focus-moved-1280.png") });

    // ---- L-12: a terminal in a box of 38 x 38 px is clipped at its box. ----
    // The check runs in one task: the terminal has no time to fit again, so its content is still wider than the box.
    const clip = await page.evaluate(() => {
        const box = document.querySelector('[data-leaf="terminal"]');
        box.style.width = "38px";
        box.style.height = "38px";
        const r = box.getBoundingClientRect();
        // The content that goes out of the box, and one point in the part that goes out of each.
        const points = [...box.querySelectorAll("*")]
            .map((e) => e.getBoundingClientRect())
            .filter((b) => b.width > 0 && b.height > 0 && (b.right > r.right + 4 || b.bottom > r.bottom + 4))
            .map((b) => (b.right > r.right + 4 ? [r.right + 2, Math.max(b.top, r.top) + 1] : [Math.max(b.left, r.left) + 1, r.bottom + 2]))
            .filter(([x, y]) => x < innerWidth && y < innerHeight);
        const hits = points.filter(([x, y]) => box.contains(document.elementFromPoint(x, y)));
        return { overflow: getComputedStyle(box).overflow, w: r.width, outside: points.length, hitInside: hits.length };
    });
    check("L-12: content of the terminal goes out of its 38 x 38 px box, and no point of it out of the box can be hit (the box clips)",
        clip.overflow === "hidden" && clip.w === 38 && clip.outside > 0 && clip.hitInside === 0, JSON.stringify(clip));

    // ---- L-8: the app bar is outside the layout: a question of another floor turns it amber in each layout. ----
    const bar = page.locator('[data-testid="top-strip"]');
    for (const [label, prepare] of [
        ["default", async () => {}],
        ["focus", async () => L("switchTo", "focus")],
        ["a layout with no building", async () => L("remove", await L("pathOf", "builtin/building"))],
    ]) {
        await fresh();
        const ok = await prepare();
        if (label !== "default") check(`L-8 (${label}): the layout change works`, ok === true);
        const leaves = Object.keys(await boxes());
        if (label === "a layout with no building") check("L-8: the layout has no building", !leaves.includes("builtin/building"), JSON.stringify(leaves));
        await M("askQuestion", SECOND, "ceo", { subject: "Merge T-12 now?" });
        await page.waitForFunction(() => document.querySelector('[data-testid="top-strip"]')?.dataset.mode === "question");
        const place = await bar.evaluate((el) => {
            const r = el.getBoundingClientRect();
            return { y: r.y, w: r.width, inHost: el.closest('[data-testid="layout-host"]') !== null };
        });
        check(`L-8 (${label}): a question of another floor turns the app bar amber, and the bar is outside the layout`,
            isAmber(await bar.evaluate((e) => getComputedStyle(e).backgroundColor)) && place.y === 0 && place.w === 1280 && !place.inHost, JSON.stringify(place));
    }

    // ---- L-6: a test frame as a leaf: 0 new loads after 8 moves and a tab switch. ----
    await fresh();
    await page.evaluate(() => {
        window.__frameLoads = [];
        addEventListener("message", (e) => {
            if (e.data?.source === "tower-test-frame" && e.data.kind === "load") window.__frameLoads.push(e.data.token);
        });
    });
    check("L-6: the test frame goes into the layout as a tab of the task board stack", (await L("add", "test/frame", { kind: "tab", target: await L("pathOf", "builtin/task-board") })) === true);
    await page.waitForFunction(() => window.__frameLoads.length >= 1, null, { timeout: 10000 });
    const where = () => L("pathOf", "test/frame");
    const drops = [
        async () => ({ kind: "edge", side: "right" }),
        async () => ({ kind: "edge", side: "left" }),
        async () => ({ kind: "split", target: await L("pathOf", "builtin/agents"), side: "bottom" }),
        async () => ({ kind: "tab", target: await L("pathOf", "builtin/task-board") }),
        async () => ({ kind: "split", target: await L("pathOf", "builtin/office-room"), side: "right" }),
        async () => ({ kind: "tab", target: await L("pathOf", "builtin/office-room") }),
        async () => ({ kind: "edge", side: "right" }),
        async () => ({ kind: "split", target: await L("pathOf", "builtin/task-board"), side: "top" }),
    ];
    const done = [];
    for (const drop of drops) {
        done.push(await L("move", await where(), await drop()));
        await page.waitForTimeout(80);
    }
    // The tab switch: the frame in a stack, then another tab in front of it and back.
    await L("move", await where(), { kind: "tab", target: await L("pathOf", "builtin/task-board") });
    const at = await where();
    const stack = at.slice(0, -1);
    await L("setActive", stack, 0);
    await page.waitForTimeout(150);
    await L("setActive", stack, at[at.length - 1]);
    await page.waitForTimeout(400);
    const frames = await page.evaluate(() => ({ loads: window.__frameLoads.length, frames: document.querySelectorAll('[data-testid="test-frame"]').length }));
    check("L-6: the 8 moves happen", done.every((d) => d === true), JSON.stringify(done));
    check("L-6: 0 new load events of the frame after 8 moves and a tab switch", frames.loads === 1 && frames.frames === 1, JSON.stringify(frames));
    await page.screenshot({ path: join(shots, "layout-frame-1280.png") });
}
