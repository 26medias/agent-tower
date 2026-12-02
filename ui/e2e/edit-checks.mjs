// Checks of the edit mode of the layout (V1-M1.5, T-118; design note 5 and 10 M1 steps 9 to 15, 22 to 24; docs/spec.md
// 11.4 rules 6, 10 and 12): the proofs L-7, L-11 and L-13, with a real pointer and real keys.
// `mock-page.mjs` calls `editChecks` with its own page and the mock backend.
import { join } from "node:path";

const TOWER = "/home/demo/tower";

export async function editChecks({ page, check, url, shots }) {
    const M = (name, ...args) => page.evaluate(([n, a]) => window.__towerMock[n](...a), [name, args]);
    const L = (name, ...args) => page.evaluate(([n, a]) => window.__towerLayout[n](...a), [name, args]);
    const tree = () => L("tree").then((t) => JSON.stringify(t));
    const writes = () => page.evaluate(() => window.__towerMockCalls.filter((x) => x.command === "pty_write").length);
    const inXterm = () => page.evaluate(() => document.activeElement?.closest('[data-leaf="terminal"] .pane:not(.hidden) .xterm') != null);
    const editing = () => page.evaluate(() => document.querySelector('[data-testid="layout-host"]').dataset.edit === "true");
    const box = (selector) => page.locator(selector).first().boundingBox();
    const fresh = async () => {
        await page.evaluate(() => localStorage.clear());
        await page.setViewportSize({ width: 1280, height: 800 });
        await page.goto(url);
        await page.waitForSelector(".storey.on");
        await page.waitForFunction(() => window.__towerLayout !== undefined);
    };
    const startCeo = async () => {
        const id = await M("startSession", TOWER, "ceo");
        await page.waitForFunction((s) => document.querySelector(`.pane[data-session="${s}"] .xterm-rows`)?.textContent.includes("Agent Tower mock terminal"), id, { timeout: 10000 });
        await page.waitForTimeout(300);
        return id;
    };
    const focusTerminal = async () => {
        const t = await box('[data-leaf="terminal"] .pane:not(.hidden)');
        await page.mouse.click(t.x + t.width / 2, t.y + t.height / 2);
        await page.waitForTimeout(150);
    };
    /** A pointer drag of a tab title of the edit mode to a window point, in steps, with the button held. */
    const dragTab = async (panel, x, y, { release = true } = {}) => {
        const b = await box(`[data-testid="edit-tab"][data-panel="${panel}"]`);
        await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
        await page.mouse.down();
        await page.mouse.move(b.x + b.width / 2 + 20, b.y + b.height / 2 + 20, { steps: 3 });
        await page.mouse.move(x, y, { steps: 8 });
        await page.waitForTimeout(80);
        const preview = await page.locator('[data-testid="drop-preview"]').boundingBox();
        if (release) await page.mouse.up();
        await page.waitForTimeout(120);
        return preview;
    };

    // ================= Step 9: Ctrl+Shift+L, the headers, a key does not go to the terminal =================
    await fresh();
    await startCeo();
    await focusTerminal();
    const writes0 = await writes();
    await page.keyboard.press("Control+Shift+L");
    await page.waitForTimeout(200);
    const heads = await page.evaluate(() => ({
        heads: document.querySelectorAll('[data-testid="edit-head"]').length,
        inert: [...document.querySelectorAll('[data-testid="leaf-box"]')].every((b) => b.inert),
        bar: document.querySelector('[data-testid="edit-bar"]')?.textContent.trim(),
        settings: document.querySelector(".settings") !== null,
    }));
    check("Edit step 9: Ctrl+Shift+L starts the edit mode: the edit bar shows, Settings hides, each of the 7 units (8 panels) has a header, each content is inert",
        (await editing()) && heads.heads === 7 && heads.inert && /edit layout/i.test(heads.bar ?? "") && !heads.settings, JSON.stringify(heads));
    await page.keyboard.type("xy");
    await page.waitForTimeout(200);
    check("Edit step 9: a key typed in the edit mode does not go to the terminal (no pty_write)", (await writes()) === writes0, `${writes0} -> ${await writes()}`);
    const lock = await page.evaluate(() => {
        const head = document.querySelector('[data-testid="edit-tab"][data-panel="terminal"]').closest('[data-testid="edit-head"]');
        return { remove: head.querySelector('[data-testid="edit-remove"]') !== null, locked: head.querySelector('[data-testid="edit-locked"]')?.title };
    });
    check("Edit step 15: the terminal header has no × and shows (locked) with the tooltip of E8",
        !lock.remove && lock.locked === "The terminal is a part of the app. You can move it. You cannot remove it.", JSON.stringify(lock));
    await page.screenshot({ path: join(shots, "edit-mode-1280.png") });

    // ================= Step 10: drag Tasks to the left window edge, Team activity to the bottom zone of the terminal =================
    const start = await tree();
    const p1 = await dragTab("builtin/task-board", 8, 420);
    const t1 = await L("tree");
    check("Edit step 10: the preview of the left window edge shows before the drop (x 0, full height, 240 px or more)",
        p1 !== null && p1.x <= 1 && p1.width >= 239 && p1.height > 600, JSON.stringify(p1));
    check("Edit step 10: Tasks is a new column at the left window edge", t1.type === "row" && JSON.stringify(t1.children[0]).includes("builtin/task-board"), JSON.stringify(t1).slice(0, 160));
    const term = await box('[data-testid="leaf-box"][data-leaf="terminal"]');
    const p2 = await dragTab("builtin/team-activity", term.x + term.width / 2, term.y + term.height * 0.9);
    const boxes = await page.evaluate(() => {
        const r = (k) => document.querySelector(`[data-leaf="${k}"]`).getBoundingClientRect();
        return { team: r("builtin/team-activity"), term: r("terminal") };
    });
    check("Edit step 10: the preview of the bottom zone of the terminal shows, then Team activity is under the terminal, in its column",
        p2 !== null && Math.abs(p2.x - term.x) <= 1 && p2.y > term.y + term.height / 3 &&
            boxes.team.y >= boxes.term.y + boxes.term.height - 1 && Math.abs(boxes.team.x - boxes.term.x) <= 1,
        JSON.stringify({ p2, ...boxes }));

    // ================= Step 12: remove Hierarchy with ×, then add it back from the catalog =================
    await page.locator('[data-testid="edit-tab"][data-panel="builtin/hierarchy"]').click();
    const head = page.locator('[data-testid="edit-head"]', { has: page.locator('[data-testid="edit-tab"][data-panel="builtin/hierarchy"]') });
    await head.locator('[data-testid="edit-remove"]').click();
    const gone = (await L("pathOf", "builtin/hierarchy")) === undefined;
    await page.locator('[data-testid="edit-add"]').click();
    await page.waitForSelector('[data-testid="panel-catalog"]');
    const placed = await page.locator('[data-testid="catalog-card"][data-panel="builtin/agents"]').textContent();
    await page.locator('[data-testid="catalog-card"][data-panel="builtin/hierarchy"] [data-testid="catalog-add"]').click();
    const back = (await L("pathOf", "builtin/hierarchy")) !== undefined;
    check("Edit step 12: × removes Hierarchy, the catalog shows Agents as \"in the layout\", and Add puts Hierarchy back",
        gone && back && placed.includes("in the layout"), JSON.stringify({ gone, back, placed }));
    await page.locator('[data-testid="catalog-search"]').fill("zzz");
    check("Edit: a search with no result shows \"No panel has this name.\"", (await page.locator('[data-testid="catalog-none"]').textContent()) === "No panel has this name.");
    await page.screenshot({ path: join(shots, "edit-catalog-1280.png") });
    await page.locator('[data-testid="panel-catalog"] .close').click();

    // ================= Step 13: one move with the keyboard only =================
    const beforeKeys = await tree();
    await page.locator('[data-testid="edit-tab"][data-panel="builtin/agents"]').focus();
    await page.keyboard.press("Enter");
    await page.keyboard.press("Shift+ArrowRight");
    const keyPreview = await page.locator('[data-testid="drop-preview"]').boundingBox();
    await page.keyboard.press("Escape");
    const putBack = (await tree()) === beforeKeys && (await editing());
    await page.locator('[data-testid="edit-tab"][data-panel="builtin/agents"]').focus();
    await page.keyboard.press("Enter");
    await page.keyboard.press("Shift+ArrowRight");
    await page.keyboard.press("Enter");
    const t3 = await L("tree");
    check("Edit step 13: Enter picks Agents up, Shift+→ shows the right edge preview, Esc puts it back (the mode stays), and Enter drops it at the right edge",
        keyPreview !== null && keyPreview.x + keyPreview.width >= 1279 && putBack && JSON.stringify(t3.children[t3.children.length - 1]).includes("builtin/agents"),
        JSON.stringify({ keyPreview, putBack }));
    // Tab goes to the next zone (left), the arrows go to the next target unit. The left zone of a unit shows when the
    // unit has room for both minimums: the first such target shows a half-width preview at its left.
    const beforeZone = await tree();
    await page.locator('[data-testid="edit-tab"][data-panel="builtin/floors"]').focus();
    await page.keyboard.press("Enter");
    await page.keyboard.press("Tab");
    let zone = null;
    for (let i = 0; i < 8 && zone === null; i++) {
        await page.keyboard.press("ArrowRight");
        zone = await page.evaluate(() => {
            const r = document.querySelector('[data-testid="drop-preview"]')?.getBoundingClientRect();
            return r ? { x: r.x, y: r.y, w: r.width, h: r.height } : null;
        });
    }
    const units = await page.evaluate(() => [...document.querySelectorAll('[data-testid="edit-head"]')].map((h) => {
        const r = h.getBoundingClientRect();
        return { x: r.x, w: r.width };
    }));
    await page.keyboard.press("Escape");
    check("Edit step 13: Tab chooses the left zone and the arrows choose the target: a half-width preview at the left of a unit; Esc changes nothing",
        zone !== null && units.some((u) => Math.abs(u.x - zone.x) <= 1 && Math.abs(u.w / 2 - zone.w) <= 1) && (await tree()) === beforeZone, JSON.stringify(zone));

    // ================= Step 14: Undo takes back the last step, Cancel puts back the start =================
    await page.locator('[data-testid="edit-undo"]').click();
    const undone = (await tree()) === beforeKeys;
    await page.keyboard.press("Control+Shift+Z");
    const redone = (await tree()) !== beforeKeys;
    await page.locator('[data-testid="edit-cancel"]').click();
    check("Edit step 14: Undo takes back the keyboard move, Ctrl+Shift+Z redoes it, and Cancel puts back the tree of the start and leaves",
        undone && redone && (await tree()) === start && !(await editing()), JSON.stringify({ undone, redone }));

    // ================= Step 11 and L-13 (the end of the edit mode): a live session, the text, the focus =================
    await focusTerminal();
    const text0 = await page.evaluate(() => document.querySelector('[data-leaf="terminal"] .pane:not(.hidden) .xterm-rows').textContent);
    await page.keyboard.press("Control+Shift+L");
    await dragTab("builtin/task-board", 8, 420);
    await page.locator('[data-testid="edit-done"]').click();
    await page.waitForTimeout(300);
    const text1 = await page.evaluate(() => document.querySelector('[data-leaf="terminal"] .pane:not(.hidden) .xterm-rows').textContent);
    check("L-13 / step 11: after a move and Done the terminal shows the same text and has the keyboard focus",
        text0 === text1 && (await inXterm()) && !(await editing()), JSON.stringify({ same: text0 === text1, focus: await inXterm() }));

    // ================= L-13: a layout switch and a click on a tab give the focus back =================
    await focusTerminal();
    await L("switchTo", "focus");
    await page.waitForTimeout(300);
    const afterSwitch = await inXterm();
    await L("switchTo", "default");
    await page.waitForTimeout(300);
    await focusTerminal();
    await page.locator('[data-testid="stack-tab"][data-panel="builtin/floors"]').click();
    await page.waitForTimeout(300);
    const afterTab = await inXterm();
    await focusTerminal();
    const h = await box('[data-testid="layout-host"] > [role="separator"][aria-orientation="vertical"]');
    await page.mouse.move(h.x + h.width / 2, h.y + 300);
    await page.mouse.down();
    await page.mouse.move(h.x + h.width / 2 + 40, h.y + 300, { steps: 5 });
    await page.mouse.up();
    await page.waitForTimeout(300);
    const afterResize = await inXterm();
    check("L-13: with the focus in the terminal, a layout switch, a click on a tab of another stack and a drag of a line each give the focus back to the terminal",
        afterSwitch && afterTab && afterResize, JSON.stringify({ afterSwitch, afterTab, afterResize }));

    // ================= L-13 / step 23: no focus: the sign, no key to the agent, a click on the chip =================
    await focusTerminal();
    const search = page.locator('input[placeholder="Search tasks"]').first();
    await search.click();
    const board = await box('[data-leaf="builtin/task-board"]');
    await page.mouse.click(board.x + board.width / 2, board.y + board.height - 20);
    const early = await page.locator('[data-testid="no-focus"]').count();
    await page.waitForTimeout(450);
    const sign = await page.evaluate(() => {
        const o = document.querySelector('[data-testid="no-focus"]');
        const chip = document.querySelector('[data-testid="no-focus-chip"]');
        return { outline: o ? getComputedStyle(o).outlineStyle : null, chip: chip?.textContent.trim() ?? null };
    });
    const w0 = await writes();
    await page.keyboard.type("q");
    await page.waitForTimeout(200);
    const noKey = (await writes()) === w0;
    if ((await page.locator('[data-testid="no-focus-chip"]').count()) > 0) await page.locator('[data-testid="no-focus-chip"]').click();
    else await focusTerminal();
    await page.waitForTimeout(100);
    const healed = (await inXterm()) && (await page.locator('[data-testid="no-focus"]').count()) === 0;
    await page.keyboard.type("r");
    await page.waitForTimeout(200);
    check("L-13 / step 23: with no focus the sign shows after 300 ms (dashed outline, \"Click here to type\"), a key goes nowhere, and a click on the chip gives the focus back",
        early === 0 && sign.outline === "dashed" && sign.chip === "Click here to type" && noKey && healed && (await writes()) > w0,
        JSON.stringify({ early, sign, noKey, healed }));
    await page.screenshot({ path: join(shots, "edit-no-focus-1280.png") });

    // ================= L-11 / step 24: a drag that ends outside the window is cancelled =================
    await page.keyboard.press("Control+Shift+L");
    const before11 = await tree();
    const b = await box('[data-testid="edit-tab"][data-panel="builtin/agents"]');
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await page.mouse.down();
    await page.mouse.move(600, 500, { steps: 6 });
    await page.mouse.move(640, -40, { steps: 6 });
    await page.mouse.up();
    await page.waitForTimeout(150);
    const out = { same: (await tree()) === before11, selection: await page.evaluate(() => String(window.getSelection())), undo: await page.locator('[data-testid="edit-undo"]').isDisabled(), cover: await page.locator('[data-testid="drag-cover"]').count() };
    check("L-11 / step 24: a release outside the window leaves the tree as it was, selects no text, adds no Undo step, and removes the cover",
        out.same && out.selection === "" && out.undo && out.cover === 0, JSON.stringify(out));
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await page.mouse.down();
    await page.mouse.move(600, 500, { steps: 6 });
    await page.evaluate(() => document.querySelector('[data-testid="edit-tab"][data-panel="builtin/agents"]').dispatchEvent(new PointerEvent("pointercancel", { pointerId: 1, bubbles: true })));
    await page.mouse.move(640, 520, { steps: 2 });
    await page.mouse.up();
    await page.waitForTimeout(150);
    check("L-11: a pointercancel during a drag leaves the tree as it was", (await tree()) === before11 && (await page.locator('[data-testid="drag-cover"]').count()) === 0);
    // A catalog card has text. A drag from its title that ends outside the window selects no text and adds nothing:
    // for a card that is in the layout (Agents: no drag) and for a card that is not (Hierarchy: the drag path).
    await page.locator('[data-testid="edit-add"]').click();
    const cardDrag = async (panel) => {
        const before = await tree();
        const title = await page.locator(`[data-testid="catalog-card"][data-panel="${panel}"] .title`).boundingBox();
        await page.mouse.move(title.x + 2, title.y + title.height / 2);
        await page.mouse.down();
        await page.mouse.move(title.x - 200, title.y + 200, { steps: 8 });
        await page.mouse.move(-30, 300, { steps: 6 });
        await page.mouse.up();
        await page.waitForTimeout(150);
        const r = { same: (await tree()) === before, selection: await page.evaluate(() => String(window.getSelection())) };
        await page.evaluate(() => window.getSelection().removeAllRanges());
        return r;
    };
    const placedCard = await cardDrag("builtin/agents");
    // The drawer covers the right of the layout: Delete on the focused tab title removes Hierarchy.
    await page.locator('[data-testid="edit-tab"][data-panel="builtin/hierarchy"]').focus();
    await page.keyboard.press("Delete");
    const removedByKey = (await L("pathOf", "builtin/hierarchy")) === undefined;
    const freeCard = await cardDrag("builtin/hierarchy");
    check("L-11: a drag of a catalog card from its title that ends outside the window selects no text and changes nothing (a placed card, and a card to add)",
        removedByKey && placedCard.same && placedCard.selection === "" && freeCard.same && freeCard.selection === "", JSON.stringify({ removedByKey, placedCard, freeCard }));
    await page.locator('[data-testid="panel-catalog"] .close').click();
    await page.keyboard.press("Escape");
    check("Edit: Esc with nothing picked up cancels the mode", !(await editing()));

    // ================= Rule 12 for a line: a release outside the window puts the line back =================
    const h2 = await box('[data-testid="layout-host"] > [role="separator"][aria-orientation="vertical"]');
    const tree12 = await tree();
    await page.mouse.move(h2.x + h2.width / 2, h2.y + 300);
    await page.mouse.down();
    await page.mouse.move(h2.x + 120, h2.y + 300, { steps: 6 });
    await page.mouse.move(h2.x + 120, -40, { steps: 4 });
    await page.mouse.up();
    await page.waitForTimeout(150);
    const tree12b = await tree();
    check("Rule 12: a drag of a line that ends outside the window puts the line back", tree12b === tree12, tree12b === tree12 ? "" : `${tree12.slice(0, 200)} -> ${tree12b.slice(0, 200)}`);

    // ================= L-7: a drag that ends over a test frame lands =================
    await fresh();
    await L("add", "test/frame", { kind: "tab", target: await L("pathOf", "builtin/task-board") });
    await page.waitForSelector('[data-testid="test-frame"]');
    await page.waitForTimeout(500);
    // Out of the edit mode the frame is live: a drag of the line beside it ends over the frame.
    const frame = await box('[data-testid="test-frame"]');
    const lines = await page.locator('[data-testid="layout-host"] > [role="separator"][aria-orientation="vertical"]').all();
    let line = null;
    for (const l of lines) {
        const r = await l.boundingBox();
        if (Math.abs(r.x + r.width / 2 - frame.x) < 6) line = r;
    }
    const tree7 = await tree();
    await page.mouse.move(line.x + line.width / 2, line.y + 300);
    await page.mouse.down();
    await page.mouse.move(frame.x + 60, line.y + 300, { steps: 8 });
    await page.mouse.move(frame.x + 80, line.y + 320, { steps: 4 });
    const coverDuring = await page.locator('[data-testid="drag-cover"]').count();
    await page.mouse.up();
    await page.waitForTimeout(200);
    const frame2 = await box('[data-testid="test-frame"]');
    const ended = await page.evaluate(() => !document.documentElement.classList.contains("tower-dragging"));
    check("L-7: a drag of a line that ends over the test frame: the cover shows, the page gets the pointer-up (the drag ends), and the new size lands",
        coverDuring === 1 && ended && (await tree()) !== tree7 && frame2.x > frame.x + 40, JSON.stringify({ coverDuring, ended, x: [frame.x, frame2.x] }));
    // In the edit mode: a tab title dropped on the frame's stack header lands as a tab there.
    await page.keyboard.press("Control+Shift+L");
    const frameHead = await box('[data-testid="edit-head"]:has([data-panel="test/frame"])');
    await dragTab("builtin/team-activity", frameHead.x + frameHead.width / 2, frameHead.y + 400);
    const landed = await page.evaluate(() => {
        const stack = window.__towerLayout.pathOf("test/frame").slice(0, -1).join("/");
        return window.__towerLayout.pathOf("builtin/team-activity").slice(0, -1).join("/") === stack;
    });
    check("L-7: in the edit mode a tab title released over the frame lands in the frame's stack", landed);
    await page.keyboard.press("Escape");
}
