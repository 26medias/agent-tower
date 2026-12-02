// The titles of the built-in panels (design note 2) and their icons in `ui/static/art/icons/`.
import { type LayoutLeaf } from "./types";

export const PANELS: Record<string, { title: string; icon: string }> = {
    "builtin/office-header": { title: "Floor", icon: "office-header" },
    "builtin/agents": { title: "Agents", icon: "agents" },
    "builtin/team-activity": { title: "Team activity", icon: "team-activity" },
    "builtin/building": { title: "Building", icon: "building" },
    "builtin/floors": { title: "Floors", icon: "floors" },
    "builtin/office-room": { title: "Floor view", icon: "office-room" },
    "builtin/hierarchy": { title: "Hierarchy", icon: "hierarchy" },
    "builtin/task-board": { title: "Tasks", icon: "task-board" },
};

const terminal = (leaf: LayoutLeaf): boolean => "core" in leaf && leaf.core === "terminal";

/** The title of a leaf. A panel that the app does not know shows its id. */
export function leafTitle(leaf: LayoutLeaf): string {
    if (terminal(leaf)) return "Terminal";
    const panel = (leaf as { panel: string }).panel;
    return PANELS[panel]?.title ?? panel;
}

/** The icon of a panel id (`null`: the terminal), 16 or 32 px. */
export function panelIcon(panel: string | null, size: 16 | 32): string {
    const name = panel === null ? "panel-terminal" : PANELS[panel] ? `panel-${PANELS[panel].icon}` : "mod-default";
    return `/art/icons/${name}-${size}.png`;
}

export function leafIcon(leaf: LayoutLeaf, size: 16 | 32 = 16): string {
    return panelIcon(terminal(leaf) ? null : (leaf as { panel: string }).panel, size);
}
