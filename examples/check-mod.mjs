#!/usr/bin/env node
// A stand-in for `agent-tower check <mod folder>` (docs/ipc-mods.md section 11) until the app has it.
// It checks a mod folder against section 2 (the manifest) and section 2.1 (the files), from the
// text of the contract only. It is not the validation code of the app.
//
//   node examples/check-mod.mjs <mod folder>     one line for each finding, then `check passed` or `check failed`
//   node examples/check-mod.mjs --self-test      breaks the fixture one rule at a time; each break must give a finding
//
// Exit status (section 11): 0 = passed (warnings are possible), 1 = failed, 2 = bad usage or no such path.
// Severity: a broken rule of section 2 is an `error`. A breach of section 2.1 is a `warning`, as section 11
// does for an inline <script>: the CSP of section 6.2 blocks it when the mod runs.

import { cpSync, existsSync, lstatSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, extname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const MANIFEST_MAX = 64 * 1024; // "64 KB" (section 2): the contract does not say 1000 or 1024.
const FOLDER_MAX = 20 * 1024 * 1024; // "20 MB"
const FILES_MAX = 2000;
const ID = /^[a-z][a-z0-9-]{1,39}$/;
const PANEL_ID = /^[a-z][a-z0-9-]{0,39}$/;
const VERSION = /^[0-9]+\.[0-9]+\.[0-9]+$/;
const KNOWN_CAPS = ["floor:read", "tasks:write", "sessions:control", "attention:write", "floor:control"];
const RESERVED_CAPS = ["employees:write", "terminal:read", "terminal:write", "messages:send", "exec"];
// A DNS name with an optional port; no IP address except 127.0.0.1 (section 4).
const NET_HOST = /^(?=.{1,253}(:|$))([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)*[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(:[0-9]{1,5})?$/;
const PLACES = ["left", "right", "bottom", "center"];

/** The length in characters (code points). The contract does not say code points or UTF-16 units. */
const chars = (text) => [...text].length;

function walk(folder) {
    const files = [];
    const stack = [folder];
    while (stack.length) {
        const dir = stack.pop();
        for (const name of readdirSync(dir)) {
            const path = join(dir, name);
            const stat = lstatSync(path);
            if (stat.isDirectory()) stack.push(path);
            else files.push({ path, size: stat.isSymbolicLink() ? 0 : stat.size });
        }
    }
    return files;
}

/** A relative path that stays in the folder, also after symbolic links. `null` = good. */
function badPath(folder, path) {
    if (typeof path !== "string" || path === "") return "is not a non-empty string";
    if (path.startsWith("/")) return "starts with /";
    if (path.split(/[\\/]/).includes("..")) return "has ..";
    const full = resolve(folder, path);
    if (!full.startsWith(folder + sep)) return "is not in the mod folder";
    if (!existsSync(full)) return "does not exist";
    if (!statSync(full).isFile()) return "is not a file";
    const real = realpathSync(full);
    if (!real.startsWith(realpathSync(folder) + sep)) return "resolves (after symbolic links) outside the mod folder";
    return null;
}

function checkManifest(folder, m, error, warning) {
    if (m === null || typeof m !== "object" || Array.isArray(m)) {
        error("mod.json", "the manifest is not a JSON object");
        return;
    }
    const str = (v) => typeof v === "string";
    if (!str(m.id) || !ID.test(m.id)) error("mod.json", `id: does not match ${ID}`);
    else {
        if (m.id !== basename(folder)) error("mod.json", `id: "${m.id}" is not the folder name "${basename(folder)}"`);
        if (m.id === "builtin") error("mod.json", "id: builtin is reserved");
    }
    if (!str(m.name) || chars(m.name) < 1 || chars(m.name) > 60) error("mod.json", "name: must be 1 to 60 characters");
    if (!str(m.version) || !VERSION.test(m.version)) error("mod.json", "version: must be MAJOR.MINOR.PATCH, digits only");
    if (m.api !== 1) error("mod.json", "api: V1.0 accepts 1 only");
    if (m.description !== undefined && (!str(m.description) || chars(m.description) > 300)) {
        error("mod.json", "description: at most 300 characters");
    }
    if (m.source !== undefined) {
        let good = false;
        try {
            good = str(m.source) && new URL(m.source).protocol === "https:";
        } catch {
            good = false;
        }
        if (!good) error("mod.json", "source: must be an https:// URL");
    }
    if (!Array.isArray(m.panels) || m.panels.length < 1 || m.panels.length > 8) {
        error("mod.json", "panels: must be an array of 1 to 8 panels");
    } else {
        const ids = new Set();
        m.panels.forEach((p, n) => {
            const at = `panels[${n}]`;
            if (p === null || typeof p !== "object" || Array.isArray(p)) {
                error("mod.json", `${at}: is not an object`);
                return;
            }
            if (!str(p.id) || !PANEL_ID.test(p.id)) error("mod.json", `${at}.id: does not match ${PANEL_ID}`);
            else if (ids.has(p.id)) error("mod.json", `${at}.id: "${p.id}" is not unique in the mod`);
            else ids.add(p.id);
            if (!str(p.title) || chars(p.title) < 1 || chars(p.title) > 40) error("mod.json", `${at}.title: must be 1 to 40 characters`);
            if (p.icon !== undefined) {
                const bad = badPath(folder, p.icon);
                if (bad) error("mod.json", `${at}.icon: "${p.icon}" ${bad}`);
                else if (![".svg", ".png"].includes(extname(p.icon).toLowerCase())) error("mod.json", `${at}.icon: is not an SVG or PNG file`);
            }
            const bad = badPath(folder, p.entry);
            if (bad) error("mod.json", `${at}.entry: "${p.entry}" ${bad}`);
            else if (![".html", ".htm"].includes(extname(p.entry).toLowerCase())) error("mod.json", `${at}.entry: is not an HTML file`);
            if (p.min !== undefined) {
                const good = p.min !== null && typeof p.min === "object"
                    && [p.min.w, p.min.h].every((v) => Number.isFinite(v) && v > 0);
                if (!good) error("mod.json", `${at}.min: must be { "w": pixels, "h": pixels }`);
            }
            if (p.single !== undefined && typeof p.single !== "boolean") error("mod.json", `${at}.single: must be a boolean`);
            if (p.place !== undefined) {
                const target = str(p.place) && p.place.startsWith("tab:") ? p.place.slice(4) : null;
                const [modId, panelId, ...rest] = target === null ? [] : target.split("/");
                const tabGood = target !== null && rest.length === 0 && PANEL_ID.test(panelId ?? "")
                    && (modId === "builtin" || ID.test(modId ?? ""));
                if (!(PLACES.includes(p.place) || tabGood)) {
                    error("mod.json", `${at}.place: must be left, right, bottom, center or tab:<full panel id>`);
                }
            }
        });
    }
    if (m.capabilities !== undefined) {
        if (!Array.isArray(m.capabilities)) error("mod.json", "capabilities: must be an array of strings");
        else {
            const seen = new Set();
            for (const cap of m.capabilities) {
                if (!str(cap)) error("mod.json", "capabilities: an item is not a string");
                else if (RESERVED_CAPS.includes(cap) || cap.startsWith("fs:")) error("mod.json", `capabilities: ${cap} is reserved and not in V1.0`);
                else if (cap.startsWith("net:")) {
                    const host = cap.slice(4);
                    const ip = /^[0-9.]+(:[0-9]+)?$/.test(host) || host.includes("[");
                    const local = /^(127\.0\.0\.1|localhost)(:[0-9]{1,5})?$/.test(host);
                    if (!local && (ip || !NET_HOST.test(host))) error("mod.json", `capabilities: ${cap} is not net:<DNS name>[:port]`);
                } else if (!KNOWN_CAPS.includes(cap)) error("mod.json", `capabilities: ${cap} is unknown`);
                if (seen.has(cap)) warning("mod.json", `capabilities: ${cap} is there two times`);
                seen.add(cap);
            }
        }
    }
}

/** Section 2.1, on the text of the files. A text check, not a parser: it can miss a case. */
function checkFiles(folder, files, manifest, warning) {
    const caps = Array.isArray(manifest?.capabilities) ? manifest.capabilities : [];
    const hasNet = caps.some((c) => typeof c === "string" && c.startsWith("net:"));
    const ownMod = typeof manifest?.id === "string" ? manifest.id : "";
    const remote = /^(?:[a-z][a-z0-9+.-]*:|\/\/)/i; // a scheme or a protocol-relative address
    const foreign = (address) => remote.test(address) && !/^(data|blob):/i.test(address)
        || (address.startsWith("/") && !address.startsWith("/@tower/v1/") && !address.startsWith(`/mods/${ownMod}/`));
    for (const { path } of files) {
        const name = relative(folder, path);
        const ext = extname(path).toLowerCase();
        if (![".html", ".htm", ".js", ".mjs", ".css"].includes(ext)) continue;
        const text = readFileSync(path, "utf8");
        if (ext === ".html" || ext === ".htm") {
            for (const tag of text.match(/<script\b[^>]*>/gi) ?? []) {
                const src = /\bsrc\s*=\s*["']?([^"'\s>]+)/i.exec(tag)?.[1];
                if (src === undefined) warning(name, "an inline <script>: the CSP blocks it; use a module file of the mod");
                else if (foreign(src)) warning(name, `a script from outside the mod folder and /@tower/v1/: ${src}`);
                if (!/\btype\s*=\s*["']?module\b/i.test(tag)) warning(name, "a <script> that is not type=\"module\": it cannot import the SDK");
            }
            for (const [, address] of text.matchAll(/<(?:link|img|source|audio|video|iframe)\b[^>]*\b(?:href|src)\s*=\s*["']?([^"'\s>]+)/gi)) {
                if (foreign(address)) warning(name, `a file from outside the mod folder and /@tower/v1/: ${address}`);
            }
            if (/\son[a-z]+\s*=/i.test(text)) warning(name, "an inline event handler (on...=): the CSP blocks it");
            if (/<form\b/i.test(text)) warning(name, "a <form>: a mod cannot submit a form");
            if (/<iframe\b/i.test(text)) warning(name, "an <iframe>: frame-src is 'none'");
        } else if (ext === ".css") {
            for (const [, address] of text.matchAll(/(?:url\(\s*["']?|@import\s+["'])([^"')\s]+)/gi)) {
                if (foreign(address)) warning(name, `a file from outside the mod folder: ${address}`);
            }
        } else {
            for (const [, address] of text.matchAll(/(?:\bimport\s*(?:[\w*{}\s,]+\s*from\s*)?|\bimport\s*\(\s*)["']([^"']+)["']/g)) {
                if (foreign(address)) warning(name, `an import from outside the mod folder and /@tower/v1/: ${address}`);
            }
            const banned = [
                [/\beval\s*\(|\bnew\s+Function\s*\(/, "eval or new Function: the CSP blocks it"],
                [/\b(?:localStorage|sessionStorage|indexedDB)\b|\bdocument\.cookie\b/, "localStorage, sessionStorage, indexedDB or cookies: the origin is opaque; use tower.storage"],
                [/\b(?:alert|confirm|prompt)\s*\(/, "a modal dialog (alert, confirm, prompt) is not possible"],
                [/\bwindow\.open\s*\(|\blocation\s*\.\s*(?:href\s*=|assign|replace)|\blocation\s*=/, "a pop-up or a navigation: the host stops a frame that navigates"],
            ];
            if (!hasNet) banned.push([/\bfetch\s*\(|\bnew\s+(?:WebSocket|XMLHttpRequest|EventSource)\b/, "network use with no net: capability"]);
            for (const [pattern, text_] of banned) if (pattern.test(text)) warning(name, text_);
        }
    }
}

/** Check one mod folder. Returns the findings as lines. */
export function check(folderArg) {
    const folder = resolve(folderArg);
    const lines = [];
    const error = (file, text) => lines.push(`error: ${file}: ${text}`);
    const warning = (file, text) => lines.push(`warning: ${file}: ${text}`);
    const manifestPath = join(folder, "mod.json");
    if (!existsSync(manifestPath)) {
        error("mod.json", "the file does not exist");
        return lines;
    }
    const files = walk(folder);
    if (files.length > FILES_MAX) error(".", `the folder has ${files.length} files; at most ${FILES_MAX}`);
    const total = files.reduce((sum, f) => sum + f.size, 0);
    if (total > FOLDER_MAX) error(".", `the folder has ${total} bytes; at most ${FOLDER_MAX}`);
    const raw = readFileSync(manifestPath);
    let manifest = null;
    if (raw.length > MANIFEST_MAX) error("mod.json", `the manifest has ${raw.length} bytes; at most ${MANIFEST_MAX}`);
    else {
        try {
            manifest = JSON.parse(raw.toString("utf8"));
        } catch (e) {
            error("mod.json", `not valid JSON: ${e.message}`);
        }
    }
    if (manifest !== null) checkManifest(folder, manifest, error, warning);
    checkFiles(folder, files, manifest, warning);
    return lines;
}

// ---------------------------------------------------------------------------------------------
// The self-test: each break of the fixture must give a finding that names the rule.
// ---------------------------------------------------------------------------------------------

const FIXTURE = fileURLToPath(new URL("./mods/team-pulse/", import.meta.url));

/** [name, what to change in a copy of the fixture, the text that a finding must contain] */
const BREAKS = [
    ["id pattern", (m) => { m.id = "Team-Pulse"; }, "id: does not match"],
    ["id too short", (m) => { m.id = "t"; }, "id: does not match"],
    ["id not the folder name", (m) => { m.id = "team-pulses"; }, "is not the folder name"],
    ["name empty", (m) => { m.name = ""; }, "name: must be 1 to 60"],
    ["name 61 characters", (m) => { m.name = "x".repeat(61); }, "name: must be 1 to 60"],
    ["version with a letter", (m) => { m.version = "1.0.0-beta"; }, "version:"],
    ["version two parts", (m) => { m.version = "1.0"; }, "version:"],
    ["api 2", (m) => { m.api = 2; }, "api:"],
    ["api as a string", (m) => { m.api = "1"; }, "api:"],
    ["description 301 characters", (m) => { m.description = "x".repeat(301); }, "description:"],
    ["source http", (m) => { m.source = "http://example.com/mod"; }, "source:"],
    ["no panels", (m) => { m.panels = []; }, "panels: must be an array of 1 to 8"],
    ["9 panels", (m) => { m.panels = Array.from({ length: 9 }, (_, n) => ({ ...m.panels[0], id: `p${n}` })); }, "panels: must be an array of 1 to 8"],
    ["panel id pattern", (m) => { m.panels[0].id = "Main"; }, "panels[0].id: does not match"],
    ["panel id not unique", (m) => { m.panels.push({ ...m.panels[0] }); }, "is not unique"],
    ["panel title 41 characters", (m) => { m.panels[0].title = "x".repeat(41); }, "title: must be 1 to 40"],
    ["entry with ..", (m) => { m.panels[0].entry = "../other/index.html"; }, "entry: \"../other/index.html\" has .."],
    ["entry with a leading /", (m) => { m.panels[0].entry = "/index.html"; }, "starts with /"],
    ["entry missing", (m) => { m.panels[0].entry = "nothing.html"; }, "does not exist"],
    ["entry not HTML", (m) => { m.panels[0].entry = "main.js"; }, "is not an HTML file"],
    ["icon not SVG or PNG", (m) => { m.panels[0].icon = "style.css"; }, "is not an SVG or PNG"],
    ["icon missing", (m) => { m.panels[0].icon = "icon.svg"; }, "icon: \"icon.svg\" does not exist"],
    ["min with no h", (m) => { m.panels[0].min = { w: 200 }; }, "min:"],
    ["single as a string", (m) => { m.panels[0].single = "true"; }, "single:"],
    ["place top", (m) => { m.panels[0].place = "top"; }, "place:"],
    ["place tab with no panel id", (m) => { m.panels[0].place = "tab:builtin"; }, "place:"],
    ["unknown capability", (m) => { m.capabilities = ["floor:write"]; }, "floor:write is unknown"],
    ["reserved capability", (m) => { m.capabilities = ["terminal:read"]; }, "is reserved"],
    ["net with an IP address", (m) => { m.capabilities = ["net:10.0.0.1"]; }, "is not net:"],
    ["net with a path", (m) => { m.capabilities = ["net:example.com/api"]; }, "is not net:"],
    ["builtin is reserved", (m) => { m.id = "builtin"; }, "builtin is reserved"],
];

/** [name, file, change of its text, the text that a finding must contain] */
const FILE_BREAKS = [
    ["inline script", "index.html", (t) => t.replace("</body>", "<script>1</script></body>"), "an inline <script>"],
    ["classic script", "index.html", (t) => t.replace('type="module" ', ""), "not type=\"module\""],
    ["script from a CDN", "index.html", (t) => t.replace('src="main.js"', 'src="https://cdn.example.com/x.js"'), "a script from outside"],
    ["file of another mod", "index.html", (t) => t.replace('href="style.css"', 'href="/mods/weather/style.css"'), "outside the mod folder"],
    ["inline event handler", "index.html", (t) => t.replace("<h1 ", '<h1 onclick="x()" '), "inline event handler"],
    ["form", "index.html", (t) => t.replace("</body>", "<form></form></body>"), "a <form>"],
    ["import from a CDN", "main.js", (t) => t.replace('"/@tower/v1/sdk.js"', '"https://esm.sh/lib"'), "an import from outside"],
    ["eval", "main.js", (t) => `${t}\neval("1");\n`, "eval"],
    ["localStorage", "main.js", (t) => `${t}\nlocalStorage.setItem("a", "b");\n`, "localStorage"],
    ["alert", "main.js", (t) => `${t}\nalert("hi");\n`, "modal dialog"],
    ["navigation", "main.js", (t) => `${t}\nlocation.href = "x";\n`, "navigation"],
    ["fetch with no net", "main.js", (t) => `${t}\nfetch("https://example.com");\n`, "network use"],
    ["remote CSS url", "style.css", (t) => `${t}\nbody { background: url(https://example.com/a.png); }\n`, "outside the mod folder"],
];

function selfTest() {
    let failed = 0;
    const clean = check(FIXTURE);
    console.log(`fixture: ${clean.length === 0 ? "no finding" : clean.join(" | ")}`);
    if (clean.length) failed++;
    const run = (name, change, expect) => {
        const base = mkdtempSync(join(tmpdir(), "check-mod-"));
        const copy = join(base, "team-pulse");
        try {
            cpSync(FIXTURE, copy, { recursive: true });
            change(copy);
            const lines = check(copy);
            const hit = lines.some((l) => l.includes(expect));
            console.log(`${hit ? "red  " : "GREEN"} ${name}${hit ? "" : `  (expected "${expect}", got: ${lines.join(" | ") || "nothing"})`}`);
            if (!hit) failed++;
        } finally {
            rmSync(base, { recursive: true, force: true });
        }
    };
    for (const [name, change, expect] of BREAKS) {
        run(`mod.json: ${name}`, (copy) => {
            const path = join(copy, "mod.json");
            const m = JSON.parse(readFileSync(path, "utf8"));
            change(m);
            writeFileSync(path, JSON.stringify(m));
        }, expect);
    }
    for (const [name, file, change, expect] of FILE_BREAKS) {
        run(`${file}: ${name}`, (copy) => {
            const path = join(copy, file);
            writeFileSync(path, change(readFileSync(path, "utf8")));
        }, expect);
    }
    run("mod.json: not JSON", (copy) => writeFileSync(join(copy, "mod.json"), "{ id: 1 }"), "not valid JSON");
    run("mod.json: larger than 64 KB", (copy) => {
        const m = JSON.parse(readFileSync(join(copy, "mod.json"), "utf8"));
        m.padding = "x".repeat(MANIFEST_MAX);
        writeFileSync(join(copy, "mod.json"), JSON.stringify(m));
    }, "at most 65536");
    run("folder with 2001 files", (copy) => {
        for (let n = 0; n < FILES_MAX - 3; n++) writeFileSync(join(copy, `f${n}.txt`), "");
    }, "at most 2000");
    console.log(failed ? `self-test failed: ${failed}` : `self-test passed: ${BREAKS.length + FILE_BREAKS.length + 3} breaks, each one red`);
    return failed ? 1 : 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const arg = process.argv[2];
    if (arg === "--self-test") process.exit(selfTest());
    if (!arg || !existsSync(arg) || !statSync(arg).isDirectory()) {
        console.error("usage: node examples/check-mod.mjs <mod folder> | --self-test");
        process.exit(2);
    }
    const lines = check(arg);
    for (const line of lines) console.log(line);
    const failed = lines.some((l) => l.startsWith("error:"));
    console.log(failed ? "check failed" : "check passed");
    process.exit(failed ? 1 : 0);
}
