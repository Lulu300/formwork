// Profiles tab logic that does not touch the UI: the list's grouping and filters, the rows
// of the Fields tab and their conversion to and from profile fields, date format letters,
// the summary of unsaved changes, and the import choices.

import type * as api from "./api";
import { fileName } from "./convert";
import type { MessageKey } from "./i18n";

// The list

/** What the profile list is grouped by. */
export type GroupBy = "organization" | "kind";

/** A group of the profile list; `name` is `null` for the profiles without one. */
export interface ProfileGroup {
  name: string | null;
  profiles: api.ProfileFamily[];
}

/** What narrows the profile list. */
export interface ProfileFilter {
  /** Matched against the name, organization and kind, ignoring case and accents. */
  search: string;
  /** A language the profile must have; empty for any. */
  lang: string;
}

/** What names a profile in a list: its name, organization and kind. */
type ProfileLabels = Pick<api.ProfileFamily, "name" | "organization" | "kind">;

/** A profile's full name: `Acme — Rapport technique`, or the name alone without an organization. */
export function profileTitle(profile: ProfileLabels): string {
  return profile.organization ? `${profile.organization} — ${profile.name}` : profile.name;
}

/**
 * The line under a profile's name: its organization, its kind and the `extra` texts that
 * are not empty, separated by ` · `; empty when there is none.
 */
export function profileDetails(profile: Omit<ProfileLabels, "name">, ...extra: (string | null | undefined)[]): string {
  return [profile.organization, profile.kind, ...extra].filter(Boolean).join(" · ");
}

/** `text` in lower case without accents, to compare what users type. */
export function folded(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .trim();
}

/** The profiles that `filter` keeps, in their order. */
export function filterProfiles(
  profiles: api.ProfileFamily[],
  filter: ProfileFilter,
): api.ProfileFamily[] {
  const words = folded(filter.search).split(/\s+/).filter(Boolean);
  return profiles.filter((profile) => {
    if (filter.lang && !(filter.lang in profile.variants)) return false;
    const text = folded([profile.name, profile.organization, profile.kind].join(" "));
    return words.every((word) => text.includes(word));
  });
}

/** The value `by` of a profile, `null` when it has none. */
function groupValue(profile: api.ProfileFamily, by: GroupBy): string | null {
  const value = profile[by]?.trim();
  return value ? value : null;
}

/**
 * The profiles grouped by organization or kind, groups in alphabetical order with the
 * profiles without one last, and each group's profiles by name. Values that differ only
 * by case or accents form one group, named as its first profile writes it.
 */
export function groupProfiles(profiles: api.ProfileFamily[], by: GroupBy): ProfileGroup[] {
  const groups = new Map<string, ProfileGroup>();
  for (const profile of profiles) {
    const name = groupValue(profile, by);
    const key = name === null ? "" : folded(name);
    const group = groups.get(key) ?? { name, profiles: [] };
    group.profiles.push(profile);
    groups.set(key, group);
  }
  const byName = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: "base" });
  return [...groups.values()]
    .map((group) => ({ ...group, profiles: group.profiles.toSorted((a, b) => byName(a.name, b.name)) }))
    .toSorted((a, b) => (a.name === null ? 1 : b.name === null ? -1 : byName(a.name, b.name)));
}

/** Each language of the profiles with how many profiles have it, most used first. */
export function languageCounts(profiles: api.ProfileFamily[]): { lang: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const profile of profiles) {
    for (const lang of Object.keys(profile.variants)) counts.set(lang, (counts.get(lang) ?? 0) + 1);
  }
  return [...counts]
    .map(([lang, count]) => ({ lang, count }))
    .toSorted((a, b) => b.count - a.count || a.lang.localeCompare(b.lang));
}

/** The organizations or kinds already used, once each, in alphabetical order: what input suggests (D4). */
export function usedValues(profiles: api.ProfileFamily[], by: GroupBy): string[] {
  return groupProfiles(profiles, by)
    .map((group) => group.name)
    .filter((name): name is string => name !== null);
}

/** The languages a profile can be added, with month and day names in Formwork (D9). */
export const LANGUAGES = ["fr", "en", "de", "es", "it", "nl", "pt"];

/** `lang`, or empty for `und`, the code of a document whose language is not known. */
export function knownLanguage(lang: string): string {
  return lang === "und" ? "" : lang;
}

/**
 * The name of a language, e.g. `Deutsch` for `de`: in itself and capitalized for a list of
 * languages, or as a sentence of the language `within` writes it (`allemand` in French).
 * The code when unknown.
 */
export function languageName(lang: string, within?: string): string {
  // `und`, a template that states no language, has no name: Intl calls it "Root".
  if (lang === "und") return lang.toUpperCase();
  try {
    const name = new Intl.DisplayNames([within ?? lang], { type: "language" }).of(lang);
    if (name && name !== lang) {
      return within ? name : name.charAt(0).toLocaleUpperCase(lang) + name.slice(1);
    }
  } catch {
    // Not a language tag: shown as it is.
  }
  return lang.toUpperCase();
}

// The Fields tab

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
  join: api.Join;
  /**
   * The Markdown key the field reads when it is not its own (`source`, SPEC §6.1): `null`
   * reads its own key; an empty text is a key still to type, which saving refuses.
   */
  source: string | null;
  /** The field as loaded, for what changed since: its options and format. */
  base: api.ProfileField;
}

let nextUid = 0;

/** A row for `field` under `key`; `added` rows have no loaded key. */
function row(key: string, field: api.ProfileField, added: boolean): FieldRow {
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
export function toRows(fields: Record<string, api.ProfileField>): FieldRow[] {
  return Object.entries(fields).map(([key, field]) => row(key, field, false));
}

/** A row for a field the user adds: optional (README, 08-12) or a suggestion taken as it is. */
export function newRow(key: string, field: api.ProfileField): FieldRow {
  return row(key, { ...field, required: false, disabled: false }, true);
}

/** A copy of a row for another variant: the same field, as a row of its own. */
export function copyRow(source: FieldRow): FieldRow {
  nextUid += 1;
  return { ...structuredClone(source), uid: nextUid };
}

/** The field a row stands for. Empty texts leave the part unset, and so does a `source` equal to the key. */
export function toField(row: FieldRow): api.ProfileField {
  const field: api.ProfileField = {};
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
): { fields: Record<string, api.ProfileField> } | RowsError {
  const fields: Record<string, api.ProfileField> = {};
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
export function splitPlaces(row: Pick<FieldRow, "key" | "target">, places: api.ProfilePlace[]): api.ProfilePlace[] {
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
export function splitRow(row: FieldRow, places: api.ProfilePlace[], taken: string[], name: string): FieldRow[] {
  const target = (place: api.ProfilePlace) => `${row.target.trim()}#${place.occurrence}`;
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
  aliases: api.OptionAliases,
  key: string,
  from: string[],
  to: string[],
): api.OptionAliases {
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
export function renamedAliases(aliases: api.OptionAliases, rows: FieldRow[]): api.OptionAliases {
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
export function rekeyedAliases(aliases: api.OptionAliases, rows: FieldRow[]): api.OptionAliases {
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
export function isDropDown(row: Pick<FieldRow, "target">, places: api.ProfilePlace[]): boolean {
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
export function associateRow(row: FieldRow, field: api.ProfileField): { row: FieldRow; options: OptionsMapping } {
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

/** The kind of place a target names, by its prefix. */
export type TargetKind = "cc" | "prop" | "text" | "choice";

/** The kinds of place, in the order the editor offers them. */
export const TARGET_KINDS: TargetKind[] = ["cc", "prop", "text", "choice"];

/** The kind of a target, `null` when it has no known prefix. */
export function targetKind(target: string): TargetKind | null {
  const prefix = target.trim().split(":", 1)[0];
  return (TARGET_KINDS as string[]).includes(prefix) ? (prefix as TargetKind) : null;
}

/** Why the profile reader refuses a target: no known kind, an empty name, or a bad `#n`. */
export type TargetError = "place.errorKind" | "place.errorEmpty" | "place.errorOccurrence";

/**
 * Why `target` is no target the profile reader takes (`Target::from_str` in
 * formwork-core), `null` when it is one: `<kind>:<name>` with a known kind and a name, and
 * for `text:` an optional occurrence `#n` from 1 after a non-empty placeholder.
 */
export function targetError(target: string): TargetError | null {
  const colon = target.indexOf(":");
  if (colon < 0) return "place.errorKind";
  const value = target.slice(colon + 1);
  if (value === "") return "place.errorEmpty";
  if (!(TARGET_KINDS as string[]).includes(target.slice(0, colon))) return "place.errorKind";
  if (target.slice(0, colon) !== "text" || !value.includes("#")) return null;
  const hash = value.lastIndexOf("#");
  const occurrence = value.slice(hash + 1);
  if (!/^\+?\d+$/.test(occurrence) || Number(occurrence) < 1) return "place.errorOccurrence";
  return hash === 0 ? "place.errorEmpty" : null;
}

/** The kind of target that writes to a place of this kind. */
export function placeTargetKind(kind: api.PlaceKind): TargetKind {
  const kinds: Record<api.PlaceKind, TargetKind> = {
    control: "cc",
    property: "prop",
    choice: "choice",
    placeholder: "text",
    text: "text",
  };
  return kinds[kind];
}

/** What a target names, without its prefix and occurrence: `text:JJ/MM/AAAA#1` → `JJ/MM/AAAA`. */
export function targetName(target: string): string {
  const name = target.includes(":") ? target.slice(target.indexOf(":") + 1) : target;
  return targetKind(target) === "text" ? name.replace(/#\d+$/, "") : name;
}

/**
 * The standard document properties a new profile gets a field for (SPEC §6.1, "Property
 * fields"), in that order: the property, the field's key, and the front matter key it reads
 * when not its own.
 */
const PROPERTY_FIELDS: { name: string; key: string; source?: string }[] = [
  { name: "Title", key: "title" },
  { name: "Subject", key: "subject", source: "subtitle" },
  { name: "Author", key: "author" },
  { name: "Keywords", key: "keywords" },
  { name: "Description", key: "description" },
  { name: "Category", key: "category" },
  { name: "Status", key: "status" },
  { name: "Company", key: "company" },
  { name: "Manager", key: "manager" },
  { name: "Abstract", key: "abstract" },
  { name: "PublishDate", key: "publish-date" },
  { name: "CompanyAddress", key: "company-address" },
  { name: "CompanyPhone", key: "company-phone" },
  { name: "CompanyFax", key: "company-fax" },
  { name: "CompanyEmail", key: "company-email" },
];

/** Other names of two standard properties (SPEC §6.1). */
const PROPERTY_ALIASES: Record<string, string> = { creator: "Author", comments: "Description" };

/** The properties every conversion writes from the document (TPL-12), with or without a field. */
const ALWAYS_WRITTEN = ["Title", "Subject", "Author"];

/**
 * The name a standard property goes by (`creator` → `Author`, `title` → `Title`), `null`
 * for a custom property: the standard ones are the only ones a field can be linked to (TPL-40).
 */
function standardName(name: string): string | null {
  const lower = name.toLowerCase();
  return PROPERTY_ALIASES[lower] ?? PROPERTY_FIELDS.find((p) => p.name.toLowerCase() === lower)?.name ?? null;
}

/** `a` and `b` name the same property: `Author` and `creator`, `Mood` and `mood`. */
export function sameProperty(a: string, b: string): boolean {
  return (standardName(a) ?? a.toLowerCase()) === (standardName(b) ?? b.toLowerCase());
}

/** The standard property a row writes to (`prop:Title` → `Title`), `null` for any other row. */
export function standardProperty(row: Pick<FieldRow, "target">): string | null {
  if (targetKind(row.target) !== "prop") return null;
  const name = targetName(row.target);
  return standardName(name) ? name : null;
}

/** The rows that write the standard property `name`, under any of its names. */
function rowsOf(name: string, rows: FieldRow[]): FieldRow[] {
  return rows.filter((row) => {
    const written = standardProperty(row);
    return written !== null && sameProperty(written, name);
  });
}

/**
 * The properties the Fields tab lists with their link (TPL-40): those every conversion
 * writes (TPL-12), those a field writes and those the variant links, standard ones in
 * their usual order, then the custom ones it links.
 */
export function listedProperties(rows: FieldRow[], linked: string[]): string[] {
  const named = [...rows.map(standardProperty), ...linked].filter((name): name is string => name !== null);
  const standard = new Set([...ALWAYS_WRITTEN, ...named.map(standardName)]);
  const custom = linked.filter((name) => standardName(name) === null);
  return [...PROPERTY_FIELDS.map((p) => p.name).filter((name) => standard.has(name)), ...custom];
}

/**
 * A new optional field that writes the standard property `name`, as a new profile gets it
 * (SPEC §6.1): under its usual key, or `key-2` reading that key and labelled as the usual
 * key is (`labelOf`) when `taken` holds it.
 */
export function propertyRow(name: string, taken: string[], labelOf: (key: string) => string): FieldRow {
  const usual = PROPERTY_FIELDS.find((p) => p.name === standardName(name))!;
  const reads = usual.source ?? usual.key;
  const key = uniqueKey(usual.key, taken);
  const field: api.ProfileField = { target: `prop:${usual.name}` };
  // Under another key the field still shows the property's name, not `title-2`.
  if (key !== reads) Object.assign(field, { source: reads, label: labelOf(usual.key) });
  return newRow(key, field);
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
export function multipleSwitch(row: FieldRow, places: api.ProfilePlace[]): { disabled: boolean; hint: MessageKey } {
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

/** What the Fields tab says about a property that cannot be linked, and what to do about it. */
interface LinkReason {
  key: MessageKey;
  params: Record<string, string>;
  /** The fix is to add the field that writes the property (`propertyRow`). */
  add: boolean;
}

/**
 * Why the property `name` cannot be linked, in plain words (TPL-40), from the engine's
 * `block`: no field writes it (or its field is disabled), no Word input box shows its
 * value, or the one that does cannot follow it; or it is a custom property.
 */
function linkReason(name: string, block: api.LinkBlock, rows: FieldRow[]): LinkReason {
  switch (block.reason) {
    case "custom":
      return { key: "fields.linkCustom", params: { name }, add: false };
    case "no_field": {
      const disabled = rowsOf(name, rows).length > 0;
      return { key: disabled ? "fields.linkDisabled" : "fields.linkNoField", params: { name }, add: !disabled };
    }
    case "no_control":
      return { key: "fields.linkNoControl", params: { name, key: block.key }, add: false };
    case "control":
      return { key: "fields.linkControl", params: { name, control: block.control }, add: false };
  }
}

/** How the Fields tab shows the link switch of a property. */
export interface LinkSwitch {
  checked: boolean;
  disabled: boolean;
  /** Why it cannot be linked and what to do; `null` when it can, or until the engine answers. */
  reason: LinkReason | null;
}

/**
 * The link switch of the property `name` (TPL-40): on only when the variant links it and
 * the engine can make the link, which a key saved in `linked` alone does not show;
 * enabled only when the link can be made, else off with the reason. `state` is the
 * engine's answer, `undefined` until it comes.
 */
export function linkSwitch(
  name: string,
  state: api.PropertyLink | undefined,
  linked: string[],
  rows: FieldRow[],
): LinkSwitch {
  if (!state) return { checked: false, disabled: true, reason: null };
  if (state.blocked) return { checked: false, disabled: true, reason: linkReason(name, state.blocked, rows) };
  return { checked: linked.some((other) => sameProperty(other, name)), disabled: false, reason: null };
}

/** The names of `linked` that an enabled standard property row still writes to, in their order. */
export function keptLinks(linked: string[], rows: FieldRow[]): string[] {
  const enabled = rows.filter((row) => row.state !== "disabled");
  return linked.filter((name) => rowsOf(name, enabled).length > 0);
}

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

/** How many fields a variant has, and how many of them are disabled. */
export function fieldCounts(fields: Record<string, api.ProfileField>): { all: number; disabled: number } {
  const all = Object.values(fields);
  return { all: all.length, disabled: all.filter((field) => field.disabled).length };
}

// Date format letters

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
const SWITCHES = ["math", "mermaid"] as const;

/** One of `SWITCHES`. */
export type Switchable = (typeof SWITCHES)[number];

/** Whether `option` is on for a variant: the default when the option is absent. */
export const isOn = (options: api.VariantOptions, option: Switchable) => options[option] !== false;

/** Turns `option` on or off for a variant; on removes the option, the default. */
export function setOn(variant: api.Variant, option: Switchable, on: boolean) {
  if (on) delete variant.options[option];
  else variant.options[option] = false;
}

// Unsaved changes

/** What changed in a field. */
export type FieldPart = "label" | "source" | "place" | "state" | "format" | "default" | "options" | "aliases";

/** One line of the summary of unsaved changes (08-08). */
export type Change =
  | { kind: "name" | "organization" | "kind" | "outputName" | "defaultLang" }
  | { kind: "field"; name: string; lang: string | null; parts: FieldPart[] }
  | { kind: "fieldAdded" | "fieldRemoved"; name: string; lang: string | null }
  | { kind: "typography" | "proofing" | "links" | "order" | Switchable; lang: string };

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const text = (value: string | undefined) => value?.trim() ?? "";
/** The values a field offers and whether it holds several, as one comparable value. */
const valuesOf = (field: api.ProfileField) => [
  field.options ?? [],
  field.multiple === true,
  field.multiple === true && field.join === "comma",
];

/** The parts of the field `key` that differ between `a` and `b`. */
function fieldParts(key: string, a: api.ProfileField, b: api.ProfileField): FieldPart[] {
  const parts: [FieldPart, boolean][] = [
    ["label", text(a.label) !== text(b.label)],
    ["source", (text(a.source) || key) !== (text(b.source) || key)],
    ["place", text(a.target) !== text(b.target)],
    ["state", !!a.required !== !!b.required || !!a.disabled !== !!b.disabled],
    ["format", text(a.format) !== text(b.format)],
    ["default", !same(a.default, b.default)],
    ["options", !same(valuesOf(a), valuesOf(b))],
  ];
  return parts.filter(([, changed]) => changed).map(([part]) => part);
}

/** What differs between the fields of two states of a variant, but their order; `lang` names it when the profile has several. */
function fieldChanges(before: api.Variant, after: api.Variant, lang: string | null): Change[] {
  const out: Change[] = [];
  const name = (key: string, field: api.ProfileField) => text(field.label) || key;
  for (const [key, field] of Object.entries(after.fields)) {
    const old = before.fields[key];
    if (!old) {
      out.push({ kind: "fieldAdded", name: name(key, field), lang });
      continue;
    }
    const parts = fieldParts(key, old, field);
    if (!same(before.option_aliases?.[key], after.option_aliases?.[key])) parts.push("aliases");
    if (parts.length > 0) out.push({ kind: "field", name: name(key, field), lang, parts });
  }
  for (const [key, field] of Object.entries(before.fields)) {
    if (!(key in after.fields)) out.push({ kind: "fieldRemoved", name: name(key, field), lang });
  }
  return out;
}

/** What differs between two states of the variant `lang` besides its fields: their order, typography and options. */
function variantChanges(before: api.Variant, after: api.Variant, lang: string): Change[] {
  const out: Change[] = [];
  // The order of the fields kept, which the conversion form and the starter follow.
  const kept = (from: string[], within: Record<string, api.ProfileField>) => from.filter((key) => key in within);
  if (!same(kept(Object.keys(before.fields), after.fields), kept(Object.keys(after.fields), before.fields))) {
    out.push({ kind: "order", lang });
  }
  if (!same(before.typography ?? {}, after.typography ?? {})) out.push({ kind: "typography", lang });
  for (const option of SWITCHES) {
    if (isOn(before.options, option) !== isOn(after.options, option)) out.push({ kind: option, lang });
  }
  if (!!before.align_proofing !== !!after.align_proofing) out.push({ kind: "proofing", lang });
  if (!same(before.linked_properties ?? [], after.linked_properties ?? [])) out.push({ kind: "links", lang });
  return out;
}

/**
 * What differs between the profile as saved and as edited, for the summary shown before
 * leaving the editor. Fields are named by label, else key; with several languages each
 * field change names its variant. Only the variants both have are compared.
 */
export function changes(saved: api.ProfileFamily, edited: api.ProfileFamily): Change[] {
  const out: Change[] = [];
  if (text(saved.name) !== text(edited.name)) out.push({ kind: "name" });
  if (text(saved.organization) !== text(edited.organization)) out.push({ kind: "organization" });
  if (text(saved.kind) !== text(edited.kind)) out.push({ kind: "kind" });
  const cleaning = (family: api.ProfileFamily) =>
    Object.values(family.variants).map((variant) => variant.options.clean_file_names !== false);
  if (text(saved.output_name) !== text(edited.output_name) || !same(cleaning(saved), cleaning(edited))) {
    out.push({ kind: "outputName" });
  }
  if (saved.default_lang !== edited.default_lang) out.push({ kind: "defaultLang" });
  const several = Object.keys(edited.variants).length > 1;
  for (const [lang, after] of Object.entries(edited.variants)) {
    const before = saved.variants[lang];
    if (before) out.push(...fieldChanges(before, after, several ? lang : null), ...variantChanges(before, after, lang));
  }
  return out;
}

/** Whether the fields of a variant differ between `before` and `after`: one added, removed or changed. */
function fieldsChanged(before: Record<string, api.ProfileField>, after: Record<string, api.ProfileField>): boolean {
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  return [...keys].some((key) => !before[key] || !after[key] || fieldParts(key, before[key], after[key]).length > 0);
}

/** Whether a variant is marked (TPL-28): it keeps the user's original, or a field targets a mark. */
function isMarked(variant: api.Variant): boolean {
  return variant.original !== undefined || Object.values(variant.fields).some((field) => field.target?.startsWith("cc:formwork:"));
}

/**
 * The languages whose Word template a save of `edited` over `saved` marks again, as the
 * save does for a marked variant whose fields changed (TPL-29): the template changes, so
 * its preview goes out of date although its pages look the same.
 */
export function remarkedLanguages(saved: api.ProfileFamily, edited: api.ProfileFamily): string[] {
  return Object.entries(edited.variants)
    .filter(([lang, after]) => {
      const before = saved.variants[lang];
      return before?.template !== undefined && isMarked(after) && fieldsChanged(before.fields, after.fields);
    })
    .map(([lang]) => lang);
}

// Import

/**
 * The choice for each installed profile of a bundle: the user's, else "keep both", which
 * loses nothing (08-06). New profiles need none.
 */
export function importChoices(
  entries: api.BundleEntry[],
  picked: Record<string, api.ImportChoice>,
): Record<string, api.ImportChoice> {
  const choices: Record<string, api.ImportChoice> = {};
  for (const entry of entries) {
    if (entry.status === "installed") choices[entry.id] = picked[entry.id] ?? "keep_both";
  }
  return choices;
}

/** How many profiles of a bundle the choices import: all but the skipped ones. */
export function importCount(entries: api.BundleEntry[], choices: Record<string, api.ImportChoice>): number {
  return entries.filter((entry) => choices[entry.id] !== "skip").length;
}

// Files

/** The file name without its extension: the text a profile id and name are proposed from. */
export function fileStem(path: string): string {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

/** The extensions of the files that can be a template. */
export const TEMPLATE_EXTENSIONS = ["docx", "dotx"];

/** The extensions of profile files: one profile, or a bundle of several (D13). */
export const PROFILE_EXTENSIONS = ["formwork-profile", "formwork-profiles"];

/** The keys a file name pattern uses, in order: `{title}-V{version}` → `title`, `version`. */
export function patternKeys(pattern: string): string[] {
  return [...pattern.matchAll(/\{([^{}]+)\}/g)].map((match) => match[1]);
}

/**
 * A failed preview render (D11): the engine's message, its technical detail apart, and
 * whether it made a failed preview again and failed the same way.
 */
export interface RenderFailure {
  status: "failed";
  message: string;
  detail?: string;
  again?: boolean;
}

/**
 * The failure of a render with the engine's `message` and `detail`. When the render made
 * the failed preview `before` again, `again` says whether it failed the same way, so the
 * failure window can say that retrying will not help.
 */
export function renderFailure(message: string, detail: string | undefined, before?: RenderFailure): RenderFailure {
  const again = before !== undefined && before.message === message && before.detail === detail;
  return { status: "failed", message, detail, again };
}
