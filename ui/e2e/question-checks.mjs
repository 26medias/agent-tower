// The checks of the question dialog (W1.7, W note 1.6) on the mock page, in a headless Chromium (1280 x 800).
// Steps 1 to 5 and 9 to 11 of W note 1.6, and the empty state of 1.4. Steps 7 and 8 ("Talk about it") and 12 (the loop
// toast) come with W1.11 and W1.12. Step 6 (a restart) needs the real app.
// The mock page has no seed questions under automation: the checks ask their own.
// Usage: pnpm exec vite dev --port 1440 (in another shell), then: E2E_URL=http://127.0.0.1:1440 node e2e/question-checks.mjs
// Env: E2E_URL, E2E_CHROME (path of a chromium or chrome binary).
import { chromium } from "playwright-core";
import { existsSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const url = process.env.E2E_URL ?? "http://127.0.0.1:1440";
const TOWER = "/home/demo/tower";
const SECOND = "/home/demo/second";

function findChrome() {
    if (process.env.E2E_CHROME) return process.env.E2E_CHROME;
    const cache = join(homedir(), ".cache", "ms-playwright");
    if (!existsSync(cache)) return undefined;
    for (const d of readdirSync(cache).filter((n) => /^chromium-\d+$/.test(n)).sort().reverse()) {
        const p = join(cache, d, "chrome-linux64", "chrome");
        if (existsSync(p)) return p;
    }
    return undefined;
}

const results = [];
function check(name, ok, detail = "") {
    results.push({ name, ok });
    console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? "  (" + detail + ")" : ""}`);
}

const mock = (page, fn, ...args) => page.evaluate(([f, a]) => window.__towerMock[f](...a), [fn, args]);
const text = async (page, sel) => ((await page.locator(sel).first().textContent()) ?? "").trim();
const dialog = (page) => page.locator('[data-testid="question-dialog"]');

const browser = await chromium.launch({ headless: true, executablePath: findChrome() });
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
try {
    await page.goto(url);
    await page.waitForSelector(".storey.on", { state: "attached" });
    check("empty queue: no button in the app bar", (await page.locator('[data-testid="question-button"]').count()) === 0);
    // Two questions, the CEO one first (the mock page has no seed questions under automation).
    await mock(page, "askQuestion", TOWER, "ceo", { subject: "Which customer do we demo first?", context: "Two customers asked." });
    await page.waitForTimeout(20);
    await mock(page, "askQuestion", TOWER, "pm", { subject: "Pick the colour of the login button", context: "Teal or orange?", choices: ["Teal", "Orange"] });
    await page.waitForFunction(() => document.querySelector('[data-testid="question-button"]')?.textContent?.trim() === "2 questions", null, { timeout: 3000 });
    check("two questions: the button counts them", true);
    check("two questions: the strip is amber", (await page.getAttribute('[data-testid="top-strip"]', "data-mode")) === "question");
    check("two questions: no dialog opens by itself", (await dialog(page).count()) === 0);

    // Clear them with the dialog: Close it on the oldest, Send on the next (steps 3, 4 and 11).
    await page.keyboard.press("Control+Shift+Q");
    await dialog(page).waitFor();
    check("Ctrl+Shift+Q opens the dialog", true);
    const rows = page.locator('[data-testid="question-row"]');
    check("the list has one row for each item", (await rows.count()) === 2);
    check("the dialog opens on the oldest row", (await rows.first().getAttribute("aria-selected")) === "true");
    const oldest = await text(page, '[data-testid="question-subject"]');
    check("the oldest is the CEO question", oldest === "Which customer do we demo first?", oldest);
    check("with no choice, the field says Type your answer", (await page.getAttribute('[data-testid="question-text"]', "placeholder")) === "Type your answer");
    check("Send is disabled with no choice and no text", await page.locator('[data-testid="question-send"]').isDisabled());

    // Step 11: Close it, then Sure?.
    const closeBtn = page.locator(".dialog button", { hasText: "Close it" });
    await closeBtn.click();
    const sure = page.locator(".dialog button", { hasText: "Sure?" });
    check("Close it asks Sure? first", (await sure.count()) === 1);
    await sure.click();
    await page.waitForSelector('[data-testid="question-notice"]');
    check("after Close it: Sent to <name>.", /^Sent to .+\.$/.test(await text(page, '[data-testid="question-notice"]')));
    await page.waitForFunction(() => document.querySelector('[data-testid="question-subject"]')?.textContent?.includes("colour"), null, { timeout: 3000 });
    check("then the next item shows", true);
    check("the closed question left the list", (await rows.count()) === 1);

    // Step 4: the second choice and a text, then Ctrl+Enter.
    const choices = page.locator('[data-testid="question-choice"]');
    await choices.nth(1).click();
    check("a click selects a choice", (await choices.nth(1).getAttribute("aria-pressed")) === "true");
    await choices.nth(1).click();
    check("a second click removes the selection", (await choices.nth(1).getAttribute("aria-pressed")) === "false");
    await choices.nth(1).click();
    await page.fill('[data-testid="question-text"]', "and keep the border");
    await page.focus('[data-testid="question-text"]');
    await page.keyboard.press("Enter");
    check("Enter in the field adds a line", (await page.inputValue('[data-testid="question-text"]')).includes("\n"));
    await page.fill('[data-testid="question-text"]', "and keep the border");
    await page.keyboard.press("Control+Enter");
    await page.waitForSelector('[data-testid="question-notice"]');
    check("Ctrl+Enter sends: Sent to <name>.", /^Sent to .+\.$/.test(await text(page, '[data-testid="question-notice"]')));
    await page.waitForFunction(() => document.querySelector('[data-testid="question-notice"]')?.textContent?.includes("No question waits."), null, { timeout: 3000 });
    check("with no item left: No question waits.", true);
    await dialog(page).waitFor({ state: "detached", timeout: 3000 });
    check("then the dialog closes", true);
    check("empty: no button in the app bar", (await page.locator('[data-testid="question-button"]').count()) === 0);

    // 1.4 Empty: Ctrl+Shift+Q shows "No question waits." and Close.
    await page.keyboard.press("Control+Shift+Q");
    await page.waitForSelector('[data-testid="question-empty"]');
    check("empty: the dialog says No question waits.", (await text(page, '[data-testid="question-empty"] p')) === "No question waits.");
    await page.keyboard.press("Escape");
    await dialog(page).waitFor({ state: "detached" });
    check("Esc closes the dialog", true);

    // Step 1: an agent asks with a subject, a context and 3 choices. Step 2: the focus stays where it is.
    await page.focus('[data-testid="top-strip"] .name').catch(() => {});
    const focusBefore = await page.evaluate(() => document.activeElement?.tagName ?? "");
    await mock(page, "askQuestion", TOWER, "pm", {
        subject: "Pick the colour of the login button",
        context: "Blue matches the `logo`. Green matches the start buttons.",
        choices: ["Blue", "Green", "Keep the old colour"],
    });
    await page.waitForSelector('[data-testid="question-button"]');
    const one = await text(page, '[data-testid="question-button"]');
    check("step 1: the button says 1 question: <name> (<role>)", /^1 question: .+ \(.+\)$/.test(one), one);
    check("step 1: the button pulses", (await page.getAttribute('[data-testid="question-button"]', "class"))?.includes("pulsing") === true);
    await page.waitForSelector(".toast", { hasText: " asks: Pick the colour" }).catch(() => {});
    const toast = page.locator(".toast", { hasText: "asks: Pick the colour of the login button" });
    check("step 1: a toast <name> (<role>) asks: <subject>", (await toast.count()) === 1);
    check("step 1: the toast has Answer", (await toast.locator("button", { hasText: "Answer" }).count()) === 1);
    check("step 2: no dialog opens, the focus stays", (await dialog(page).count()) === 0 && (await page.evaluate(() => document.activeElement?.tagName ?? "")) === focusBefore);
    await page.waitForTimeout(3300);
    check("step 1: the pulse stops after 3 s", (await page.getAttribute('[data-testid="question-button"]', "class"))?.includes("pulsing") === false);

    // Step 3: a click on the button opens the dialog with the subject, the context and the 3 choices.
    await page.click('[data-testid="question-button"]');
    await dialog(page).waitFor();
    check("step 3: the dialog shows the subject", (await text(page, '[data-testid="question-subject"]')) === "Pick the colour of the login button");
    check("step 3: the context, with code", (await page.locator('[data-testid="question-context"] code').count()) === 1);
    check("step 3: the 3 choices", (await page.locator('[data-testid="question-choice"]').count()) === 3);
    check("step 3: the label Or type your answer", (await page.locator(".answer span", { hasText: "Or type your answer" }).count()) === 1);
    // 1.4 Error: Send fails. The reason shows under the buttons, and the text stays in the field.
    await mock(page, "failNext", "question_answer", "FLOOR_GONE: The folder of this floor is gone: /x.");
    await page.fill('[data-testid="question-text"]', "keep this text");
    await page.click('[data-testid="question-send"]');
    await page.waitForSelector('[data-testid="question-error"]');
    const failed = await text(page, '[data-testid="question-error"]');
    check("1.4 error: The answer did not go: <reason>", failed.startsWith("The answer did not go: ") && failed.includes("gone"), failed);
    check("1.4 error: the text stays in the field", (await page.inputValue('[data-testid="question-text"]')) === "keep this text");
    await page.keyboard.press("Escape");
    await dialog(page).waitFor({ state: "detached" });

    // Step 5: a question of another floor.
    await mock(page, "askQuestion", SECOND, "ceo", { subject: "Merge T-12 now?" });
    await page.waitForFunction(() => document.querySelector('[data-testid="question-button"]')?.textContent?.trim() === "2 questions", null, { timeout: 3000 });
    check("step 5: the button says 2 questions", true);
    const answer = page.locator(".toast", { hasText: "asks: Merge T-12 now?" }).locator("button", { hasText: "Answer" });
    check("step 5: a question of a floor that is not open gives a toast", (await answer.count()) === 1);
    await answer.click();
    await dialog(page).waitFor();
    check("Answer in the toast opens the dialog", true);
    const other = page.locator('[data-testid="question-row"]', { hasText: "Merge T-12 now?" });
    check("step 5: the row of the other floor shows its floor", (await other.locator(".where").textContent())?.trim() === "Second Floor");
    const here = page.locator('[data-testid="question-row"]', { hasText: "Pick the colour" });
    check("a row of the open floor shows no floor", (await here.locator(".where").count()) === 0);
    await page.focus('[data-testid="question-dialog"] .list');
    await page.keyboard.press("ArrowDown");
    check("ArrowDown selects the next row", (await other.getAttribute("aria-selected")) === "true");

    // Step 10: the agent withdraws the question that the dialog shows.
    const secondId = Number((await other.getAttribute("data-key"))?.split(":").pop());
    await mock(page, "withdrawQuestion", SECOND, secondId);
    await page.waitForSelector('[data-testid="question-notice"]');
    const withdrew = await text(page, '[data-testid="question-notice"]');
    check("step 10: the detail says <name> withdrew this question.", /^.+ withdrew this question\.$/.test(withdrew), withdrew);
    check("step 10: it leaves the list", (await page.locator('[data-testid="question-row"]', { hasText: "Merge T-12 now?" }).count()) === 0);
    await page.waitForFunction(() => document.querySelector('[data-testid="question-subject"]')?.textContent?.includes("colour"), null, { timeout: 4000 });
    check("step 10: after 2 s the next item shows", true);
    await page.keyboard.press("Escape");
    await dialog(page).waitFor({ state: "detached" });

    // Step 9: a CLI asks for a permission.
    await mock(page, "freeze", true);
    const sid = await mock(page, "startSession", TOWER, "ceo");
    await mock(page, "setStatus", sid, "question");
    await page.waitForFunction(() => document.querySelector('[data-testid="question-button"]')?.textContent?.trim() === "2 questions", null, { timeout: 3000 });
    await page.click('[data-testid="question-button"]');
    await dialog(page).waitFor();
    const cli = page.locator('[data-testid="question-row"]', { hasText: "asks in the terminal" });
    check("step 9: a row CLI ... asks in the terminal", (await cli.count()) === 1 && (await cli.locator(".chip").textContent()) === "CLI");
    await cli.locator("button").click();
    check("step 9: the detail has Open the terminal", (await page.locator('[data-testid="question-open-terminal"]').count()) === 1);
    await page.click('[data-testid="question-open-terminal"]');
    await dialog(page).waitFor({ state: "detached" });
    await page.waitForSelector(`[data-session="${sid}"].active`, { timeout: 3000 });
    check("step 9: Open the terminal closes the dialog and opens its tab", true);
    const asks = page.locator(`[data-session="${sid}"] [data-testid="tab-asks"]`);
    check("the tab of the CLI prompt shows asks", (await asks.count()) === 1);

    // The window title counts the items of the queue.
    check("the window title counts the queue", (await page.title()).startsWith("(2)"), await page.title());
} catch (e) {
    check("no script error", false, e.message.split("\n")[0]);
}
await browser.close();
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length}/${results.length} checks passed`);
process.exit(failed.length === 0 ? 0 : 1);
