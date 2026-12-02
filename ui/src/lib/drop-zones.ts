// The drop zones of the edit mode (design note 5.5). Pure geometry: no Svelte, no DOM.
//
// A unit is a thing with a header in the edit mode: a stack, or a leaf that is a direct child of a row or a column.
// For a target unit of width W and height H:
// - left: x from 0 to 25 % of W; right: x from 75 % to 100 % of W;
// - top: y from 0 to 25 % of H, between the left and right zones; bottom: y from 75 % to 100 % of H, the same;
// - centre: the remaining area, and the header.
// A strip of 24 px along each edge of the layout host is the window edge zone. It comes before the units, with one
// exception: in the edit mode each unit at the top has its header in the top 24 px, and a drop on a header makes a tab.
// So at the top edge only the first TOP_STRIP px are the edge zone; below them the headers come first.
import type { Rect } from "./layout-size";
import { type Drop, type Path, type Side, EDGE_MIN } from "./layout-tree";

/** The width of the window edge strip. */
export const EDGE_STRIP = 24;
/** The part of the top edge strip that is the edge zone (the rest is the headers of the units at the top). */
export const TOP_STRIP = 8;

export type ZoneName = "centre" | Side;
/** The order of the zones for the `Tab` key of a keyboard move (design note 5.4). */
export const ZONES: ZoneName[] = ["centre", "left", "right", "top", "bottom"];

export interface Unit {
    path: Path;
    /** The box of the unit, with its header. */
    rect: Rect;
    /** The box of its header. */
    header: Rect;
    /** The minimum size of the unit. */
    min: { w: number; h: number };
}

export interface Zone {
    drop: Drop;
    /** The exact place and size that the panel gets (the preview). */
    preview: Rect;
}

const inside = (r: Rect, x: number, y: number) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;

/** The zone of a target unit by name. An edge zone needs room for both minimums, else it is `null`. */
export function unitZone(unit: Unit, name: ZoneName, moving: { w: number; h: number }): Zone | null {
    const { x, y, w, h } = unit.rect;
    if (name === "centre") return { drop: { kind: "tab", target: unit.path }, preview: { ...unit.rect } };
    const row = name === "left" || name === "right";
    const half = (row ? w : h) / 2;
    const need = row ? Math.max(moving.w, unit.min.w) : Math.max(moving.h, unit.min.h);
    if (half < need) return null;
    const preview: Rect =
        name === "left" ? { x, y, w: half, h } : name === "right" ? { x: x + half, y, w: half, h } : name === "top" ? { x, y, w, h: half } : { x, y: y + half, w, h: half };
    return { drop: { kind: "split", target: unit.path, side: name }, preview };
}

/** The window edge zone: a new full-height column or full-width row, with the `min` of the panel and 240 px at least. */
export function edgeZone(side: Side, host: { w: number; h: number }, moving: { w: number; h: number }): Zone {
    const row = side === "left" || side === "right";
    const size = Math.min(Math.max(row ? moving.w : moving.h, EDGE_MIN), row ? host.w : host.h);
    const preview: Rect =
        side === "left"
            ? { x: 0, y: 0, w: size, h: host.h }
            : side === "right"
              ? { x: host.w - size, y: 0, w: size, h: host.h }
              : side === "top"
                ? { x: 0, y: 0, w: host.w, h: size }
                : { x: 0, y: host.h - size, w: host.w, h: size };
    return { drop: { kind: "edge", side }, preview };
}

/** The name of the zone of a unit under a point. The header is always the centre. */
export function zoneNameAt(unit: Unit, x: number, y: number): ZoneName {
    if (inside(unit.header, x, y)) return "centre";
    const { x: ux, y: uy, w, h } = unit.rect;
    const fx = (x - ux) / w;
    const fy = (y - uy) / h;
    if (fx < 0.25) return "left";
    if (fx >= 0.75) return "right";
    if (fy < 0.25) return "top";
    if (fy >= 0.75) return "bottom";
    return "centre";
}

/**
 * The zone under a point of the host (host coordinates). `null`: no zone (a drop there puts the panel back).
 * An edge zone with no room for both minimums gives the centre zone of that target (design note 5.5).
 */
export function zoneAt(units: Unit[], host: { w: number; h: number }, x: number, y: number, moving: { w: number; h: number }): Zone | null {
    if (x < 0 || y < 0 || x >= host.w || y >= host.h) return null;
    if (y < TOP_STRIP) return edgeZone("top", host, moving);
    if (x < EDGE_STRIP) return edgeZone("left", host, moving);
    if (x >= host.w - EDGE_STRIP) return edgeZone("right", host, moving);
    if (y >= host.h - EDGE_STRIP) return edgeZone("bottom", host, moving);
    const onHeader = units.find((u) => inside(u.header, x, y));
    if (onHeader) return unitZone(onHeader, "centre", moving);
    const unit = units.find((u) => inside(u.rect, x, y));
    if (!unit) return null;
    const name = zoneNameAt(unit, x, y);
    return unitZone(unit, name, moving) ?? unitZone(unit, "centre", moving);
}
