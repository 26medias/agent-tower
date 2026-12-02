// The texts of the Floor Manager (W spec C.2, W note 3). Pure logic: no Svelte, no Tauri.
import type { CliKind, Status } from "./types";

/** One line of the CLI picker: what keeps that CLI away from the project. `warn`: shown in `--st-question`. */
export interface PickerLine {
    text: string;
    warn: boolean;
}

const CLI_LABEL: Record<CliKind, string> = { claude: "Claude", codex: "Codex", opencode: "OpenCode" };

/**
 * The line under a CLI in the picker (the table "Line in the picker" of W spec C.2). `viewWorks`: the file system view
 * of the app works on this machine (`codex_sandbox_probe` says `works`). With no view, Claude still has no tool.
 */
export function pickerLine(cli: CliKind, viewWorks: boolean, installed = true): PickerLine {
    // A CLI that the programs check does not find is disabled in the picker.
    if (!installed) return { text: "Not installed.", warn: false };
    if (cli === "claude") return { text: "Claude: cannot read the project, and has no tool to change files.", warn: false };
    if (!viewWorks) return { text: `${CLI_LABEL[cli]}: can read and change the files of this computer, the project too.`, warn: true };
    if (cli === "codex") return { text: "Codex: cannot read the project files or change the rules of the app.", warn: false };
    // P6b did not run for OpenCode (NOT TRACED, T-61): the shorter line until it passes.
    return { text: "OpenCode: cannot read the project.", warn: false };
}

/** The CLIs of the picker, in their order. */
export const PICKER_CLIS: readonly CliKind[] = ["claude", "codex", "opencode"];

/**
 * The first selection of the picker: the saved CLI, else the floor default CLI, else Claude. When that CLI is not
 * installed, the first installed CLI of the list (or still the wish, when none is installed).
 */
export function firstChoice(saved: CliKind | null, floorDefault: CliKind | null, installed: (cli: CliKind) => boolean): CliKind {
    const wish = saved ?? floorDefault ?? "claude";
    if (installed(wish)) return wish;
    return PICKER_CLIS.find(installed) ?? wish;
}

/**
 * The line above the terminal of the Floor Manager. A Claude Floor Manager that has not had a turn in this session, in
 * `starting` or `question`, shows the first-start line: a fresh private Claude config asks its startup questions, and the
 * app answers none of them. `project`: the name of the project whose team it edits.
 */
export function terminalLine(cli: CliKind | null | undefined, status: Status, hadTurn: boolean, project: string): PickerLine {
    if (cli === "claude" && !hadTurn && (status === "starting" || status === "question")) {
        return { text: "The first start of Claude asks a few questions. Answer them here.", warn: true };
    }
    return { text: `The Floor Manager changes the floor and the team of ${project}. It does not touch the project files.`, warn: false };
}
