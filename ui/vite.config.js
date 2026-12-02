import { defineConfig } from "vitest/config";
import { sveltekit } from "@sveltejs/kit/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";
const host = process.env.TAURI_DEV_HOST;
// The version of the app, for the Settings panel. It is the version of `ui/package.json`, which
// has the same number as `Cargo.toml` and `src-tauri/tauri.conf.json`.
const appVersion = process.env.npm_package_version ?? "dev";

// The test frame of the proofs L-6 and L-7 (docs/spec.md 11.9), at /__test/frame.html. Only the
// dev server has it (`apply: "serve"`), so the built app never has a test page. The e2e scripts
// run against `pnpm dev`.
/** @type {import("vite").Plugin} */
const testFrame = {
    name: "tower-test-frame",
    apply: "serve",
    configureServer(server) {
        server.middlewares.use("/__test/frame.html", (_request, response) => {
            const page = readFileSync(new URL("./e2e/test-frame.html", import.meta.url));
            response.setHeader("Content-Type", "text/html; charset=utf-8");
            response.end(page);
        });
    },
};

// https://vite.dev/config/
export default defineConfig(() => ({
    plugins: [sveltekit(), testFrame],
    define: { __APP_VERSION__: JSON.stringify(appVersion) },

    test: {
        include: ["src/**/*.test.ts"],
        environment: "node",
    },

    // Vite options for Tauri, applied in `tauri dev` and `tauri build`.
    //
    // 1. Do not hide Rust errors.
    clearScreen: false,
    // 2. Tauri expects a fixed port. Fail if the port is busy.
    server: {
        port: 1420,
        strictPort: true,
        host: host || "127.0.0.1",
        hmr: host
            ? {
                  protocol: "ws",
                  host,
                  port: 1421,
              }
            : undefined,
        watch: {
            // 3. Do not watch src-tauri.
            ignored: ["**/src-tauri/**"],
        },
    },
}));
