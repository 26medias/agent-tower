#!/bin/bash
# The README screenshots of the real app (T-127): a demo floor "Lumen Notes" and a scratch HOME, all under
# /tmp/demo, so no private path or name shows in a picture. No model runs: demo-cli.py acts as claude, codex
# and opencode, reports its status with the real tower-hook and calls the real `tower` MCP tools.
#
# Usage, from the repository root, after `pnpm run setup`:
#   pnpm --dir ui build && cargo build --release --workspace --features tauri/custom-protocol
#   prototype/readme-demo/setup-demo.sh            # removes and makes /tmp/demo again
#   Xvfb :97 -screen 0 1440x900x24 -nolisten tcp &
#   /tmp/demo/run-app.sh &                         # then resize the window to 1440 x 900 (xdotool)
# In the app: select Eve, press "start". Eve starts Pia; Pia makes 7 tasks and assigns 5 (the app starts
# Kai, Leo, Noor and Rhea); Leo sets T-2 to review; Pia merges it; Rhea asks a question and sets T-5 to
# blocked. After about 20 s, take the pictures (`import -window root <file>.png` on DISPLAY=:97):
#   main-window.png      the tab of Kai
#   org-chart.png        the Hierarchy view
#   question-dialog.png  the question button of the app bar (crop 780x540+330+180)
#   layout-edit.png      Ctrl+Shift+L, then drag the header of "Team activity" to the right edge of the office
#   floor-manager.png    the button "Floor manager" (crop 480x340+480+280)
#   task-board.png       the task column, and the same column with T-2 open, side by side (crop 260x872+1180+28)
# The log of the demo CLI is /tmp/demo/demo.log. Stop the app by its PID when you are done.
set -e
repo=$(cd "$(dirname "$0")/../.." && pwd)
release="${1:-$repo/target/release}"
[ -x "$release/agent-tower" ] && [ -x "$release/tower-hook" ] || { echo "no release build in $release"; exit 1; }
D=/tmp/demo
if pgrep -f "$release/agent-tower" > /dev/null; then echo "the demo app runs: stop it first"; exit 1; fi
rm -rf "$D"
mkdir -p "$D/home/.config/dev.agenttower.app" "$D/home/.local/share" "$D/home/.cache" "$D/run" "$D/bin" "$D/lumen-notes"
chmod 700 "$D/run"
sed "s#@TOWER_HOOK@#$release/tower-hook#" "$repo/prototype/readme-demo/demo-cli.py" > "$D/bin/demo-cli.py"
chmod 755 "$D/bin/demo-cli.py"
for cli in claude codex opencode; do ln -s "$D/bin/demo-cli.py" "$D/bin/$cli"; done
cat > "$D/run-app.sh" <<EOF
#!/bin/sh
export DISPLAY=\${DISPLAY:-:97} DISABLE_AUTOUPDATER=1 HOME=$D/home SHELL=/bin/bash
export XDG_CONFIG_HOME=$D/home/.config XDG_DATA_HOME=$D/home/.local/share XDG_CACHE_HOME=$D/home/.cache XDG_RUNTIME_DIR=$D/run
export PATH=/usr/local/bin:/usr/bin:/bin
unset DBUS_SESSION_BUS_ADDRESS ANTHROPIC_API_KEY OPENAI_API_KEY
cd $D
exec dbus-run-session -- $release/agent-tower
EOF
chmod 755 "$D/run-app.sh"
cat > "$D/home/.gitconfig" <<'EOF'
[user]
    name = Demo
    email = demo@example.invalid
[init]
    defaultBranch = main
EOF
cat > "$D/home/.config/dev.agenttower.app/floors.toml" <<EOF
floors = ["$D/lumen-notes"]
EOF
cat > "$D/home/.config/dev.agenttower.app/programs.toml" <<EOF
[programs]
claude = "$D/bin/claude"
codex = "$D/bin/codex"
opencode = "$D/bin/opencode"

[interface]
notify_on_question = false
EOF

# The project: a small notes app, with a git history.
P="$D/lumen-notes"
mkdir -p "$P/docs/design" "$P/server/src/routes" "$P/client/src/sync" "$P/app/src/theme" "$P/tests/e2e"
printf '# Lumen Notes\n\nA notes app with sync between devices.\n' > "$P/README.md"
printf '# Roadmap\n\n- 1.4: sync of notes, dark theme, export to Markdown.\n' > "$P/docs/roadmap.md"
printf '# Sync\n\n## 1. Goal\nThe same notes on each device.\n\n## 2. Server\nA change log for each note.\n' > "$P/docs/spec-sync.md"
printf '# Dark theme\n\nBackground #101826, accent #5ee0c0.\n' > "$P/docs/design/dark.md"
printf 'pub fn routes() {}\n' > "$P/server/src/routes/notes.rs"
printf 'export const queue = [];\n' > "$P/client/src/sync/queue.ts"
printf ':root { --bg: #fff; }\n' > "$P/app/src/theme/light.css"
printf '# e2e tests\n' > "$P/tests/e2e/README.md"
printf '.swarm/state/\n.swarm/worktrees/\n.swarm/reports/\n' > "$P/.gitignore"

mkdir -p "$P/.swarm/employees"
cat > "$P/.swarm/floor.toml" <<'EOF'
version = 1
name = "Lumen Notes"

[defaults]
cli = "claude"

[brand]
description = "A notes app with sync between devices. Demo floor."
EOF
emp() { # slug name role manager cli model effort permission text
    {
        echo "+++"
        echo "name = \"$2\""
        echo "role = \"$3\""
        [ "$4" = "-" ] || echo "manager = \"$4\""
        echo "cli = \"$5\""
        echo "model = \"$6\""
        echo "effort = \"$7\""
        echo "permission = \"$8\""
        echo "+++"
        echo "$9"
    } > "$P/.swarm/employees/$1.md"
}
emp ceo   "Eve"  "CEO"               "-"   claude   opus                    high   read-only        "You lead the floor. You turn the requests of the operator into goals for the Project Manager."
emp pm    "Pia"  "Project Manager"   "ceo" claude   sonnet                  medium read-only        "You plan the work. You make small tasks, give them to the team and follow them until they are done."
emp eng-1 "Kai"  "Backend Engineer"  "pm"  codex    gpt-6.2-sol             high   edit-in-worktree "You build the server: the API, the database and the sync."
emp eng-2 "Leo"  "Frontend Engineer" "pm"  claude   sonnet                  medium edit-in-worktree "You build the client: the editor, the sync client and the export."
emp des   "Noor" "Designer"          "pm"  opencode zai-coding-plan/glm-5.4 medium edit-in-worktree "You own the look: the themes, the icons and the layout of the screens."
emp qa    "Rhea" "QA Engineer"       "pm"  codex    gpt-6.1-terra           medium edit-in-worktree "You write and run the tests, and you check each change before the release."

cd "$P"
HOME="$D/home" git init -q -b main
HOME="$D/home" git add -A
HOME="$D/home" git commit -q -m "Lumen Notes 1.3"
echo "Demo floor: $P. Start the app with $D/run-app.sh"
