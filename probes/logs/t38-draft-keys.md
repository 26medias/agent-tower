# Probe T-38: which keys clear the input box (2026-11-24)

Purpose: evidence for the draft rules of `crates/core/src/session.rs` (spec 4.5 rule 4).

Method: each CLI ran in a private tmux server (`tmux -L t38`, 120x30), in an empty scratch
folder. `tmux send-keys` typed the keys. `tmux capture-pane` read the screen after each step.
No prompt was submitted to a model. Versions: Claude Code 2.1.331, codex-cli 0.171.0,
OpenCode 1.19.6.

## Claude Code 2.1.331

| Step | Box before | Keys | Box after / screen |
|---|---|---|---|
| 1 | empty | `hello draft` | `❯ hello draft` |
| 2 | `hello draft` | Esc | `❯ hello draft` (not cleared) |
| 3 | `hello draft` | Esc, 1 s later | `❯ hello draft` (not cleared) |
| 4 | `hello draft` | `second text` | `❯ hello draftsecond text` (the text merges) |
| 5 | `hello draftsecond text` | Ctrl+C | empty (placeholder `Try "write a test for <filepath>"`) |
| 6 | empty | `third`, then Esc Esc in one `send-keys` (fast) | empty (cleared) |
| 7 | empty | Esc Esc (fast) | the "Rewind" dialog opens (`Nothing to rewind to yet.`) |
| 8 | (Rewind) | Esc | dialog closed, box empty |
| 9 | empty | `/help`, Enter | the help dialog opens (`←/→ to switch · Esc to close`) |
| 10 | (help dialog) | Ctrl+C | the help dialog is STILL open |
| 11 | (help dialog) | Esc | dialog closed, box empty |
| 12 | empty | `/he` | box `/he`, the command menu shows |
| 13 | `/he` + menu | Ctrl+C | box empty, menu closed |
| 14 | empty | `!sleep 12`, Enter, then `typed while working` | shell command runs, box `typed while working` |
| 15 | `typed while working` (working) | Ctrl+C | `Interrupted`, the box KEEPS `typed while working` |
| 16 | empty (new session) | Ctrl+R | history search view (`Enter to use · Esc to cancel`) |
| 17 | (history search) | Enter | an OLD PROMPT is now in the box. No printable key was typed |
| 18 | old prompt | Ctrl+C, then Up | Up recalls an old prompt into the box |
| 19 | empty | Tab | box empty, hint `Use alt+t to toggle thinking` |

The help screen of 2.1.331 says: `esc esc to clear input`, `ctrl+s to stash prompt`,
`ctrl+g to edit in $EDITOR`, `alt+p to switch model`.

## Codex 0.171.0

| Step | Box before | Keys | Box after / screen |
|---|---|---|---|
| 1 | empty | `hello draft` | `hello draft`, hint `tab to queue message` |
| 2 | `hello draft` | Esc | `› hello draft` (not cleared) |
| 3 | `hello draft` | Esc Esc (fast) | `› hello draft` (not cleared) |
| 4 | `hello draft` | Ctrl+C | empty (`› Ask Codex to do anything`) |
| 5 | empty | `/model`, Enter | the model picker opens (`enter select · esc back`) |
| 6 | (picker) | Ctrl+C | picker closed, box empty |

## OpenCode 1.19.6

| Step | Box before | Keys | Box after |
|---|---|---|---|
| 1 | empty | `hello draft` | `hello draft` |
| 2 | `hello draft` | Ctrl+C | empty (placeholder `Ask anything…`) |

## Conclusions used in T-38

1. Ctrl+C at the idle prompt clears typed text in the three CLIs.
2. A single Esc never clears the box (Claude, Codex). A fast Esc Esc clears it in Claude
   only, and on an empty box it opens the Rewind dialog. So Esc does not clear the flag.
3. Ctrl+C does NOT close the Claude `/help` dialog. So Ctrl+C may clear the flag only when
   no Enter (and no key that opens a view or recalls text) came after the typing.
4. Ctrl+C in `working` keeps the text in the box (Claude). So Ctrl+C clears the flag only in
   `idle` and `done`.
5. Ctrl+R + Enter puts an old prompt in the box with no printable key. Ctrl+R keeps the flag.
