// The file name of a new layout, from the title that the operator types (design note 4.6, "Save as a new layout...").
// The rule: lower case; each run of other characters than a-z and 0-9 becomes "-"; no "-" at the start or the end;
// at most 40 characters (the name pattern of contract 7.1). When the name exists, the app adds a number: `mine-2`,
// then `mine-3`. The built-in names `default` and `focus` always exist.

export const NAME_MAX = 40;
export const BUILTIN_LAYOUTS = ["default", "focus"];
/** The text under the field when the title has no letter or digit (design note 4.6). */
export const NO_LETTER = "Use at least one letter or digit.";

const trimDashes = (s: string) => s.replace(/^-+|-+$/g, "");

/** The name for a title, or "" when the title has no letter or digit. */
export function nameFromTitle(title: string): string {
    return trimDashes(trimDashes(title.toLowerCase().replace(/[^a-z0-9]+/g, "-")).slice(0, NAME_MAX));
}

/** `base`, or `base-2`, `base-3` ... : the first name that is not taken. The result has at most 40 characters. */
export function freeName(base: string, taken: Iterable<string>): string {
    const used = new Set([...BUILTIN_LAYOUTS, ...taken]);
    if (!used.has(base)) return base;
    for (let n = 2; ; n++) {
        const suffix = `-${n}`;
        const name = trimDashes(base.slice(0, NAME_MAX - suffix.length)) + suffix;
        if (!used.has(name)) return name;
    }
}
