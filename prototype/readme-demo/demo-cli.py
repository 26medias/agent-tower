#!/usr/bin/python3
"""A scripted demo CLI for the README screenshots (T-127). It runs no model and costs no tokens.
setup-demo.sh copies it to /tmp/demo/bin and links it as `claude`, `codex` and `opencode`.

The app starts it as `claude`, `codex` or `opencode` (symlinks). It:
- reports its status with the real `tower-hook` (SessionStart, UserPromptSubmit, Stop);
- calls the real `tower` MCP tools of the app (task_create, task_assign, task_update, ask_operator, ...);
- prints a short staged transcript of what it does.
The employee comes from the role text that the app gives ("Your name is X. ... Your slug is "y"").
"""
import json, os, re, sys, time, uuid, urllib.request, threading

KIND = os.path.basename(sys.argv[0])
VERSIONS = {"claude": "2.1.330 (Claude Code)", "codex": "codex-cli 0.171.0", "opencode": "1.19.6"}
if "--version" in sys.argv[1:] or "-V" in sys.argv[1:]:
    print(VERSIONS.get(KIND, "1.0.0"))
    sys.exit(0)

HOOK = "@TOWER_HOOK@"  # setup-demo.sh writes the path of tower-hook here
ALL = " ".join(sys.argv[1:]) + " " + os.environ.get("TOWER_INSTRUCTIONS", "") + " " + os.environ.get("OPENCODE_CONFIG_CONTENT", "")
m = re.search(r'Your name is ([^.]+)\. Your role is ([^.]+)\. Your slug is \\?"([^"\\]+)', ALL)
NAME, ROLE, SLUG = (m.group(1), m.group(2), m.group(3)) if m else ("?", "?", "?")
url = re.search(r'(http://127\.0\.0\.1:\d+[^\s"\'\\,}]*)', ALL)
MCP = url.group(1) if url else None
TOKEN = os.environ.get("TOWER_MCP_TOKEN", "")
SID = str(uuid.uuid4())
if "--session-id" in sys.argv:
    SID = sys.argv[sys.argv.index("--session-id") + 1]
MODEL = ""
for flag in ("--model", "-m"):
    if flag in sys.argv:
        MODEL = sys.argv[sys.argv.index(flag) + 1]
LOG = "/tmp/demo/demo.log"

B, D, G, C, Y, R, RED = "\x1b[1m", "\x1b[2m", "\x1b[32m", "\x1b[36m", "\x1b[33m", "\x1b[0m", "\x1b[31m"


def log(text):
    if LOG:
        with open(LOG, "a") as f:
            f.write(f"{time.strftime('%T')} {KIND} {SLUG}: {text}\n")


def out(text=""):
    sys.stdout.write(text.replace("\n", "\r\n") + "\r\n")
    sys.stdout.flush()


def hook(event, extra=None):
    if not HOOK:
        return
    payload = {"session_id": SID, "transcript_path": f"/tmp/demo/{SID}.jsonl", "cwd": os.getcwd(), "hook_event_name": event}
    if event == "SessionStart":
        payload.update({"source": "startup", "model": MODEL or "demo"})
    else:
        payload.update({"prompt_id": "turn-1", "turn_id": "turn-1", "permission_mode": "default"})
    if event == "Stop":
        payload["stop_hook_active"] = False
    payload.update(extra or {})
    import subprocess
    try:
        done = subprocess.run([HOOK], input=json.dumps(payload).encode(), capture_output=True, timeout=25)
        return done.stdout.decode(errors="replace")
    except Exception as e:  # never stop the demo
        log(f"hook {event} failed: {e}")
    return ""


def stop():
    """End the turn. A message that waits comes back as a block reason: the turn goes on with it."""
    for _ in range(4):
        answer = hook("Stop")
        try:
            reason = json.loads(answer.splitlines()[0]).get("reason") if answer.strip() else None
        except (ValueError, IndexError):
            reason = None
        if not reason:
            return
        out("")
        out(f"{D}Stop hook:{R}")
        handle(reason)


def tool(name, args):
    """One tools/call on the MCP endpoint of the app. Returns the text of the result."""
    if not MCP:
        return "(no MCP)"
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}).encode()
    req = urllib.request.Request(MCP, data=body, headers={"Content-Type": "application/json", "Accept": "application/json, text/event-stream", "Authorization": f"Bearer {TOKEN}"})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            answer = json.loads(r.read())
        content = answer.get("result", {}).get("content", [])
        text = " ".join(c.get("text", "") for c in content) or json.dumps(answer.get("error", answer))
    except Exception as e:
        text = f"error: {e}"
    log(f"{name}({json.dumps(args)[:120]}) -> {text[:200]}")
    return text


def step(text, wait=0.6):
    out(f"{G}●{R} {text}")
    time.sleep(wait)


def result(text, wait=0.3):
    first = text.strip().splitlines()[0] if text.strip() else ""
    out(f"  {D}⎿  {first[:110]}{R}")
    time.sleep(wait)


def call(name, args, show=None, wait=0.6):
    shown = show or ", ".join(f'{k}="{v}"' if isinstance(v, str) else f"{k}={json.dumps(v)}" for k, v in args.items())
    if len(shown) > 100:
        shown = shown[:97] + "..."
    step(f"{B}tower - {name}{R}({shown})", 0.2)
    text = tool(name, args)
    result(text, wait)
    return text


def say(text, wait=0.8):
    out("")
    for line in text.splitlines():
        out(f"  {line}")
    time.sleep(wait)


def my_task(status=None, tries=40):
    """The first task of this employee (polls: the assignment comes from the pm)."""
    for _ in range(tries):
        args = {"assignee": SLUG}
        if status:
            args["status"] = status
        text = tool("task_list", args)
        found = re.findall(r"\bT-(\d+)\b", text)
        if found:
            return "T-" + found[0]
        time.sleep(1.5)
    return None


def handle(text):
    """A message of the app (a paste or a Stop reason): show it, then a short turn."""
    lines = text.replace("\r", "\n").split("\n")
    for line in lines[:8]:
        out(f"{B}{line}{R}" if line.startswith("[") else line)
    if len(lines) > 8:
        out(f"{D}... ({len(lines) - 8} more lines){R}")
    out("")
    time.sleep(0.8)
    review = re.search(r"\[task (T-\d+) from [^\n]*\]\n[^\n]*\n> Status: review", text.replace("\r", "\n"))
    if SLUG == "pm" and review:
        tid = review.group(1)
        call("task_get", {"task": tid}, wait=0.4)
        step(f"Read .swarm/reports/{tid}.md")
        call("task_diff", {"task": tid}, wait=0.5)
        call("task_merge", {"task": tid}, wait=0.8)
        say(f"{tid} is merged into main.")
    elif SLUG == "ceo" and "plan of 1.4" in text:
        say("Good. I check the board again tonight.")
    else:
        step("Noted.", 0.3)


def header():
    names = {"claude": "Claude Code", "codex": "Codex", "opencode": "OpenCode"}
    out(f"{D}{names.get(KIND, KIND)} {VERSIONS.get(KIND, '').replace(' (Claude Code)', '')}  ·  {MODEL or 'default model'}  ·  demo transcript{R}")
    out("")


def prompt_box():
    out("")
    out(f"{D}─" * 60 + R)
    sys.stdout.write(f"{B}>{R} ")
    sys.stdout.flush()


# ---- the scenes ---------------------------------------------------------------------------

def ceo():
    out(f"{B}> Version 1.4 of Lumen Notes ships on Friday: sync of notes between devices, a dark theme, and the export to Markdown. Plan it with the team.{R}")
    hook("UserPromptSubmit")
    time.sleep(1)
    step("Read docs/roadmap.md")
    step("Read docs/spec-sync.md")
    say("The release has three parts that can run in parallel. I give the plan to Pia.")
    call("employee_start", {"employee": "pm", "message": "Version 1.4 ships on Friday: (1) sync of notes between devices, (2) a dark theme, (3) the export to Markdown. Make the tasks and give them to the team. The spec of the sync is docs/spec-sync.md."}, wait=1)
    say("Pia has the plan. I wait for her report.")
    stop()
    prompt_box()


def pm():
    out(f"{B}[message from Eve (CEO)]{R}")
    out("> Version 1.4 ships on Friday: (1) sync of notes between devices, (2) a dark theme,")
    out("> (3) the export to Markdown. Make the tasks and give them to the team.")
    out("")
    hook("UserPromptSubmit")
    time.sleep(1)
    call("org_chart", {})
    plan = [
        ("Sync notes between devices: the server API", "Endpoints for the change log of notes. See docs/spec-sync.md section 2.", "eng-1"),
        ("Sync notes: the client and the merge of conflicts", "The client side of the sync. A conflict keeps both versions.", "eng-2"),
        ("Dark theme for the editor and the settings", "Use the colours of docs/design/dark.md.", "des"),
        ("Export a notebook to Markdown", "One .md file for each note, with the images in a folder.", "eng-2"),
        ("Test plan for version 1.4", "Sync on two devices, the dark theme, the export. Add the cases to tests/e2e.", "qa"),
        ("Release notes for version 1.4", "Short notes for the store pages.", None),
        ("Update the screenshots of the store pages", "After the dark theme is done.", None),
    ]
    ids = []
    for title, desc, _ in plan:
        text = call("task_create", {"title": title, "description": desc}, show=f'title="{title}"', wait=0.25)
        found = re.search(r"\bT-(\d+)\b", text)
        ids.append("T-" + found.group(1) if found else None)
    for (title, _, who), tid in zip(plan, ids):
        if who and tid:
            call("task_assign", {"task": tid, "employee": who}, wait=0.4)
    call("send", {"to": "ceo", "text": "The plan of 1.4 is on the board: 7 tasks, 5 assigned. Kai and Leo take the sync, Noor the dark theme, Rhea the tests."}, wait=0.5)
    say("The plan of 1.4 is on the board. I follow the tasks and read the reports.")
    stop()
    prompt_box()


def engineer(script):
    hook("UserPromptSubmit")
    tid = my_task()
    if not tid:
        out("no task")
        stop()
        return
    out(f"{B}[task {tid} from Pia (Project Manager)]{R}")
    detail = tool("task_get", {"task": tid})
    title = re.search(r'"title":\s*"([^"]+)"', detail) or re.search(r"Title: (.+)", detail)
    out(f"> Title: {title.group(1) if title else tid}")
    out("")
    call("task_update", {"task": tid, "status": "in_progress"}, wait=0.5)
    script(tid)


def kai(tid):
    step("Read docs/spec-sync.md")
    step("Read server/src/routes/notes.rs")
    step(f"Edit server/src/routes/sync.rs {G}+148{R} {RED}-0{R}")
    step(f"Edit server/src/db/changes.rs {G}+64{R} {RED}-3{R}")
    step("Bash(cargo test -p server sync)")
    result("running 14 tests ... test result: ok. 14 passed; 0 failed")
    step(f"Edit server/src/routes/sync.rs {G}+22{R} {RED}-6{R}")
    out(f"{C}✳ Working on the paging of the change log...{R}")
    # stays in `working`


def leo(tid):
    # Leo has two tasks; the first one goes to review.
    step("Read client/src/sync/queue.ts")
    step(f"Edit client/src/sync/merge.ts {G}+96{R} {RED}-12{R}")
    step(f"Edit client/src/sync/merge.test.ts {G}+71{R} {RED}-0{R}")
    step("Bash(pnpm test sync)")
    result("Tests  23 passed (23)")
    detail = tool("task_get", {"task": tid})
    wt = re.search(r'"worktree":\s*"([^"]+)"', detail)
    reports = re.search(r"The reports folder is `([^`]+)`", ALL)
    if wt:
        path = wt.group(1)
        if not path.startswith("/"):
            path = os.path.join(os.path.dirname(os.path.dirname(reports.group(1))) if reports else ".", path)
        try:
            os.makedirs(os.path.join(path, "client/src/sync"), exist_ok=True)
            with open(os.path.join(path, "client/src/sync/merge.ts"), "a") as f:
                f.write("// Merge two versions of a note: keep both when they conflict.\nexport function merge() {}\n")
        except OSError as e:
            log(f"worktree write failed: {e}")
    if reports:
        with open(os.path.join(reports.group(1), f"{tid}.md"), "w") as f:
            f.write(f"# {tid}\n\nThe client merges the change log. A conflict keeps both versions.\nTests: 23 passed.\n")
    step(f"Write .swarm/reports/{tid}.md")
    call("task_update", {"task": tid, "status": "review", "report": f".swarm/reports/{tid}.md"}, wait=0.5)
    call("send", {"to": "pm", "text": f"{tid} is in review. Report: .swarm/reports/{tid}.md"}, wait=0.5)
    say(f"{tid} is in review. Next: the export to Markdown.")
    stop()
    prompt_box()


def noor(tid):
    step("Read docs/design/dark.md")
    step(f"Edit app/src/theme/dark.css {G}+57{R} {RED}-0{R}")
    step(f"Edit app/src/settings/Appearance.svelte {G}+18{R} {RED}-2{R}")
    step("Bash(pnpm run check)")
    result("0 errors, 0 warnings")
    out(f"{C}✳ Checking the contrast of the code blocks...{R}")


def rhea(tid):
    step("Read tests/e2e/README.md")
    step("Bash(ls tests/e2e)")
    result("editor.spec.ts  export.spec.ts  login.spec.ts  sync.spec.ts")
    step(f"Edit tests/e2e/sync.spec.ts {G}+40{R} {RED}-0{R}")
    say("The sync test needs a second device. I ask the operator.")
    call("ask_operator", {
        "subject": "Which second device for the sync test?",
        "context": "The e2e test of the sync needs two devices. Option 1 uses two browser profiles on this machine (fast, no cost). Option 2 uses the Android emulator (slow, closer to the users). I recommend option 1 for each run, and option 2 once before the release.",
        "choices": ["Two browser profiles", "The Android emulator", "Both, as you recommend"],
        "allow_text": True,
        "task": tid,
    }, show='subject="Which second device for the sync test?", choices=[3]', wait=0.5)
    call("task_update", {"task": tid, "status": "blocked", "note": "Waits for the answer of the operator: the second device."}, wait=0.5)
    say("Blocked until the operator answers.")
    stop()
    prompt_box()


def idle_text():
    out(f"{D}Ready.{R}")
    stop()
    prompt_box()


def drain():
    # Read the input of the app as a TUI in raw mode: a bracketed paste, then Enter, is one prompt.
    buf = b""
    try:
        while True:
            data = os.read(0, 4096)
            if not data:
                break
            buf += data
            while True:
                start, end = buf.find(b"\x1b[200~"), buf.find(b"\x1b[201~")
                if start != -1 and end == -1:
                    break  # the paste is not complete
                cut = end + 6 if start != -1 else 0
                enter = buf.find(b"\r", cut)
                if enter == -1:
                    break
                text = buf[:enter].replace(b"\x1b[200~", b"").replace(b"\x1b[201~", b"").decode(errors="replace")
                buf = buf[enter + 1:]
                if text.strip():
                    out("")
                    hook("UserPromptSubmit")
                    handle(text)
                    stop()
                    prompt_box()
    except OSError:
        pass
    while True:
        time.sleep(3600)


def main():
    try:
        import tty
        tty.setraw(0)
        sys.stdout.write("\x1b[?2004h")
    except Exception as e:
        log(f"raw mode failed: {e}")
    log(f"start model={MODEL} mcp={'yes' if MCP else 'no'}")
    header()
    hook("SessionStart")
    time.sleep(0.8)
    scenes = {"ceo": ceo, "pm": pm,
              "eng-1": lambda: engineer(kai), "eng-2": lambda: engineer(leo),
              "des": lambda: engineer(noor), "qa": lambda: engineer(rhea)}
    try:
        scenes.get(SLUG, idle_text)()
    except Exception as e:
        log(f"scene failed: {e!r}")
    drain()


main()
