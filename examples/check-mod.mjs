#!/usr/bin/env node
// A stand-in for `agent-tower check <mod folder>` (docs/ipc-mods.md section 11) until the app has it (V1-M3).
// It checks a mod folder against section 2 (the manifest), 2.2 (the validation details of T-40) and 2.1
// (the files), from the text of the contract only. It is not the validation code of the app.
//
//   node examples/check-mod.mjs [--build m3|m4] <mod folder>   one line for each finding, then `check passed` or `check failed`
//   node examples/check-mod.mjs --self-test                    breaks the fixture one rule at a time; each break must give a finding
//
// `--build` is the milestone of the app build that reads the mod (2.2, `capabilities`): an M3 build knows
// `floor:read` only. The default is `m3`.
// Exit status (section 11): 0 = passed (warnings are possible), 1 = failed, 2 = bad usage or no such path.
// Severity: a broken rule of section 2 or 2.2 is an `error`, except a capability that is there two times (a
// `warning`, 2.2) and an unknown `place` value (a `warning`, T-66, spec test S-20). A breach of section 2.1 is a `warning`, as section 11 does for an inline <script>: the CSP of
// section 6.2 blocks it when the mod runs.
// Section 6.2 `connect-src 'none'` (G24) is a header of the scheme handler, made from the APPROVED capabilities. No
// file of the mod holds it, so this validator cannot check it. It only warns for network use with no `net:` (2.1).

import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, extname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const NAME = "Agent Tower"; // `<NAME>` of the placeholders table
const MANIFEST_MAX = 64 * 1024; // "64 KB"; KB and MB count 1024 bytes (2.2, G15)
const FOLDER_MAX = 20 * 1024 * 1024;
const FILES_MAX = 2000;
const ID = /^[a-z][a-z0-9-]{1,39}$/;
const PANEL_ID = /^[a-z][a-z0-9-]{0,39}$/;
const VERSION = /^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$/; // 2.2, G7
const CAPS = { m3: ["floor:read"], m4: ["floor:read", "tasks:write", "sessions:control", "attention:write", "floor:control"] };
const M4_ONLY = ["tasks:write", "sessions:control", "attention:write", "floor:control"];
const RESERVED_CAPS = ["employees:write", "terminal:read", "terminal:write", "messages:send", "exec"];
const DNS = /^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)*[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/;
const PLACES = ["left", "right", "bottom", "center"];

/** The length in characters: Unicode code points (2.2, G6). */
const chars = (text) => [...text].length;

function walk(folder) {
    const files = [];
    const stack = [folder];
    while (stack.length) {
        const dir = stack.pop();
        for (const name of readdirSync(dir)) {
            const path = join(dir, name);
            const stat = lstatSync(path);
            // A symbolic link counts 0 bytes and is not followed for the count (2.2, G15).
            if (stat.isDirectory()) stack.push(path);
            else files.push({ path, size: stat.isSymbolicLink() ? 0 : stat.size });
        }
    }
    return files;
}

/**
 * Walk a text that `JSON.parse` accepted. Returns the keys that are two times in one object, and the paths of
 * the numbers with a fraction or an exponent (`1.0` is not the JSON integer `1`, 2.2 G8). `JSON.parse` keeps the
 * last value of a duplicate key and gives `1.0` as `1`, so it cannot see either.
 */
function scanJson(text) {
    let i = 0;
    const duplicates = [];
    const fractions = new Set();
    const space = () => {
        while (" \t\n\r".includes(text[i]) && i < text.length) i++;
    };
    const string = () => {
        let j = i + 1;
        while (text[j] !== '"') j += text[j] === "\\" ? 2 : 1;
        const value = JSON.parse(text.slice(i, j + 1));
        i = j + 1;
        return value;
    };
    const scalar = /-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?|true|false|null/y;
    const value = (path) => {
        space();
        if (text[i] === "{") {
            i++;
            const keys = new Set();
            space();
            if (text[i] === "}") {
                i++;
                return;
            }
            for (;;) {
                space();
                const key = string();
                const at = path ? `${path}.${key}` : key;
                if (keys.has(key)) duplicates.push(at);
                keys.add(key);
                space();
                i++; // the `:`
                value(at);
                space();
                if (text[i++] === "}") return;
            }
        }
        if (text[i] === "[") {
            i++;
            space();
            if (text[i] === "]") {
                i++;
                return;
            }
            for (let n = 0; ; n++) {
                value(`${path}[${n}]`);
                space();
                if (text[i++] === "]") return;
            }
        }
        if (text[i] === '"') {
            string();
            return;
        }
        scalar.lastIndex = i;
        const match = scalar.exec(text);
        if (match[1] !== undefined || match[2] !== undefined) fractions.add(path);
        i += match[0].length;
    };
    value("");
    return { duplicates, fractions };
}

/** Section 2.2 (G10, G11): the path rules of `entry` and `icon`. `null` = good. */
function badPath(folder, path) {
    if (typeof path !== "string" || path === "") return "is not a non-empty string";
    if (path.startsWith("/")) return "starts with /";
    if (path.includes("\\")) return "has \\";
    if (path.includes("?")) return "has a query (?)";
    if (path.includes("#")) return "has a fragment (#)";
    if (path.split("/").includes("..")) return "has ..";
    const full = resolve(folder, path);
    if (!full.startsWith(folder + sep)) return "is not in the mod folder";
    if (!existsSync(full)) return "does not exist";
    if (!statSync(full).isFile()) return "is not a file";
    const real = realpathSync(full);
    if (!real.startsWith(realpathSync(folder) + sep)) return "resolves (after symbolic links) outside the mod folder";
    return null;
}

/** Section 4 and 2.2 (G14): what is wrong with the host of `net:<host>`. `null` = good. */
function badNetHost(host) {
    if (host.includes("[")) return "is an IP address";
    const match = /^([^:]*)(?::(.*))?$/.exec(host);
    const [, name, port] = match;
    if (port !== undefined && !(/^[1-9][0-9]{0,4}$/.test(port) && Number(port) <= 65535)) return "has a port that is not 1 to 65535";
    if (name === "127.0.0.1" || name === "localhost") return null;
    if (/[^\x00-\x7f]/.test(name)) return "has letters outside ASCII (write the punycode form, xn--)";
    if (name !== name.toLowerCase()) return "is not lower case";
    if (name.endsWith(".")) return "ends with a dot";
    if (/^[0-9.]+$/.test(name)) return "is an IP address";
    if (name.length > 253 || !DNS.test(name)) return "is not a DNS name (no path, no wildcard)";
    return null;
}

function checkManifest(folder, m, scan, build, error, warning) {
    if (m === null || typeof m !== "object" || Array.isArray(m)) {
        error("mod.json", "the manifest is not a JSON object");
        return;
    }
    const str = (v) => typeof v === "string";
    // A JSON integer: an integer value, written with no fraction and no exponent (2.2, G8 and G12).
    const integer = (path, v) => Number.isInteger(v) && !scan.fractions.has(path);
    for (const key of scan.duplicates) error("mod.json", `the key "${key}" is there two times`);
    if (!str(m.id) || !ID.test(m.id)) error("mod.json", `id: does not match ${ID}`);
    else {
        if (m.id !== basename(folder)) error("mod.json", `id: "${m.id}" is not the folder name "${basename(folder)}"`);
        if (m.id === "builtin") error("mod.json", "id: builtin is reserved");
    }
    if (!str(m.name) || chars(m.name) < 1 || chars(m.name) > 60) error("mod.json", "name: must be 1 to 60 characters");
    if (!str(m.version) || !VERSION.test(m.version)) {
        error("mod.json", "version: must be MAJOR.MINOR.PATCH, each part 0 or a number with no leading zero, at most 9 digits");
    }
    if (m.api !== 1 || !integer("api", m.api)) error("mod.json", "api: must be the JSON integer 1");
    if (m.description !== undefined && (!str(m.description) || chars(m.description) > 300)) {
        error("mod.json", "description: at most 300 characters");
    }
    if (m.source !== undefined) {
        let url = null;
        try {
            url = str(m.source) ? new URL(m.source) : null;
        } catch {
            url = null;
        }
        // "A host" (2.2, G9): the URL parser refuses an https URL with no host, so `new URL` covers it.
        if (!url || url.protocol !== "https:" || url.username !== "" || url.password !== "") {
            error("mod.json", "source: must be an https URL with a host and no user name or password");
        }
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
                else if (![".svg", ".png"].includes(extname(p.icon).toLowerCase())) error("mod.json", `${at}.icon: does not end in .svg or .png`);
            }
            const bad = badPath(folder, p.entry);
            if (bad) error("mod.json", `${at}.entry: "${p.entry}" ${bad}`);
            else if (![".html", ".htm"].includes(extname(p.entry).toLowerCase())) error("mod.json", `${at}.entry: does not end in .html or .htm`);
            if (p.min !== undefined) {
                const good = p.min !== null && typeof p.min === "object" && !Array.isArray(p.min)
                    && ["w", "h"].every((k) => integer(`${at}.min.${k}`, p.min[k]) && p.min[k] >= 1 && p.min[k] <= 10000);
                if (!good) error("mod.json", `${at}.min: w and h must be integers from 1 to 10000`);
            }
            if (p.single !== undefined && typeof p.single !== "boolean") error("mod.json", `${at}.single: must be a boolean`);
            if (p.place !== undefined) {
                const target = str(p.place) && p.place.startsWith("tab:") ? p.place.slice(4) : null;
                const [modId, panelId, ...rest] = target === null ? [] : target.split("/");
                const tabGood = target !== null && rest.length === 0 && PANEL_ID.test(panelId ?? "")
                    && (modId === "builtin" || ID.test(modId ?? ""));
                // G13 after T-66 (spec test S-20): an unknown value gives one warning and the value `right`; the
                // manifest stays valid. (`docs/ipc-mods.md:134` still says "not valid" until it is edited.)
                if (!(PLACES.includes(p.place) || tabGood)) {
                    warning("mod.json", `${at}.place: "${p.place}" is not left, right, bottom, center or tab:<full panel id>; the app uses right`);
                }
            }
        });
    }
    if (m.capabilities !== undefined) {
        if (!Array.isArray(m.capabilities)) error("mod.json", "capabilities: must be an array of strings");
        else {
            const seen = new Set();
            for (const cap of m.capabilities) {
                if (!str(cap)) {
                    error("mod.json", "capabilities: an item is not a string");
                    continue;
                }
                if (RESERVED_CAPS.includes(cap) || cap.startsWith("fs:")) error("mod.json", `capabilities: ${cap} is reserved and not in V1.0`);
                else if (cap.startsWith("net:")) {
                    if (build === "m3") error("mod.json", `capabilities: ${cap} needs ${NAME} with M4`);
                    else {
                        const bad = badNetHost(cap.slice(4));
                        if (bad) error("mod.json", `capabilities: ${cap}: the host ${bad}`);
                    }
                } else if (build === "m3" && M4_ONLY.includes(cap)) error("mod.json", `capabilities: ${cap} needs ${NAME} with M4`);
                else if (!CAPS[build].includes(cap)) error("mod.json", `capabilities: ${cap} is unknown`);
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
export function check(folderArg, { build = "m3" } = {}) {
    const folder = resolve(folderArg);
    const lines = [];
    const error = (file, text) => lines.push(`error: ${file}: ${text}`);
    const warning = (file, text) => lines.push(`warning: ${file}: ${text}`);
    // 2.2 (G18): a folder whose name is not a valid id is an `invalid` item with this error.
    if (!ID.test(basename(folder))) error(".", "The folder name is not a valid mod id.");
    const manifestPath = join(folder, "mod.json");
    if (!existsSync(manifestPath)) {
        error("mod.json", "the file does not exist");
        return lines;
    }
    // Each file counts, also a dot file (2.2, G15).
    const files = walk(folder);
    if (files.length > FILES_MAX) error(".", `the folder has ${files.length} files; at most ${FILES_MAX}`);
    const total = files.reduce((sum, f) => sum + f.size, 0);
    if (total > FOLDER_MAX) error(".", `the folder has ${total} bytes; at most ${FOLDER_MAX}`);
    const raw = readFileSync(manifestPath);
    let manifest = null;
    let scan = { duplicates: [], fractions: new Set() };
    if (raw.length > MANIFEST_MAX) error("mod.json", `the manifest has ${raw.length} bytes; at most ${MANIFEST_MAX}`);
    else if (raw[0] === 0xef && raw[1] === 0xbb && raw[2] === 0xbf) error("mod.json", "the file starts with a byte order mark");
    else {
        // 2.2 (G16): UTF-8, plain JSON. `fatal` refuses a byte that is not UTF-8 (Node would change it to U+FFFD).
        let text = null;
        try {
            text = new TextDecoder("utf-8", { fatal: true }).decode(raw);
        } catch {
            error("mod.json", "the file is not UTF-8");
        }
        if (text !== null) {
            try {
                manifest = JSON.parse(text);
                scan = scanJson(text);
            } catch (e) {
                error("mod.json", `not valid JSON: ${e.message}`);
            }
        }
    }
    if (manifest !== null) checkManifest(folder, manifest, scan, build, error, warning);
    checkFiles(folder, files, manifest, warning);
    return lines;
}

// ---------------------------------------------------------------------------------------------
// The self-test: each break of the fixture must give a finding that names the rule, and each
// "must pass" change of the fixture must give no finding.
// ---------------------------------------------------------------------------------------------

const FIXTURE = fileURLToPath(new URL("./mods/team-pulse/", import.meta.url));

/** [name, change of the manifest object, the text that a finding must contain, build] */
const BREAKS = [
    ["id pattern", (m) => { m.id = "Team-Pulse"; }, "id: does not match"],
    ["id too short", (m) => { m.id = "t"; }, "id: does not match"],
    ["id not the folder name", (m) => { m.id = "team-pulses"; }, "is not the folder name"],
    ["builtin is reserved", (m) => { m.id = "builtin"; }, "builtin is reserved"],
    ["name empty", (m) => { m.name = ""; }, "name: must be 1 to 60"],
    ["name 61 characters", (m) => { m.name = "x".repeat(61); }, "name: must be 1 to 60"],
    ["name 61 code points of 2 UTF-16 units", (m) => { m.name = "😀".repeat(61); }, "name: must be 1 to 60"],
    ["version with a letter", (m) => { m.version = "1.0.0-beta"; }, "version:"],
    ["version two parts", (m) => { m.version = "1.0"; }, "version:"],
    ["version with a leading zero", (m) => { m.version = "01.0.0"; }, "version:"],
    ["version part of 10 digits", (m) => { m.version = "1.0.1234567890"; }, "version:"],
    ["api 2", (m) => { m.api = 2; }, "api:"],
    ["api as a string", (m) => { m.api = "1"; }, "api:"],
    ["description 301 characters", (m) => { m.description = "x".repeat(301); }, "description:"],
    ["source http", (m) => { m.source = "http://github.com/26medias/agent-tower"; }, "source:"],
    ["source with a user name and a password", (m) => { m.source = "https://user:secret@github.com/26medias/agent-tower"; }, "source:"],
    ["source with a user name only", (m) => { m.source = "https://user@github.com/26medias/agent-tower"; }, "source:"],
    ["source with no host", (m) => { m.source = "https://"; }, "source:"],
    ["source not a URL", (m) => { m.source = "github.com/26medias/agent-tower"; }, "source:"],
    ["no panels", (m) => { m.panels = []; }, "panels: must be an array of 1 to 8"],
    ["9 panels", (m) => { m.panels = Array.from({ length: 9 }, (_, n) => ({ ...m.panels[0], id: `p${n}` })); }, "panels: must be an array of 1 to 8"],
    ["panel id pattern", (m) => { m.panels[0].id = "Main"; }, "panels[0].id: does not match"],
    ["panel id not unique", (m) => { m.panels.push({ ...m.panels[0] }); }, "is not unique"],
    ["panel title 41 characters", (m) => { m.panels[0].title = "x".repeat(41); }, "title: must be 1 to 40"],
    ["entry with ..", (m) => { m.panels[0].entry = "../other/index.html"; }, "entry: \"../other/index.html\" has .."],
    ["entry with a leading /", (m) => { m.panels[0].entry = "/index.html"; }, "starts with /"],
    ["entry with a \\", (m) => { m.panels[0].entry = "sub\\index.html"; }, "has \\"],
    ["entry with a query", (m) => { m.panels[0].entry = "index.html?x=1"; }, "has a query"],
    ["entry with a fragment", (m) => { m.panels[0].entry = "index.html#top"; }, "has a fragment"],
    ["entry missing", (m) => { m.panels[0].entry = "nothing.html"; }, "does not exist"],
    ["entry not HTML", (m) => { m.panels[0].entry = "main.js"; }, "does not end in .html or .htm"],
    ["icon not SVG or PNG", (m) => { m.panels[0].icon = "style.css"; }, "does not end in .svg or .png"],
    ["icon missing", (m) => { m.panels[0].icon = "icon.svg"; }, "icon: \"icon.svg\" does not exist"],
    ["icon with a query", (m) => { m.panels[0].icon = "icon.svg?v=2"; }, "icon: \"icon.svg?v=2\" has a query"],
    ["icon with a \\", (m) => { m.panels[0].icon = "img\\icon.svg"; }, "has \\"],
    ["min with no h", (m) => { m.panels[0].min = { w: 200 }; }, "min:"],
    ["min 0", (m) => { m.panels[0].min = { w: 0, h: 120 }; }, "min:"],
    ["min 10001", (m) => { m.panels[0].min = { w: 200, h: 10001 }; }, "min:"],
    ["min not an integer", (m) => { m.panels[0].min = { w: 200.5, h: 120 }; }, "min:"],
    ["min as a string", (m) => { m.panels[0].min = { w: "200", h: 120 }; }, "min:"],
    ["single as a string", (m) => { m.panels[0].single = "true"; }, "single:"],
    ["place top (a warning)", (m) => { m.panels[0].place = "top"; }, "warning: mod.json: panels[0].place: \"top\""],
    ["place tab with no panel id (a warning)", (m) => { m.panels[0].place = "tab:builtin"; }, "warning: mod.json: panels[0].place:"],
    ["place tab with an empty target (a warning)", (m) => { m.panels[0].place = "tab:"; }, "warning: mod.json: panels[0].place:"],
    ["place not a string (a warning)", (m) => { m.panels[0].place = 3; }, "warning: mod.json: panels[0].place:"],
    ["unknown capability", (m) => { m.capabilities = ["floor:write"]; }, "floor:write is unknown"],
    ["reserved capability", (m) => { m.capabilities = ["terminal:read"]; }, "is reserved"],
    ["duplicate capability (a warning)", (m) => { m.capabilities = ["floor:read", "floor:read"]; }, "warning: mod.json: capabilities: floor:read is there two times"],
    ["M4 capability in an M3 build", (m) => { m.capabilities = ["tasks:write"]; }, "tasks:write needs Agent Tower with M4"],
    ["net: in an M3 build", (m) => { m.capabilities = ["net:api.example.com"]; }, "net:api.example.com needs Agent Tower with M4"],
    ["net: with an IP address (M4)", (m) => { m.capabilities = ["net:10.0.0.1"]; }, "is an IP address", "m4"],
    ["net: with an IPv6 address (M4)", (m) => { m.capabilities = ["net:[::1]:80"]; }, "is an IP address", "m4"],
    ["net: with a path (M4)", (m) => { m.capabilities = ["net:example.com/api"]; }, "is not a DNS name", "m4"],
    ["net: with a wildcard (M4)", (m) => { m.capabilities = ["net:*.example.com"]; }, "is not a DNS name", "m4"],
    ["net: upper case (M4)", (m) => { m.capabilities = ["net:Example.com"]; }, "is not lower case", "m4"],
    ["net: trailing dot (M4)", (m) => { m.capabilities = ["net:example.com."]; }, "ends with a dot", "m4"],
    ["net: letters outside ASCII (M4)", (m) => { m.capabilities = ["net:bücher.example"]; }, "outside ASCII", "m4"],
    ["net: port 0 (M4)", (m) => { m.capabilities = ["net:example.com:0"]; }, "port that is not 1 to 65535", "m4"],
    ["net: port 65536 (M4)", (m) => { m.capabilities = ["net:example.com:65536"]; }, "port that is not 1 to 65535", "m4"],
    ["net: two ports (M4)", (m) => { m.capabilities = ["net:example.com:80:81"]; }, "port that is not 1 to 65535", "m4"],
];

/** [name, change of the raw text of mod.json (a Buffer from a string), the text that a finding must contain] */
const RAW_BREAKS = [
    ["duplicate key at the top", (t) => t.replace('"name": "Team pulse",', '"name": "Team pulse",\n    "name": "Other",'), "the key \"name\" is there two times"],
    ["duplicate key in a panel", (t) => t.replace('"id": "main",', '"id": "main",\n            "id": "other",'), "the key \"panels[0].id\" is there two times"],
    ["api 1.0", (t) => t.replace('"api": 1,', '"api": 1.0,'), "api: must be the JSON integer 1"],
    ["api 1e0", (t) => t.replace('"api": 1,', '"api": 1e0,'), "api: must be the JSON integer 1"],
    ["min 200.0", (t) => t.replace('"w": 200', '"w": 200.0'), "min:"],
    ["a comment", (t) => t.replace("{", "{\n    // a comment"), "not valid JSON"],
    ["a trailing comma", (t) => t.replace('"capabilities": ["floor:read"]', '"capabilities": ["floor:read"],'), "not valid JSON"],
    ["not JSON", () => "{ id: 1 }", "not valid JSON"],
];

/** [name, change of the bytes of mod.json, the text that a finding must contain] */
const BYTE_BREAKS = [
    ["a byte order mark", (b) => Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), b]), "byte order mark"],
    ["a byte that is not UTF-8", (b) => Buffer.from(b.toString("latin1").replace("Team pulse", "Team p\xfflse"), "latin1"), "is not UTF-8"],
];

/** [name, change of the copy (folder), the text that a finding must contain] */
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

/** [name, change of the copy, build]: each one must give NO finding (the rule does not refuse too much). */
const PASSES = [
    ["version 0.0.0", (copy) => editManifest(copy, (m) => { m.version = "0.0.0"; })],
    ["version parts of 9 digits", (copy) => editManifest(copy, (m) => { m.version = "999999999.0.123456789"; })],
    ["name of 60 code points of 2 UTF-16 units", (copy) => editManifest(copy, (m) => { m.name = "😀".repeat(60); })],
    ["no source (a local mod)", (copy) => editManifest(copy, (m) => { delete m.source; })],
    ["min 1 and 10000", (copy) => editManifest(copy, (m) => { m.panels[0].min = { w: 1, h: 10000 }; })],
    ["entry in a sub-folder", (copy) => {
        mkdirSync(join(copy, "sub"));
        writeFileSync(join(copy, "sub/index.html"), readFileSync(join(copy, "index.html")));
        editManifest(copy, (m) => { m.panels[0].entry = "sub/index.html"; });
    }],
    ["entry extension in upper case", (copy) => {
        writeFileSync(join(copy, "PANEL.HTML"), readFileSync(join(copy, "index.html")));
        editManifest(copy, (m) => { m.panels[0].entry = "PANEL.HTML"; });
    }],
    ["an icon in a sub-folder", (copy) => {
        mkdirSync(join(copy, "img"));
        writeFileSync(join(copy, "img/icon.svg"), '<svg xmlns="http://www.w3.org/2000/svg"/>');
        editManifest(copy, (m) => { m.panels[0].icon = "img/icon.svg"; });
    }],
    ["place tab of a built-in panel and of another mod", (copy) => editManifest(copy, (m) => {
        m.panels[0].place = "tab:builtin/task-board";
        m.panels.push({ ...m.panels[0], id: "second", single: false, place: "tab:weather/main" });
    })],
    ["unknown fields at each level", (copy) => editManifest(copy, (m) => {
        m.later = 1;
        m.panels[0].later = { a: 1 };
        m.panels[0].min.later = true;
    })],
    ["a dot file counts and is allowed", (copy) => writeFileSync(join(copy, ".gitignore"), "x\n")],
    ["M4 names and net: forms in an M4 build", (copy) => editManifest(copy, (m) => {
        m.capabilities = ["floor:read", "tasks:write", "sessions:control", "attention:write", "floor:control",
            "net:api.example.com", "net:api.example.com:443", "net:xn--bcher-kva.example", "net:localhost:8080", "net:127.0.0.1"];
    }), "m4"],
];

function editManifest(copy, change) {
    const path = join(copy, "mod.json");
    const m = JSON.parse(readFileSync(path, "utf8"));
    change(m);
    writeFileSync(path, JSON.stringify(m, null, 4));
}

function selfTest() {
    let failed = 0;
    let runs = 0;
    const clean = check(FIXTURE);
    console.log(`fixture: ${clean.length === 0 ? "no finding" : clean.join(" | ")}`);
    if (clean.length) failed++;
    const inCopy = (change, build, folderName = "team-pulse") => {
        const base = mkdtempSync(join(tmpdir(), "check-mod-"));
        const copy = join(base, folderName);
        try {
            cpSync(FIXTURE, copy, { recursive: true });
            change(copy);
            return check(copy, { build });
        } finally {
            rmSync(base, { recursive: true, force: true });
        }
    };
    const red = (name, change, expect, build = "m3", folderName = "team-pulse") => {
        runs++;
        const lines = inCopy(change, build, folderName);
        const hit = lines.some((l) => l.includes(expect));
        console.log(`${hit ? "red  " : "GREEN"} ${name}${hit ? "" : `  (expected "${expect}", got: ${lines.join(" | ") || "nothing"})`}`);
        if (!hit) failed++;
    };
    const green = (name, change, build = "m3") => {
        runs++;
        const lines = inCopy(change, build);
        console.log(`${lines.length === 0 ? "pass " : "FOUND"} ${name}${lines.length ? `  (${lines.join(" | ")})` : ""}`);
        if (lines.length) failed++;
    };
    const manifestPath = (copy) => join(copy, "mod.json");
    for (const [name, change, expect, build] of BREAKS) {
        red(`mod.json: ${name}`, (copy) => editManifest(copy, change), expect, build);
    }
    for (const [name, change, expect] of RAW_BREAKS) {
        red(`mod.json text: ${name}`, (copy) => {
            const text = readFileSync(manifestPath(copy), "utf8");
            const changed = change(text);
            if (changed === text) throw new Error(`the break "${name}" changed nothing`);
            writeFileSync(manifestPath(copy), changed);
        }, expect);
    }
    for (const [name, change, expect] of BYTE_BREAKS) {
        red(`mod.json bytes: ${name}`, (copy) => writeFileSync(manifestPath(copy), change(readFileSync(manifestPath(copy)))), expect);
    }
    for (const [name, file, change, expect] of FILE_BREAKS) {
        red(`${file}: ${name}`, (copy) => {
            const path = join(copy, file);
            writeFileSync(path, change(readFileSync(path, "utf8")));
        }, expect);
    }
    red("mod.json: larger than 64 KB", (copy) => editManifest(copy, (m) => { m.padding = "x".repeat(MANIFEST_MAX); }), "at most 65536");
    red("folder with 2001 files (dot files count)", (copy) => {
        const have = readdirSync(copy).length;
        for (let n = 0; n < FILES_MAX + 1 - have; n++) writeFileSync(join(copy, `.f${n}`), "");
    }, "at most 2000");
    red("folder name that is not a valid id", () => {}, "error: .: The folder name is not a valid mod id.", "m3", "Team_Pulse");
    for (const [name, change, build] of PASSES) green(`must pass: ${name}`, change, build);
    console.log(failed ? `self-test failed: ${failed} of ${runs}` : `self-test passed: ${runs} cases (each break red, each "must pass" clean)`);
    return failed ? 1 : 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const args = process.argv.slice(2);
    if (args[0] === "--self-test") process.exit(selfTest());
    let build = "m3";
    if (args[0] === "--build") {
        build = args[1];
        args.splice(0, 2);
    }
    const folder = args[0];
    if (!(build in CAPS) || args.length !== 1 || !existsSync(folder) || !statSync(folder).isDirectory()) {
        console.error("usage: node examples/check-mod.mjs [--build m3|m4] <mod folder> | --self-test");
        process.exit(2);
    }
    const lines = check(folder, { build });
    for (const line of lines) console.log(line);
    const failed = lines.some((l) => l.startsWith("error:"));
    console.log(failed ? "check failed" : "check passed");
    process.exit(failed ? 1 : 0);
}
