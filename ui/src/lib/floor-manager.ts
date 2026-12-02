// The texts of the Floor Manager (W spec C.2, W note 3). Pure logic: no Svelte, no Tauri.
import type { CliKind, Status } from "./types";

/** One line of the CLI picker or above the terminal. `warn`: shown in `--st-question`. */
export interface PickerLine {
    text: string;
    warn: boolean;
}

/** A line of the CLI picker. `disabled`: the operator cannot choose that CLI. */
export interface PickerChoice extends PickerLine {
    disabled: boolean;
}

const CLI_LABEL: Record<CliKind, string> = { claude: "Claude", codex: "Codex", opencode: "OpenCode" };

/**
 * The line under a CLI in the picker (the table "Line in the picker" of W spec C.2, T-123). `viewWorks`: the file system
 * view of the app works on this machine (`codex_sandbox_probe` says `works`); `null` while the probe has not answered.
 * Codex and OpenCode have a shell and the network, so with no view they are disabled (DECISION, Maya for the operator,
 * 2026-12-02): the app refuses their start. Claude has no tool, so it starts with or without the view.
 */
export function pickerLine(cli: CliKind, viewWorks: boolean | null, installed = true): PickerChoice {
    // A CLI that the programs check does not find is disabled in the picker.
    if (!installed) return { text: "Not installed.", warn: false, disabled: true };
    if (cli === "claude") {
        return { text: "Claude: has no tool to read or change files. It cannot read the project or your home folder.", warn: false, disabled: false };
    }
    if (viewWorks === false) {
        return { text: "Not available on this computer: it has a shell, and the file system view needs a working bwrap.", warn: true, disabled: true };
    }
    return {
        text: `${CLI_LABEL[cli]}: has a shell and the network. It cannot read the project or your home folder. It can read the system folders (/usr, /etc).`,
        warn: false,
        disabled: false,
    };
}

/** The CLIs of the picker, in their order. */
export const PICKER_CLIS: readonly CliKind[] = ["claude", "codex", "opencode"];

/**
 * The first selection of the picker: the saved CLI, else the floor default CLI, else Claude. When that CLI is not
 * available (not installed, or disabled with no view), the first available CLI of the list (or still the wish, when none
 * is available).
 */
export function firstChoice(saved: CliKind | null, floorDefault: CliKind | null, available: (cli: CliKind) => boolean): CliKind {
    const wish = saved ?? floorDefault ?? "claude";
    if (available(wish)) return wish;
    return PICKER_CLIS.find(available) ?? wish;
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
