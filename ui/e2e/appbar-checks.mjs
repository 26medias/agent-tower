// Checks of the app bar of V1-M1 (design note `docs/design/v1-layout-mods-theme.md` 3, spec 11.4 rule 9, T-117).
// The bar is one row over the full width of the window, above the layout: the logo, the floor menu, the empty place of
// the project tabs (rule R2 of `docs/plan-v1.md` 1a), the path, the attention block and "Settings".
// Proof L-8 (the part of the default screen): a question of another floor turns the bar amber, and the bar is not a part
// of the layout below it. `mock-page.mjs` calls `appbarChecks` with its own page and the mock backend.
import { join } from "node:path";

const TOWER = "/home/demo/tower";
const SECOND = "/home/demo/second";

export async function appbarChecks({ page, check, url, shots }) {
    const M = (name, ...args) => page.evaluate(([n, a]) => window.__towerMock[n](...a), [name, args]);
    const rgb = (css) => (css.match(/\d+(\.\d+)?/g) ?? []).slice(0, 3).map(Number);
    const isAmber = (css) => {
        const [r, g, b] = rgb(css);
        return r >= 240 && g >= 180 && g <= 235 && b >= 90 && b <= 175;
    };
    const bar = page.locator('[data-testid="top-strip"]');
    const menuButton = page.locator('[data-testid="floor-menu"]');
    const menu = page.locator('[data-testid="floor-menu-list"]');

    await page.evaluate(() => localStorage.clear());
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(url);
    await page.waitForSelector(".storey.on");

    // The place of the bar: the full width, at the top, outside the grid of the layout.
    const place = await page.evaluate(() => {
        const el = document.querySelector('[data-testid="top-strip"]');
        const r = el.getBoundingClientRect();
        const app = document.querySelector('[data-testid="layout-host"]').getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height, inLayout: el.closest('[data-testid="layout-host"]') !== null, appTop: app.top };
    });
    check("app bar: one row of 30 px over the full width of the window, at the top", place.x === 0 && place.y === 0 && place.w === 1280 && place.h === 30, JSON.stringify(place));
    check("app bar: it is outside the layout, and the layout starts under it", !place.inLayout && place.appTop === 30, JSON.stringify(place));
    const order = await bar.evaluate((el) => [...el.children].map((c) => c.dataset.testid ?? c.className.split(" ").find((n) => !n.startsWith("svelte-")) ?? c.tagName));
    // Changed on purpose (T-119): the menu `Layout ▾` is between the attention slot and Settings (design note 3).
    check("app bar: logo, mock badge, floor menu, place of the project tabs, path, attention slot, Layout, Settings", JSON.stringify(order) === JSON.stringify(["logo", "mock", "floor-menu", "project-tabs", "path", "slot", "layout-menu", "ghost"]), JSON.stringify(order));
    check("app bar: the floor menu shows the name of the open floor and the path follows it",
        (await menuButton.locator(".name").innerText()) === "Demo Tower" && (await bar.locator(".path").innerText()) === TOWER);
    check("app bar: the place of the project tabs is there and empty (rule R2)", (await page.locator('[data-testid="project-tabs"]').evaluate((e) => e.childElementCount)) === 0);
    check("app bar: Settings is in the bar, and the building column has no Settings and no logo",
        (await bar.locator('button[aria-label="Settings"]').count()) === 1 && (await page.locator('.column button[aria-label="Settings"], .column h1.logo').count()) === 0);
    await bar.locator('button[aria-label="Settings"]').click();
    await page.locator('[role="dialog"][aria-label="Settings"]').waitFor();
    check("app bar: Settings opens the settings panel", true);
    await page.keyboard.press("Escape");
    await page.locator('[role="dialog"][aria-label="Settings"]').waitFor({ state: "detached" });

    // L-8, the default screen: a question of ANOTHER floor turns the whole bar amber.
    check("L-8: no question yet, the bar is not amber", (await bar.getAttribute("data-mode")) === "idle" && !isAmber(await bar.evaluate((e) => getComputedStyle(e).backgroundColor)));
    await M("askQuestion", SECOND, "ceo", { subject: "Merge T-12 now?" });
    await page.waitForFunction(() => document.querySelector('[data-testid="top-strip"]')?.dataset.mode === "question");
    check("L-8: a question of another floor turns the whole app bar amber", isAmber(await bar.evaluate((e) => getComputedStyle(e).backgroundColor)));
    check("L-8: the question button is in the app bar", (await bar.locator('[data-testid="question-button"]').count()) === 1);
    await page.screenshot({ path: join(shots, "appbar-question-1280.png") });

    // The floor menu (design note 3.2). A live session of the other floor asks, so its row has a count line.
    const asking = await M("startSession", SECOND, "ceo");
    await M("setStatus", asking, "question");
    await menuButton.click();
    await menu.waitFor();
    const rows = menu.locator('button[role="menuitem"][data-path]');
    const info = await menu.evaluate((el) => {
        const r = el.getBoundingClientRect();
        const current = el.querySelector('[data-current="true"]');
        return {
            w: r.width,
            rows: el.querySelectorAll("button[data-path]").length,
            current: current?.dataset.path,
            border: current ? getComputedStyle(current).borderLeftColor : null,
            focus: document.activeElement?.dataset.path ?? null,
            missingDisabled: [...el.querySelectorAll("button[data-path].missing")].every((b) => b.disabled),
            missing: el.querySelectorAll("button[data-path].missing").length,
        };
    });
    check("floor menu: 320 px wide, one row for each known floor", info.w === 320 && info.rows === (await page.locator(".storey").count()), JSON.stringify(info));
    check("floor menu: the open floor has the accent border and the focus", info.current === TOWER && info.focus === TOWER && info.border !== "rgba(0, 0, 0, 0)", JSON.stringify(info));
    check("floor menu: a missing floor is there and cannot open", info.missing >= 1 && info.missingDisabled, JSON.stringify(info));
    check("floor menu: the row of the other floor has the count line of the floors list",
        (await rows.filter({ hasText: "Second Floor" }).locator(".count").innerText()).replace(/\s+/g, " ").trim() === "1 live, 1 asks");
    check("floor menu: it has the row Open a folder...", (await menu.locator(".open-folder").innerText()).trim() === "Open a folder...");
    await page.screenshot({ path: join(shots, "appbar-floor-menu-1280.png") });
    await page.keyboard.press("Escape");
    await menu.waitFor({ state: "detached" });
    check("floor menu: Esc closes it and gives the focus back to the button", await menuButton.evaluate((b) => document.activeElement === b));

    // Keys: Down moves to the next floor, Enter opens it.
    await menuButton.click();
    await menu.waitFor();
    const second = await page.evaluate(() => [...document.querySelectorAll('[data-testid="floor-menu-list"] button[data-path]:not(:disabled)')].map((b) => b.dataset.path));
    let steps = 0;
    while ((await page.evaluate(() => document.activeElement?.dataset.path)) !== SECOND && steps < second.length) {
        await page.keyboard.press("ArrowDown");
        steps += 1;
    }
    await page.keyboard.press("Enter");
    await page.waitForSelector(`.storey.on[data-path="${SECOND}"]`);
    check("floor menu: Down and Enter open another floor, and the menu closes",
        (await menuButton.locator(".name").innerText()) === "Second Floor" && (await menu.count()) === 0 && steps >= 1);
    // A click outside closes the menu.
    await menuButton.click();
    await menu.waitFor();
    await page.mouse.click(640, 500);
    await menu.waitFor({ state: "detached" });
    check("floor menu: a click outside closes it", true);
    await menuButton.click();
    await menu.locator(`button[data-path="${TOWER}"]`).click();
    await page.waitForSelector(`.storey.on[data-path="${TOWER}"]`);
    check("floor menu: a click on a row opens that floor", (await menuButton.locator(".name").innerText()) === "Demo Tower");

    // A narrow window: Settings shows its icon only.
    await page.setViewportSize({ width: 860, height: 800 });
    const narrow = await bar.locator('button[aria-label="Settings"]').evaluate((b) => ({ label: getComputedStyle(b.querySelector(".label")).display, title: b.title }));
    check("app bar: under 900 px, Settings shows its icon only, with the text in the tooltip", narrow.label === "none" && narrow.title === "Settings", JSON.stringify(narrow));
    await page.screenshot({ path: join(shots, "appbar-860.png") });
    await page.setViewportSize({ width: 1280, height: 800 });
}
