// The summary of unsaved changes of a profile (08-08).

import type { ProfileFamily, ProfileField, Variant } from "../api/profile";
import { isOn, type Switchable, SWITCHES } from "./formats";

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
const valuesOf = (field: ProfileField) => [
  field.options ?? [],
  field.multiple === true,
  field.multiple === true && field.join === "comma",
];

/** The parts of the field `key` that differ between `a` and `b`. */
function fieldParts(key: string, a: ProfileField, b: ProfileField): FieldPart[] {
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
function fieldChanges(before: Variant, after: Variant, lang: string | null): Change[] {
  const out: Change[] = [];
  const name = (key: string, field: ProfileField) => text(field.label) || key;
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
function variantChanges(before: Variant, after: Variant, lang: string): Change[] {
  const out: Change[] = [];
  // The order of the fields kept, which the conversion form and the starter follow.
  const kept = (from: string[], within: Record<string, ProfileField>) => from.filter((key) => key in within);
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
export function changes(saved: ProfileFamily, edited: ProfileFamily): Change[] {
  const out: Change[] = [];
  if (text(saved.name) !== text(edited.name)) out.push({ kind: "name" });
  if (text(saved.organization) !== text(edited.organization)) out.push({ kind: "organization" });
  if (text(saved.kind) !== text(edited.kind)) out.push({ kind: "kind" });
  const cleaning = (family: ProfileFamily) =>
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
function fieldsChanged(before: Record<string, ProfileField>, after: Record<string, ProfileField>): boolean {
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  return [...keys].some((key) => !before[key] || !after[key] || fieldParts(key, before[key], after[key]).length > 0);
}

/** Whether a variant is marked (TPL-28): it keeps the user's original, or a field targets a mark. */
function isMarked(variant: Variant): boolean {
  return variant.original !== undefined || Object.values(variant.fields).some((field) => field.target?.startsWith("cc:formwork:"));
}

/**
 * The languages whose Word template a save of `edited` over `saved` marks again, as the
 * save does for a marked variant whose fields changed (TPL-29): the template changes, so
 * its preview goes out of date although its pages look the same.
 */
export function remarkedLanguages(saved: ProfileFamily, edited: ProfileFamily): string[] {
  return Object.entries(edited.variants)
    .filter(([lang, after]) => {
      const before = saved.variants[lang];
      return before?.template !== undefined && isMarked(after) && fieldsChanged(before.fields, after.fields);
    })
    .map(([lang]) => lang);
}
