// The plugin of Agent Tower for OpenCode. The app writes this file and gives its path to
// OpenCode in the config of each session that it starts. See `adapter/opencode.rs`.
//
// The plugin turns the events of OpenCode into the hook payloads that the app knows from the
// other CLIs, and it runs the hook program of the app for each payload. The hook program reads
// TOWER_SESSION and TOWER_SOCKET from the environment. Outside a session of the app (no
// TOWER_HOOK), the plugin does nothing.
import { spawn } from "node:child_process";

const HOOK = process.env.TOWER_HOOK;
const INSTRUCTIONS = process.env.TOWER_INSTRUCTIONS;
// A resume: the session that OpenCode loads, and the first message for it. OpenCode ignores
// `--prompt` when it loads a session.
const RESUME_SESSION = process.env.TOWER_RESUME_SESSION;
const RESUME_PROMPT = process.env.TOWER_RESUME_PROMPT;
const RESUME_PROMPT_DELAY_MS = 1500;
// The plugin loads before the prompt of the TUI takes input. PROBED with OpenCode 1.19.6: a paste
// 0.5 s after the load is lost, and a paste 1.5 s after the load starts a turn.
const READY_DELAY_MS = 2500;

// Run the hook program with one payload. The answer is its standard output (empty on an error).
function hook(payload) {
    return new Promise((resolve) => {
        let out = "";
        let child;
        try {
            child = spawn(HOOK, [], { stdio: ["pipe", "pipe", "ignore"] });
        } catch {
            resolve("");
            return;
        }
        child.stdout.on("data", (chunk) => (out += chunk));
        child.on("error", () => resolve(""));
        child.on("close", () => resolve(out));
        child.stdin.on("error", () => {});
        child.stdin.end(JSON.stringify(payload));
    });
}

export const AgentTower = async ({ client }) => {
    if (!HOOK) return {};

    // The payloads go one after the other, so the app gets them in the order of the events.
    let queue = Promise.resolve();
    const send = (payload) => {
        const result = queue.then(() => hook(payload));
        queue = result.then(
            () => {},
            () => {},
        );
        return result;
    };

    let root = RESUME_SESSION || null; // The ID of the session of this process.
    const children = new Set(); // Sessions of subagents.
    let busy = false;
    let started = false; // The app knows that the session is up.
    let continued = false; // The turn that runs came from a message at the end of the last turn.

    const isRoot = (id) => {
        if (!id || children.has(id)) return false;
        if (root === null) root = id;
        return id === root;
    };

    // The app pastes a waiting message when it gets `SessionStart`, so this event waits until
    // the prompt takes input. A turn that starts before that time (a first message) tells the
    // app that the session is up, and then `SessionStart` is not sent.
    setTimeout(() => {
        if (started) return;
        started = true;
        void send({ hook_event_name: "SessionStart", source: RESUME_SESSION ? "resume" : "startup" });
    }, READY_DELAY_MS);
    if (RESUME_SESSION && RESUME_PROMPT) {
        // The delay lets the TUI load the session first, so the turn shows on the screen.
        setTimeout(() => {
            client.session.promptAsync({ path: { id: RESUME_SESSION }, body: { parts: [{ type: "text", text: RESUME_PROMPT }] } }).catch(() => {});
        }, RESUME_PROMPT_DELAY_MS);
    }

    const hooks = {
        event: async ({ event }) => {
            const p = event.properties ?? {};
            switch (event.type) {
                case "session.created":
                    if (p.info?.parentID) children.add(p.info.id ?? p.sessionID);
                    else isRoot(p.info?.id ?? p.sessionID);
                    break;
                case "session.status":
                    if (!isRoot(p.sessionID)) break;
                    if (p.status?.type === "busy" && !busy) {
                        busy = true;
                        started = true;
                        void send({ hook_event_name: "UserPromptSubmit", session_id: root });
                    }
                    break;
                case "permission.asked":
                    // A question of a subagent is a question for the operator too.
                    void send({ hook_event_name: "PermissionRequest", session_id: root ?? p.sessionID, tool_name: p.permission });
                    break;
                case "question.asked":
                    // The question tool: OpenCode waits for an answer of the operator.
                    void send({ hook_event_name: "PermissionRequest", session_id: root ?? p.sessionID, tool_name: "question" });
                    break;
                case "permission.replied":
                case "question.replied":
                case "question.rejected":
                    void send({ hook_event_name: "PostToolUse", session_id: root ?? p.sessionID });
                    break;
                case "session.idle": {
                    if (!isRoot(p.sessionID)) break;
                    // OpenCode sends `session.idle` two times after an abort. Only the first one counts.
                    if (!busy) break;
                    busy = false;
                    // `stop_hook_active` is true when this turn came from a message at the end of
                    // the last turn. The app uses it to limit such turns in a row.
                    const answer = await send({ hook_event_name: "Stop", session_id: root, stop_hook_active: continued });
                    continued = false;
                    let reason = null;
                    try {
                        const parsed = JSON.parse(answer);
                        if (parsed?.decision === "block" && typeof parsed.reason === "string") reason = parsed.reason;
                    } catch {
                        // No answer or no JSON: the turn ends.
                    }
                    if (reason) {
                        try {
                            await client.session.promptAsync({ path: { id: root }, body: { parts: [{ type: "text", text: reason }] } });
                            continued = true;
                        } catch {
                            // No turn starts, but the app keeps `working` after a Stop that it
                            // blocked. `Interrupt` tells the app that the turn ended.
                            void send({ hook_event_name: "Interrupt", session_id: root });
                        }
                    }
                    break;
                }
            }
        },
    };
    if (INSTRUCTIONS) {
        // Not for a subagent: the instructions give the role and the tools of the employee.
        hooks["experimental.chat.system.transform"] = async (input, output) => {
            if (!children.has(input?.sessionID)) output.system.push(INSTRUCTIONS);
        };
    }
    return hooks;
};
