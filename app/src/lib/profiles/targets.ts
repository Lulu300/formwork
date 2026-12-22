// The places a field targets, and the standard properties and their links to the places
// that show them (TPL-12, TPL-40).

import type { ProfileField } from "../api/profile";
import type { LinkBlock, PlaceKind, PropertyLink } from "../api/templates";
import type { MessageKey } from "../i18n";
import { type FieldRow, newRow, uniqueKey } from "./rows";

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
export function placeTargetKind(kind: PlaceKind): TargetKind {
  const kinds: Record<PlaceKind, TargetKind> = {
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
  const field: ProfileField = { target: `prop:${usual.name}` };
  // Under another key the field still shows the property's name, not `title-2`.
  if (key !== reads) Object.assign(field, { source: reads, label: labelOf(usual.key) });
  return newRow(key, field);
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
function linkReason(name: string, block: LinkBlock, rows: FieldRow[]): LinkReason {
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
  state: PropertyLink | undefined,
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
