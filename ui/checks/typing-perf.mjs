// Measure of T-30: the delay from a key to its echo on the screen, and the main-thread time, with
// many sessions on 3 floors that make output. Runs the mock page in headless Chromium.
// Usage: pnpm exec vite dev --port 1440 --strictPort (other shell), then: node checks/typing-perf.mjs
// Env: PERF_URL (default http://127.0.0.1:1440), PERF_RATE_MS (output period of each busy session, default 100),
//      PERF_KEYS (keys to type, default 40), PERF_JSON (write the result to this file).
//
// The busy sessions get an alternate-screen redraw of about 2 KB each PERF_RATE_MS, like the spinner and the status
// lines of a CLI that works. The operator types in an idle session of the open floor.
import { chromium } from "playwright-core";
import { existsSync, readdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const url = process.env.PERF_URL ?? "http://127.0.0.1:1440";
const rateMs = Number(process.env.PERF_RATE_MS ?? 100);
const keyCount = Number(process.env.PERF_KEYS ?? 40);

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

// The sessions: [floor path, employee slugs]. 3 floors, 15 sessions.
const FLOORS = [
    ["/home/demo/tower", ["ceo", "pm", "eng-sam", "eng-lin"]],
    ["/home/demo/second", ["ceo"]],
    ["/home/demo/big", ["ceo", "pm", "eng-1", "eng-2", "eng-3", "eng-4", "des-1", "des-2", "qa-1", "qa-2"]],
];

const browser = await chromium.launch({ executablePath: findChrome(), headless: true });
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
await page.goto(url);
await page.waitForFunction(() => globalThis.__towerMock && document.querySelector('[data-testid="floor-open"]'));
await page.evaluate(() => globalThis.__towerMock.freeze(true));

// Start the sessions, then open each tab one time so that each terminal is attached (as the operator did).
const ids = {};
for (const [path, slugs] of FLOORS) {
    await page.locator(`li[data-path="${path}"] [data-testid="floor-open"]`).click();
    await sleep(300);
    for (const slug of slugs) {
        const id = await page.evaluate(([p, s]) => globalThis.__towerMock.startSession(p, s), [path, slug]);
        await page.evaluate((i) => globalThis.__towerMock.setStatus(i, "idle"), id);
        ids[`${path}:${slug}`] = id;
    }
    await sleep(300);
    for (const slug of slugs) {
        await page.locator(`.tabs .tab[data-session="${ids[`${path}:${slug}`]}"] button.main`).click();
        await sleep(150);
    }
}
// The operator works on the first floor, in the tab of the CEO. Every other session is busy.
const [typePath, typeSlug] = [FLOORS[0][0], FLOORS[0][1][0]];
await page.locator(`li[data-path="${typePath}"] [data-testid="floor-open"]`).click();
await sleep(300);
const typeId = ids[`${typePath}:${typeSlug}`];
await page.locator(`.tabs .tab[data-session="${typeId}"] button.main`).click();
await sleep(500);
const busy = Object.values(ids).filter((i) => i !== typeId);
for (const i of busy) await page.evaluate((x) => globalThis.__towerMock.setStatus(x, "working"), i);

const cdp = await page.context().newCDPSession(page);
await cdp.send("Performance.enable");
const metrics = async () => Object.fromEntries((await cdp.send("Performance.getMetrics")).metrics.map((m) => [m.name, m.value]));

// One run: start or stop the output, then type `keyCount` keys and measure.
async function run(label, withOutput) {
    await page.evaluate(
        ([busyIds, rate, on]) => {
            const w = globalThis;
            w.__perfFrame = 0;
            clearInterval(w.__perfTimer);
            if (!on) return;
            for (const id of busyIds) w.__towerMock.output(id, "\x1b[?1049h");
            w.__perfTimer = setInterval(() => {
                const n = ++w.__perfFrame;
                for (const id of busyIds) {
                    let s = "";
                    for (let r = 0; r < 16; r++) s += `\x1b[${r + 1};1H\x1b[3${(r + n) % 7}m● working ${n} line ${r} ${"·".repeat(60)}\x1b[0m\x1b[K`;
                    w.__towerMock.output(id, s);
                }
            }, rate);
        },
        [busy, rateMs, withOutput],
    );
    await page.evaluate((activeId) => {
        const w = globalThis;
        w.__perfHiddenMutations = 0;
        w.__perfLong = [];
        w.__perfObs?.disconnect();
        w.__perfObs = new MutationObserver((list) => {
            for (const m of list) {
                const el = m.target.nodeType === 1 ? m.target : m.target.parentElement;
                const pane = el?.closest(".pane");
                if (pane && pane.getAttribute("data-session") !== activeId) w.__perfHiddenMutations++;
            }
        });
        for (const rows of document.querySelectorAll(".pane .xterm-rows")) w.__perfObs.observe(rows, { childList: true, subtree: true, characterData: true });
        w.__perfLongObs?.disconnect();
        w.__perfLongObs = new PerformanceObserver((l) => w.__perfLong.push(...l.getEntries().map((e) => e.duration)));
        try {
            w.__perfLongObs.observe({ type: "longtask" });
        } catch {}
    }, typeId);
    await page.locator(`.pane[data-session="${typeId}"]`).click({ position: { x: 200, y: 200 } });
    await sleep(1500);
    const m0 = await metrics();
    const t0 = Date.now();
    const lat = [];
    for (let k = 0; k < keyCount; k++) {
        const ch = "abcdefghij"[k % 10];
        const armed = page.evaluate(
            ([activeId, c]) =>
                new Promise((resolve) => {
                    const rows = document.querySelector(`.pane[data-session="${activeId}"] .xterm-rows`);
                    const count = () => (rows.textContent.match(new RegExp(c, "g")) || []).length;
                    const before = count();
                    let start = 0;
                    const obs = new MutationObserver(() => {
                        if (start && count() > before) {
                            obs.disconnect();
                            clearTimeout(timer);
                            resolve(performance.now() - start);
                        }
                    });
                    obs.observe(rows, { childList: true, subtree: true, characterData: true });
                    const onKey = () => {
                        start = performance.now();
                        window.removeEventListener("keydown", onKey, true);
                    };
                    window.addEventListener("keydown", onKey, true);
                    const timer = setTimeout(() => {
                        obs.disconnect();
                        resolve(-1);
                    }, 3000);
                    globalThis.__perfArmed = true;
                }),
            [typeId, ch],
        );
        await page.waitForFunction(() => globalThis.__perfArmed === true);
        await page.evaluate(() => (globalThis.__perfArmed = false));
        await page.keyboard.press(ch);
        lat.push(await armed);
        await sleep(120);
    }
    const seconds = (Date.now() - t0) / 1000;
    const m1 = await metrics();
    const counters = await page.evaluate(() => {
        const w = globalThis;
        clearInterval(w.__perfTimer);
        w.__perfObs?.disconnect();
        w.__perfLongObs?.disconnect();
        return { hiddenMutations: w.__perfHiddenMutations, longTasks: w.__perfLong.length, longTaskMs: Math.round(w.__perfLong.reduce((a, b) => a + b, 0)), frames: w.__perfFrame };
    });
    const ok = lat.filter((v) => v >= 0).sort((a, b) => a - b);
    const pct = (p) => (ok.length ? Math.round(ok[Math.min(ok.length - 1, Math.floor((p / 100) * ok.length))] * 10) / 10 : null);
    const per = (k) => Math.round(((m1[k] - m0[k]) / seconds) * 1000) / 10; // % of wall time
    return {
        label,
        busySessions: withOutput ? busy.length : 0,
        keys: lat.length,
        missedEcho: lat.filter((v) => v < 0).length,
        echoMs: { p50: pct(50), p90: pct(90), max: pct(100) },
        mainThreadPercent: { task: per("TaskDuration"), script: per("ScriptDuration"), layout: per("LayoutDuration"), style: per("RecalcStyleDuration") },
        seconds: Math.round(seconds * 10) / 10,
        ...counters,
    };
}

const results = [];
results.push(await run("idle (no output)", false));
results.push(await run(`busy (${busy.length} sessions, 2 KB each ${rateMs} ms)`, true));
await browser.close();
const out = { url, rateMs, sessions: Object.keys(ids).length, floors: FLOORS.length, results, errors };
console.log(JSON.stringify(out, null, 2));
if (process.env.PERF_JSON) writeFileSync(process.env.PERF_JSON, JSON.stringify(out, null, 2));
