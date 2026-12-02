// Checks of the menu `Layout ▾` (V1-M1.6, T-119; design note 4.6 and 10 M1 steps 17 to 19; docs/spec.md 11.4
// rule 10, proof L-13 for a layout switch), with a real pointer and real keys. Step 16 (a restart keeps the layout)
// needs the real app: the mock keeps no state across a page load.
// `mock-page.mjs` calls `layoutMenuChecks` with its own page and the mock backend.
import { join } from "node:path";

const TOWER = "/home/demo/tower";

export async function layoutMenuChecks({ page, check, url, shots }) {
    const M = (name, ...args) => page.evaluate(([n, a]) => window.__towerMock[n](...a), [name, args]);
    const L = (name, ...args) => page.evaluate(([n, a]) => window.__towerLayout[n](...a), [name, args]);
    const tree = () => L("tree").then((t) => JSON.stringify(t));
    const calls = (command) => page.evaluate((c) => window.__towerMockCalls.filter((x) => x.command === c), command);
    const inXterm = () => page.evaluate(() => document.activeElement?.closest('[data-leaf="terminal"] .pane:not(.hidden) .xterm') != null);
    const box = (selector) => page.locator(selector).first().boundingBox();
    const rows = () => page.evaluate(() => [...document.querySelectorAll('[data-testid="layout-row"]')].map((r) => ({
        name: r.dataset.layout,
        current: r.dataset.current === "true",
        text: r.textContent.replace(/\s+/g, " ").trim(),
    })));
    const openMenu = async () => {
        await page.locator('[data-testid="layout-menu"]').click();
        await page.waitForSelector('[data-testid="layout-menu-list"]');
        await page.waitForTimeout(100);
    };
    const closeMenu = async () => {
        if ((await page.locator('[data-testid="layout-menu-list"]').count()) > 0) await page.keyboard.press("Escape");
        await page.waitForTimeout(80);
    };
    const focusTerminal = async () => {
        const t = await box('[data-leaf="terminal"] .pane:not(.hidden)');
        await page.mouse.click(t.x + t.width / 2, t.y + t.height / 2);
        await page.waitForTimeout(150);
    };
    const dragLine = async (dx) => {
        const h = await box('[data-testid="layout-host"] > [role="separator"][aria-orientation="vertical"]');
        await page.mouse.move(h.x + h.width / 2, h.y + 300);
        await page.mouse.down();
        await page.mouse.move(h.x + h.width / 2 + dx, h.y + 300, { steps: 5 });
        await page.mouse.up();
        await page.waitForTimeout(600);
    };

    await page.evaluate(() => localStorage.clear());
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(url);
    await page.waitForSelector(".storey.on");
    await page.waitForFunction(() => window.__towerLayout !== undefined);
    const id = await M("startSession", TOWER, "ceo");
    await page.waitForFunction((s) => document.querySelector(`.pane[data-session="${s}"] .xterm-rows`)?.textContent.includes("Agent Tower mock terminal"), id, { timeout: 10000 });
    await page.waitForTimeout(300);

    // ================= The menu: the rows, the entries =================
    await openMenu();
    const first = await rows();
    const entries = await page.evaluate(() => ({
        width: Math.round(document.querySelector('[data-testid="layout-menu-list"]').getBoundingClientRect().width),
        edit: document.querySelector('[data-testid="layout-edit"]')?.textContent.replace(/\s+/g, " ").trim(),
        saveAs: document.querySelector('[data-testid="layout-save-as"]')?.textContent.trim(),
        reset: document.querySelector('[data-testid="layout-reset"]')?.textContent.trim(),
        resetOff: document.querySelector('[data-testid="layout-reset"]')?.disabled,
        remove: document.querySelector('[data-testid="layout-remove"]') !== null,
    }));
    check("Menu: Layout ▾ lists Default (active, ●) and Focus, then Edit layout, Save as, and a disabled Reset \"Default\"; no Remove for a built-in layout",
        first.length === 2 && first[0].name === "default" && first[0].current && first[0].text.startsWith("●") && first[1].name === "focus" &&
            entries.width === 260 && entries.edit === "Edit layout Ctrl+Shift+L" && entries.saveAs === "Save as a new layout..." &&
            entries.reset === 'Reset "Default"' && entries.resetOff === true && !entries.remove,
        JSON.stringify({ first, entries }));
    await page.screenshot({ path: join(shots, "layout-menu-1280.png") });
    await closeMenu();

    // ================= A change gives "changed"; Reset needs two clicks (step 19 later) =================
    await dragLine(60);
    await openMenu();
    const changedRow = (await rows())[0];
    check("Menu: after a drag of a line the row Default shows \"changed\" and Reset is on", changedRow.text.endsWith("changed") &&
        !(await page.locator('[data-testid="layout-reset"]').isDisabled()), JSON.stringify(changedRow));
    await closeMenu();

    // ================= Step 17 and L-13: a switch from the menu keeps the session and gives the focus back =================
    await focusTerminal();
    const text0 = await page.evaluate(() => document.querySelector('[data-leaf="terminal"] .pane:not(.hidden) .xterm-rows').textContent);
    const writes0 = (await calls("pty_write")).length;
    await openMenu();
    await page.locator('[data-testid="layout-row"][data-layout="focus"]').click();
    await page.waitForTimeout(400);
    const afterSwitch = {
        name: await L("name"),
        same: text0 === (await page.evaluate(() => document.querySelector('[data-leaf="terminal"] .pane:not(.hidden) .xterm-rows').textContent)),
        focus: await inXterm(),
        stored: (await calls("ui_state_set")).at(-1)?.args,
    };
    await page.keyboard.type("k");
    await page.waitForTimeout(200);
    const typed = (await calls("pty_write")).length > writes0;
    check("L-13 / step 17: Layout ▾ → Focus applies Focus at once and stores it; the terminal keeps its text and has the focus, and a typed key goes to the agent with no click",
        afterSwitch.name === "focus" && afterSwitch.same && afterSwitch.focus && afterSwitch.stored?.layout === "focus" && typed, JSON.stringify({ ...afterSwitch, typed }));
    // Change the floor with the floor menu: the layout stays.
    await page.locator('[data-testid="floor-menu"]').click();
    await page.locator('[data-testid="floor-menu-list"] .row[data-path]:not([data-current="true"]):not(:disabled)').first().click();
    await page.waitForTimeout(500);
    check("Step 17: a change of the floor keeps the layout Focus", (await L("name")) === "focus");
    await page.locator('[data-testid="floor-menu"]').click();
    await page.locator(`[data-testid="floor-menu-list"] .row[data-path="${TOWER}"]`).click();
    await page.waitForTimeout(500);

    // ================= Step 18: Save as a new layout =================
    const focusTree = await tree();
    await openMenu();
    await page.locator('[data-testid="layout-save-as"]').click();
    await page.waitForSelector('[data-testid="save-as-dialog"]');
    await page.locator('[data-testid="save-as-title"]').fill("!!");
    await page.locator('[data-testid="save-as-save"]').click();
    const noLetter = await page.locator('[data-testid="save-as-error"]').textContent();
    await page.locator('[data-testid="save-as-title"]').fill("Mine");
    const fileLine = await page.locator('[data-testid="save-as-file"]').textContent();
    await page.screenshot({ path: join(shots, "layout-save-as-1280.png") });
    await page.locator('[data-testid="save-as-save"]').click();
    await page.waitForTimeout(300);
    const saved = (await calls("layout_save_as")).at(-1)?.args;
    await openMenu();
    const afterSave = await rows();
    await closeMenu();
    check("Step 18: \"!!\" gives \"Use at least one letter or digit.\"; \"Mine\" shows File: layouts/mine.json, is saved with the tree and the title, and is in the menu and active",
        noLetter === "Use at least one letter or digit." && fileLine === "File: layouts/mine.json" && saved?.newName === "mine" &&
            saved?.layout?.title === "Mine" && JSON.stringify(saved?.layout?.root) === focusTree &&
            (await L("name")) === "mine" && afterSave.some((r) => r.name === "mine" && r.current && r.text.includes("Mine")),
        JSON.stringify({ noLetter, fileLine, newName: saved?.newName, afterSave }));
    await openMenu();
    await page.locator('[data-testid="layout-save-as"]').click();
    await page.locator('[data-testid="save-as-title"]').fill("Mine");
    const second = await page.locator('[data-testid="save-as-file"]').textContent();
    await page.keyboard.press("Escape");
    check("Step 18: a second \"Mine\" gets the name mine-2; Esc closes the dialog with no save",
        second === "File: layouts/mine-2.json" && (await page.locator('[data-testid="save-as-dialog"]').count()) === 0 && (await calls("layout_save_as")).length === 1, second);

    // ================= Remove "Mine": two clicks, then Default is active =================
    await openMenu();
    const remove = page.locator('[data-testid="layout-remove"]');
    const removeText = await remove.textContent();
    await remove.click();
    const armed = await remove.textContent();
    const stillThere = (await L("name")) === "mine";
    await remove.click();
    await page.waitForTimeout(300);
    await openMenu();
    const afterRemove = await rows();
    await closeMenu();
    check("Menu: Remove \"Mine\" asks \"Remove \"Mine\"? Click again\", then deletes it; Default is active again",
        removeText.trim() === 'Remove "Mine"' && armed.trim() === 'Remove "Mine"? Click again' && stillThere &&
            (await L("name")) === "default" && !afterRemove.some((r) => r.name === "mine"),
        JSON.stringify({ removeText, armed, afterRemove }));

    // ================= Step 19: Reset "Default" =================
    await dragLine(-50);
    const changedTree = await tree();
    await focusTerminal();
    await openMenu();
    const reset = page.locator('[data-testid="layout-reset"]');
    await reset.click();
    const resetArmed = (await reset.textContent()).trim();
    await reset.click();
    await page.waitForTimeout(400);
    const resetFocus = await inXterm();
    await openMenu();
    const afterReset = (await rows())[0];
    const resetOff = await page.locator('[data-testid="layout-reset"]').isDisabled();
    await closeMenu();
    const resetCall = (await calls("layout_reset")).at(-1)?.args;
    check("Step 19: Reset \"Default\" → \"Reset \"Default\"? Click again\" → the copy is deleted, the tree changes back, the row has no \"changed\", Reset is off, and the terminal has the focus",
        resetArmed === 'Reset "Default"? Click again' && resetCall?.name === "default" && (await tree()) !== changedTree &&
            !afterReset.text.endsWith("changed") && resetOff && resetFocus,
        JSON.stringify({ resetArmed, afterReset, resetOff, call: resetCall?.name, back: (await tree()) !== changedTree, resetFocus }));

    // ================= Edit layout from the menu =================
    await openMenu();
    await page.locator('[data-testid="layout-edit"]').click();
    const editing = await page.evaluate(() => document.querySelector('[data-testid="layout-host"]').dataset.edit === "true");
    const noMenu = (await page.locator('[data-testid="layout-menu"]').count()) === 0;
    await page.locator('[data-testid="edit-done"]').click();
    await page.waitForTimeout(300);
    check("Menu: Edit layout starts the edit mode (the menu button hides); Done gives the focus back to the terminal", editing && noMenu && (await inXterm()), JSON.stringify({ editing, noMenu }));

    // ================= A layout file that an agent adds shows in the menu =================
    await M("addLayout", { layout: 1, name: "agent-made", title: "Agent made", root: (await L("tree")) });
    await page.waitForTimeout(300);
    await openMenu();
    const withAgent = await rows();
    await closeMenu();
    check("Menu: a layout file that an agent adds shows in the menu (mods-changed)", withAgent.some((r) => r.name === "agent-made" && r.text.includes("Agent made")), JSON.stringify(withAgent));

    // ================= A narrow window: the icon only =================
    await page.setViewportSize({ width: 880, height: 700 });
    await page.waitForTimeout(200);
    const narrow = await page.evaluate(() => {
        const b = document.querySelector('[data-testid="layout-menu"]');
        const label = b.querySelector(".label");
        return { label: getComputedStyle(label).display, title: b.title, right: Math.round(b.getBoundingClientRect().right), win: window.innerWidth };
    });
    check("Menu: under 900 px the button shows its icon only, with the text in the tooltip", narrow.label === "none" && narrow.title.startsWith("Layout") && narrow.right < narrow.win, JSON.stringify(narrow));
    await page.setViewportSize({ width: 1280, height: 800 });
}
