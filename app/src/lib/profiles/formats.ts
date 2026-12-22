// What a field holds (text, a date or a version), the date format letters and the on/off
// options of a variant.

import type { Variant, VariantOptions } from "../api/profile";
import { type FieldRow, fieldSource } from "./rows";

/** The version formats (SPEC §10), with the first version each gives. */
export const VERSION_FORMATS = [
  { format: "x.y", first: "1.0" },
  { format: "x.yz", first: "1.00" },
  { format: "x.y.z", first: "1.0.0" },
];

/**
 * The format of a row whose date is free text, shown as written without date formatting:
 * stored as an empty `format` (SPEC §6.2). It keeps the row a date row, so its format can
 * change back. Such a row has no date default.
 */
export const FREE_TEXT = "free-text";

/** The date formats the editor offers before "Custom…", in LDML letters. */
export const DATE_FORMATS = ["dd/MM/yyyy", "d MMMM yyyy", "d MMM yyyy", "MM/yy", "yyyy-MM-dd"];

/** Whether a row shows a date, a version, or neither: its format, else its key. */
export function formatKind(row: Pick<FieldRow, "key" | "format" | "source">): "date" | "version" | null {
  if (VERSION_FORMATS.some((version) => version.format === row.format)) return "version";
  if (row.format) return "date";
  const key = fieldSource(row);
  return key === "version" ? "version" : key === "date" ? "date" : null;
}

/** What a field holds: plain text, a date or a version. */
export type ValueKind = "text" | "date" | "version";

/** The version format a field takes when it becomes a version: the engine's default. */
const DEFAULT_VERSION_FORMAT = "x.yz";

/**
 * Whether the editor offers the kind of value of `row`: for any field but one reading
 * `date` or `version`, which keeps its own kind and offers its formats only.
 */
export function choosesKind(row: Pick<FieldRow, "key" | "source">): boolean {
  return !["date", "version"].includes(fieldSource(row));
}

/** What `row` holds, as the editor offers it: a free-text format is plain text, except for a field reading `date`. */
export function valueKind(row: Pick<FieldRow, "key" | "format" | "source">): ValueKind {
  if (row.format === FREE_TEXT && choosesKind(row)) return "text";
  return formatKind(row) ?? "text";
}

/** The format a field takes when it starts holding `kind`: the first date preset, the engine's version format, or none. */
export function kindFormat(kind: ValueKind): string {
  return kind === "date" ? DATE_FORMATS[0] : kind === "version" ? DEFAULT_VERSION_FORMAT : "";
}

/**
 * The format and default of `row` once it holds `kind` (SPEC §6.1, `format`): its
 * [`kindFormat`], and a date default, which would show as ISO text, dropped when the row
 * is no date.
 */
export function kindChange(row: FieldRow, kind: ValueKind): Pick<FieldRow, "format" | "defaultKind"> {
  if (valueKind(row) === kind) return { format: row.format, defaultKind: row.defaultKind };
  const format = kindFormat(kind);
  const dated = row.defaultKind === "conversion" || row.defaultKind === "file";
  return { format, defaultKind: kind !== "date" && dated ? "none" : row.defaultKind };
}

/** The French letters of a custom date format and their LDML letters (SPEC §6.1), longest first. */
export const DATE_LETTERS: [french: string, ldml: string][] = [
  ["JJJJ", "EEEE"],
  ["AAAA", "yyyy"],
  ["MMMM", "MMMM"],
  ["MMM", "MMM"],
  ["JJ", "dd"],
  ["MM", "MM"],
  ["AA", "yy"],
  ["J", "d"],
];

/** `format` with each letter group of `from` replaced by its `to`; other characters are copied. */
function translateLetters(format: string, pairs: [string, string][]): string {
  let out = "";
  let rest = format;
  while (rest) {
    const pair = pairs.find(([from]) => rest.startsWith(from));
    out += pair ? pair[1] : rest[0];
    rest = rest.slice(pair ? pair[0].length : 1);
  }
  return out;
}

/** A date format typed with French letters (`JJ/MM/AAAA`) in LDML letters (`dd/MM/yyyy`). */
export function toLdml(french: string): string {
  return translateLetters(french, DATE_LETTERS);
}

/** A date format in LDML letters (`EEEE d MMMM yyyy`) with French letters (`JJJJ J MMMM AAAA`). */
export function fromLdml(ldml: string): string {
  const pairs = DATE_LETTERS.map(([french, letters]) => [letters, french] as [string, string]);
  return translateLetters(ldml, pairs.toSorted((a, b) => b[0].length - a[0].length));
}

/**
 * The variant options the editor switches on or off: `math` writes formulas as Word
 * equations (MTH-01), `mermaid` draws diagrams as pictures (MER-01). Both are on by default.
 */
export const SWITCHES = ["math", "mermaid"] as const;

/** One of `SWITCHES`. */
export type Switchable = (typeof SWITCHES)[number];

/** Whether `option` is on for a variant: the default when the option is absent. */
export const isOn = (options: VariantOptions, option: Switchable) => options[option] !== false;

/** Turns `option` on or off for a variant; on removes the option, the default. */
export function setOn(variant: Variant, option: Switchable, on: boolean) {
  if (on) delete variant.options[option];
  else variant.options[option] = false;
}
