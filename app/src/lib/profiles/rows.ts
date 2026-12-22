// The rows of the Fields tab: their conversion to and from profile fields, their sources,
// splits and option aliases.

import type { Join, OptionAliases, ProfileField } from "../api/profile";
import type { ProfilePlace } from "../api/templates";
import type { MessageKey } from "../i18n";
import { formatKind, FREE_TEXT } from "./formats";
import { targetError, targetKind } from "./targets";

/** The state of a field. */
export type FieldState = "required" | "optional" | "disabled";

/** Where a field default comes from (D8): none, a fixed text, or a date found at conversion. */
export type DefaultKind = "none" | "fixed" | "conversion" | "file";

/** One row of the Fields tab: what the user edits of a field. */
export interface FieldRow {
  /** Identifies the row while its key changes. */
  uid: number;
  /** The key the field had when loaded; `null` for a field added since. */
  origKey: string | null;
  key: string;
  /** Empty: the form shows the usual name of the key. */
  label: string;
  /** Empty only for a disabled field. */
  target: string;
  state: FieldState;
  format: string;
  defaultKind: DefaultKind;
  /** The fixed default text. */
  defaultValue: string;
  /** The values the field offers: the boxes of a `choice:` target, the items of a drop-down list, or a list for any place. */
  options: string[];
  /** The field holds several values (TPL-41). */
  multiple: boolean;
  /** How the values of a `multiple` field show in a text place. */
  join: Join;
  /**
   * The Markdown key the field reads when it is not its own (`source`, SPEC §6.1): `null`
   * reads its own key; an empty text is a key still to type, which saving refuses.
   */
  source: string | null;
  /** The field as loaded, for what changed since: its options and format. */
  base: ProfileField;
}

let nextUid = 0;

/** A row for `field` under `key`; `added` rows have no loaded key. */
function row(key: string, field: ProfileField, added: boolean): FieldRow {
  const fallback = field.default;
  nextUid += 1;
  return {
    uid: nextUid,
    origKey: added ? null : key,
    key,
    label: field.label ?? "",
    target: field.target ?? "",
    state: field.disabled ? "disabled" : field.required ? "required" : "optional",
    format: field.format === "" ? FREE_TEXT : (field.format ?? ""),
    defaultKind:
      fallback === undefined ? "none" : typeof fallback === "string" ? "fixed" : fallback.date,
    defaultValue: typeof fallback === "string" ? fallback : "",
    options: field.options ?? [],
    multiple: field.multiple === true,
    join: field.join ?? "line",
    source: field.source ?? null,
    base: field,
  };
}

/** The rows of a variant's fields, in field order. */
export function toRows(fields: Record<string, ProfileField>): FieldRow[] {
  return Object.entries(fields).map(([key, field]) => row(key, field, false));
}

/** A row for a field the user adds: optional (README, 08-12) or a suggestion taken as it is. */
export function newRow(key: string, field: ProfileField): FieldRow {
  return row(key, { ...field, required: false, disabled: false }, true);
}

/** A copy of a row for another variant: the same field, as a row of its own. */
export function copyRow(source: FieldRow): FieldRow {
  nextUid += 1;
  return { ...structuredClone(source), uid: nextUid };
}

/** The field a row stands for. Empty texts leave the part unset, and so does a `source` equal to the key. */
export function toField(row: FieldRow): ProfileField {
  const field: ProfileField = {};
  const source = row.source?.trim();
  if (source && source !== row.key.trim()) field.source = source;
  if (row.label.trim()) field.label = row.label.trim();
  if (row.target.trim()) field.target = row.target.trim();
  if (row.state === "required") field.required = true;
  if (row.state === "disabled") field.disabled = true;
  if (row.format === FREE_TEXT) field.format = "";
  else if (row.format.trim()) field.format = row.format.trim();
  if (row.defaultKind === "fixed" && row.defaultValue.trim()) field.default = row.defaultValue.trim();
  if ((row.defaultKind === "conversion" || row.defaultKind === "file") && row.format !== FREE_TEXT) {
    field.default = { date: row.defaultKind };
  }
  if (row.options.length > 0) field.options = row.options;
  if (row.multiple) {
    field.multiple = true;
    if (row.join !== "line") field.join = row.join;
  }
  return field;
}

/** Why rows cannot become profile fields: a message of the UI and its values. */
export interface RowsError {
  key: MessageKey;
  params: Record<string, string>;
}

/**
 * The fields of the rows, in row order. A key must be filled in and unique, since the
 * engine reads fields by key, and a field that is not disabled needs a place, unless
 * `needsPlace` is off: a language with the theme only has no template to place it in.
 */
export function toFields(
  rows: FieldRow[],
  needsPlace = true,
): { fields: Record<string, ProfileField> } | RowsError {
  const fields: Record<string, ProfileField> = {};
  for (const row of rows) {
    const key = row.key.trim();
    if (key === "") return { key: "fields.errorEmptyKey", params: {} };
    if (Object.hasOwn(fields, key)) return { key: "fields.errorDuplicateKey", params: { key } };
    if (row.source !== null && !row.source.trim()) return { key: "fields.errorEmptySource", params: { key } };
    const target = row.target.trim();
    if (needsPlace && row.state !== "disabled" && !target) {
      return { key: "fields.errorNoPlace", params: { key } };
    }
    if (target && targetError(target)) return { key: "fields.errorBadTarget", params: { key, target } };
    fields[key] = toField(row);
  }
  const cycle = sourceCycle(rows);
  if (cycle) return { key: "fields.errorSourceCycle", params: { keys: cycle.join(" → ") } };
  return { fields };
}

/**
 * The first loop of fields that read each other's key (`a` reads `b`, `b` reads `a`), as
 * the keys met from its first field back to it; `null` when none does. A field that reads
 * its own key, or a key no field has, ends a chain.
 */
export function sourceCycle(rows: Pick<FieldRow, "key" | "source">[]): string[] | null {
  const reads = new Map<string, string>();
  for (const row of rows) {
    const key = row.key.trim();
    const source = row.source?.trim();
    if (source && source !== key) reads.set(key, source);
  }
  for (const start of reads.keys()) {
    const met = [start];
    for (let next = reads.get(start); next !== undefined; next = reads.get(next)) {
      if (next === start) return [...met, start];
      if (met.includes(next)) break;
      met.push(next);
    }
  }
  return null;
}

/** A Markdown key a field can read instead of its own: one another field reads, with the names of the fields that read it. */
export interface SourceChoice {
  key: string;
  names: string[];
}

/**
 * The keys `row` can read from the other `rows` of its variant (SPEC §6.1, `source`): the
 * key each other field reads, once, named by those fields (`nameOf`), its own key left out.
 */
export function sourceChoices(row: FieldRow, rows: FieldRow[], nameOf: (row: FieldRow) => string): SourceChoice[] {
  const own = row.key.trim();
  const choices = new Map<string, string[]>();
  for (const other of rows) {
    const key = fieldSource(other);
    if (other.uid === row.uid || !key || key === own) continue;
    choices.set(key, [...(choices.get(key) ?? []), nameOf(other)]);
  }
  return [...choices].map(([key, names]) => ({ key, names }));
}

/** `base`, or `base-2`, `base-3`… when `taken` has it: the key rule of SPEC §10. */
export function uniqueKey(base: string, taken: string[]): string {
  if (!taken.includes(base)) return base;
  let n = 2;
  while (taken.includes(`${base}-${n}`)) n += 1;
  return `${base}-${n}`;
}

/**
 * The places a field writes to when it can be split into one field per place: a `text:`
 * target without an occurrence reaching several places of the same text, or a mark
 * `cc:formwork:<key>` on several controls, in document order. Empty for any other field,
 * such as a check box group or a control of another tool.
 */
export function splitPlaces(row: Pick<FieldRow, "key" | "target">, places: ProfilePlace[]): ProfilePlace[] {
  const target = row.target.trim();
  const splittable = targetKind(target) === "text" || target.startsWith("cc:formwork:");
  if (!splittable || /#\d+$/.test(target)) return [];
  const reached = places.filter((place) => place.used_by.includes(row.key));
  return reached.length > 1 ? reached.toSorted((a, b) => a.occurrence - b.occurrence) : [];
}

/**
 * The rows that replace `row` once split over its `places` ([`splitPlaces`]): the first
 * place keeps the field, now at its own occurrence, and each other place gets a copy with
 * a key `<key>-2`, `<key>-3`… not in `taken` and the label `name 2`, `name 3`… with the
 * same number, `name` being what the field shows. Format, options, state and default stay.
 */
export function splitRow(row: FieldRow, places: ProfilePlace[], taken: string[], name: string): FieldRow[] {
  const target = (place: ProfilePlace) => `${row.target.trim()}#${place.occurrence}`;
  const [first, ...others] = places;
  if (!first) return [row];
  const used = [...taken, row.key];
  let n = 1;
  const copies = others.map((place) => {
    // The next number whose key is free: the label carries it too.
    do n += 1;
    while (used.includes(`${row.key}-${n}`));
    const key = `${row.key}-${n}`;
    used.push(key);
    return { ...copyRow(row), origKey: null, key, label: `${name} ${n}`, target: target(place) };
  });
  return [{ ...row, target: target(first) }, ...copies];
}

/**
 * `aliases` where the options `from` of the field `key` name the options `to` at the
 * same position, and its aliases of `from` name `to` (TPL-22), as the engine records them
 * for a matched check box group. A label that is one of the options `to` needs no alias:
 * the option wins. Lists of different lengths change nothing.
 */
export function aliasOptions(
  aliases: OptionAliases,
  key: string,
  from: string[],
  to: string[],
): OptionAliases {
  if (from.length !== to.length) return aliases;
  const entry = Object.fromEntries(
    Object.entries(aliases[key] ?? {}).map(([alias, option]) => {
      const at = from.indexOf(option);
      return [alias, at < 0 ? option : to[at]];
    }),
  );
  from.forEach((option, at) => (entry[option] = to[at] ?? option));
  const kept = Object.entries(entry).filter(([alias]) => !to.includes(alias));
  const { [key]: _old, ...others } = aliases;
  return kept.length > 0 ? { ...others, [key]: Object.fromEntries(kept) } : others;
}

/**
 * The option aliases once the options of `rows` are edited: an option renamed in place
 * (same count, other texts) keeps its old text as an alias of the new one, so the Markdown
 * and the other languages that name it still reach it (TPL-22).
 */
export function renamedAliases(aliases: OptionAliases, rows: FieldRow[]): OptionAliases {
  return rows.reduce((kept, row) => {
    const from = row.base.options ?? [];
    const renamed = from.length === row.options.length && from.some((option) => !row.options.includes(option));
    return renamed ? aliasOptions(kept, row.key.trim(), from, row.options) : kept;
  }, aliases);
}

/** The key a row's option aliases are stored under until saved: the key it was loaded with. */
export function aliasKey(row: Pick<FieldRow, "key" | "origKey">): string {
  return row.origKey ?? row.key.trim();
}

/** `aliases` with those of each renamed row (`aliasKey`) under its new key, as saved. */
export function rekeyedAliases(aliases: OptionAliases, rows: FieldRow[]): OptionAliases {
  const renamed = rows.filter((row) => row.origKey !== null && row.origKey !== row.key.trim());
  const kept = { ...aliases };
  for (const row of renamed) delete kept[row.origKey!];
  for (const row of renamed) {
    const own = aliases[row.origKey!];
    if (own) kept[row.key.trim()] = { ...kept[row.key.trim()], ...own };
  }
  return kept;
}

/** The option aliases of a field as the editor shows them (TPL-22). */
export interface FieldAliases {
  /** The aliases of each option of the row, in option order. */
  byOption: string[][];
  /** The aliases that name no option of the row any more. */
  strays: string[];
}

/**
 * The aliases of the row's options, from `aliases` (alias → option) of its key: an option
 * renamed in place takes the aliases of its old text, as saving will write them
 * ([`renamedAliases`]).
 */
export function fieldAliases(aliases: Record<string, string> | undefined, row: FieldRow): FieldAliases {
  const from = row.base.options ?? [];
  const renamed = from.length === row.options.length && from.some((option) => !row.options.includes(option));
  const byOption = row.options.map((): string[] => []);
  const strays: string[] = [];
  for (const [alias, named] of Object.entries(aliases ?? {})) {
    const old = renamed && !row.options.includes(named) ? from.indexOf(named) : -1;
    const at = old >= 0 ? old : row.options.indexOf(named);
    if (at >= 0) byOption[at].push(alias);
    else strays.push(alias);
  }
  return { byOption, strays };
}

/** Why `alias` cannot be added to the row: one of its options (which wins), or an alias already. */
export function aliasError(
  aliases: Record<string, string> | undefined,
  row: Pick<FieldRow, "options">,
  alias: string,
): MessageKey | null {
  const same = (other: string) => other.trim().toLowerCase() === alias.trim().toLowerCase();
  if (row.options.some(same)) return "fields.aliasIsOption";
  return Object.keys(aliases ?? {}).some(same) ? "fields.aliasTaken" : null;
}

/**
 * A Word drop-down list holds the field, which then cannot hold several values (TPL-41):
 * another tool's control that is one in the template. A `cc:formwork:` mark is left out:
 * Formwork makes it a drop-down list only for a field with one value (TPL-28).
 */
export function isDropDown(row: Pick<FieldRow, "target">, places: ProfilePlace[]): boolean {
  if (targetKind(row.target) !== "cc" || row.target.startsWith("cc:formwork:")) return false;
  return places.some((place) => place.target === row.target && place.drop_down === true);
}

/** How a check box field took the options of its new place: by position, or not, since the counts differ. */
export type OptionsMapping = "mapped" | "differ" | null;

/**
 * `row` moved to the place of the suggested `field` ("Associer à…", TPL-22), as a match by
 * position moves it: enabled again with its key, label and default, the place, a date
 * format of the place, and for a check box group its options. Options map by position,
 * the default with them, when both lists are as long (`mapped`); else the row takes the
 * new options and keeps its default (`differ`).
 */
export function associateRow(row: FieldRow, field: ProfileField): { row: FieldRow; options: OptionsMapping } {
  const state: FieldState = row.state !== "disabled" ? row.state : row.base.required ? "required" : "optional";
  const moved: FieldRow = { ...row, target: field.target ?? "", state };
  // A date shown as free text (an empty format) stays so.
  if (field.format && formatKind(row) !== "version" && row.base.format !== "") moved.format = field.format;
  const options = field.options ?? [];
  if (options.length === 0 || targetKind(moved.target) !== "choice") return { row: moved, options: null };
  moved.options = options;
  if (row.options.length !== options.length) return { row: moved, options: row.options.length > 0 ? "differ" : null };
  const at = row.defaultKind === "fixed" ? row.options.indexOf(row.defaultValue) : -1;
  if (at >= 0) moved.defaultValue = options[at] ?? row.defaultValue;
  return { row: moved, options: "mapped" };
}

/** The Markdown key read by the field, after the editor trims the key on save. */
export function fieldSource(row: Pick<FieldRow, "key" | "source">): string {
  return row.source?.trim() || row.key.trim();
}

/** How the key stores several values, matching front_matter::holds_several (TPL-41). */
function valueShape(key: string): "single" | "lines" | "list" {
  if (["date", "version", "lang", "profile", "toc", "history", "formwork"].includes(key)) return "single";
  return ["title", "subtitle", "status"].includes(key) ? "lines" : "list";
}

/**
 * Whether "Several values" can be turned on for `row`, whose template has `places`. An
 * incompatible setting stays editable until the user turns it off (TPL-41).
 */
export function multipleSwitch(row: FieldRow, places: ProfilePlace[]): { disabled: boolean; hint: MessageKey } {
  if (valueShape(fieldSource(row)) === "single") return { disabled: !row.multiple, hint: "fields.multipleReserved" };
  if (isDropDown(row, places)) return { disabled: !row.multiple, hint: "fields.multipleDropdown" };
  return { disabled: false, hint: "fields.multipleHint" };
}

/** Keep plain names readable and quote text that could change meaning in a YAML flow list. */
function yamlText(text: string): string {
  const plain = /^\p{L}[\p{L}\p{N} ._-]*$/u.test(text) && !/^(true|false|null)$/i.test(text);
  return plain && text === text.trim() ? text : JSON.stringify(text);
}

/** Show the Markdown key and a sample in the form it reads, even for an incompatible profile. */
export function yamlExample(row: FieldRow, name: string, today: string): string {
  const key = fieldSource(row);
  if (key === "toc") return `toc: ${row.options[0] === "false" ? "false" : "true"}`;
  if (key === "history") return "history: []";
  if (key === "formwork") return "formwork: {}";

  const kind = formatKind(row);
  const fallback = key === "lang" ? "fr-FR" : key === "profile" ? "acme-report" : name;
  const date = kind === "date" && row.format !== FREE_TEXT;
  const sample = date ? today : kind === "version" ? "1.2" : (row.options[0] ?? fallback);
  const shape = row.multiple ? valueShape(key) : "single";
  if (shape === "lines") return `${key}: ${JSON.stringify(sample + "\n…")}`;
  const value = date ? sample : yamlText(sample);
  return `${yamlText(key)}: ${shape === "list" ? `[${value}, …]` : value}`;
}

/** How many fields a variant has, and how many of them are disabled. */
export function fieldCounts(fields: Record<string, ProfileField>): { all: number; disabled: number } {
  const all = Object.values(fields);
  return { all: all.length, disabled: all.filter((field) => field.disabled).length };
}
