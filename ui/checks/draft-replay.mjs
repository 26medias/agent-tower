// Check of T-30, item 5: a click on an agent tab must not show "draft" when the operator typed nothing.
// Case: the scrollback of the session has a colour query (`ESC]11;?`, as a TUI sends at its start). At the
// first click on the tab the app attaches and replays the scrollback; xterm.js answers the old query with
// `ESC]11;rgb:…`. On main that answer goes to `pty_write`, and the draft rule sees printable bytes.
// Runs the mock page in headless Chromium. Exit 1 when a check fails.
// Usage: pnpm exec vite dev --port 1440 --strictPort (other shell), then: node checks/draft-replay.mjs
import { chromium } from "playwright-core";
import { existsSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const url = process.env.CHECK_URL ?? "http://127.0.0.1:1440";

function findChrome() {
    if (process.env.E2E_CHROME) return process.env.E2E_CHROME;
    const cache = join(homedir(), ".cache", "ms-playwright");
    const dirs = readdirSync(cache).filter((d) => /^chromium-\d+$/.test(d)).sort().reverse();
    for (const d of dirs) {
        const p = join(cache, d, "chrome-linux64", "chrome");
        if (existsSync(p)) return p;
    }
    return undefined;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const failures = [];
function check(name, ok, detail = "") {
    console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `  (${detail})` : ""}`);
    if (!ok) failures.push(name);
}

const browser = await chromium.launch({ executablePath: findChrome(), headless: true });
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
await page.goto(url);
await page.waitForFunction(() => globalThis.__towerMock && document.querySelector('[data-testid="floor-open"]'));
await page.evaluate(() => globalThis.__towerMock.freeze(true));
// The floor list is in a `<details>` that starts closed (BuildingColumn.svelte, W1.2 port): open it first.
async function openFloor(p) {
    await page.evaluate(() => document.querySelectorAll("details.floors").forEach((d) => (d.open = true)));
    await page.locator(`li[data-path="${p}"] [data-testid="floor-open"]`).click();
}
// Another floor is open, so the new session is not shown and not attached.
await openFloor("/home/demo/tower");
await sleep(300);
const path = "/home/demo/second";

// A session that is idle, with a colour query in its output.
const id = await page.evaluate((p) => globalThis.__towerMock.startSession(p, "ceo"), path);
await page.evaluate((i) => {
    globalThis.__towerMock.setStatus(i, "idle");
    globalThis.__towerMock.output(i, "\x1b[?1049h\x1b]11;?\x07\x1b[c\x1b[?1004hsome output\r\n");
}, id);
await sleep(200);
// Open its floor and click its tab: the app attaches and replays the scrollback.
const writesBefore = await page.evaluate(() => (globalThis.__towerMockCalls ?? []).filter((c) => c.command === "pty_write").length);
const attachBefore = await page.evaluate(() => (globalThis.__towerMockCalls ?? []).filter((c) => c.command === "session_attach").length);
await openFloor(path);
await sleep(300);
await page.locator(`.tabs .tab[data-session="${id}"] button.main`).click();
await sleep(800);
const attached = await page.evaluate(
    ([before, sid]) => (globalThis.__towerMockCalls ?? []).filter((c) => c.command === "session_attach").slice(before).some((c) => c.args.sessionId === sid),
    [attachBefore, id],
);
check("the click attached the session (the scrollback was replayed)", attached);

const writes = await page.evaluate(
    (before) =>
        (globalThis.__towerMockCalls ?? [])
            .filter((c) => c.command === "pty_write")
            .slice(before)
            .map((c) => atob(c.args.data)),
    writesBefore,
);
check("no colour answer goes to pty_write after the click", !writes.some((w) => w.includes("]11;rgb:")), JSON.stringify(writes));
// A focus report (`ESC[I`, `ESC[O`) after the replay is live: the program asked for it with `ESC[?1004h`, and a live
// program gets its live answers (`forwardInput`). The answers to the OLD queries of the scrollback must not go.
const replayed = writes.filter((w) => w !== "\x1b[I" && w !== "\x1b[O");
check("no answer to an old query of the scrollback goes to pty_write after the click", replayed.length === 0, JSON.stringify(writes));
const draft = await page.locator(`.tabs .tab[data-session="${id}"] .mark.draft`).count();
check('the tab shows no "draft"', draft === 0);

// Operator input still goes: a key in the terminal.
await page.keyboard.press("x");
await sleep(300);
const after = await page.evaluate(
    (before) =>
        (globalThis.__towerMockCalls ?? [])
            .filter((c) => c.command === "pty_write")
            .slice(before)
            .map((c) => atob(c.args.data)),
    writesBefore,
);
check("a key of the operator goes to pty_write", after.includes("x"), JSON.stringify(after));

await browser.close();
if (failures.length > 0) {
    console.log(`${failures.length} check(s) failed`);
    process.exit(1);
}
console.log("all checks passed");
