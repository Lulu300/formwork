// The types of the profile editor, and what it computes without its state: the family as
// saved or previewed, and a row as its installed field.

import type { ProfileFamily, ProfileField } from "#lib/api/profile.ts";
import type { Warning } from "#lib/api/results.ts";
import type { MessageKey } from "#lib/i18n/index.ts";
import { type FieldRow, rekeyedAliases, renamedAliases, toField, toRows } from "#lib/profiles/rows.ts";
import { keptLinks } from "#lib/profiles/targets.ts";
import { clearedTexts, pruned } from "./theme";

/** The template file of a profile not installed yet. */
export interface NewTemplate {
  file: string;
  /** What inspecting it found, e.g. TPL-15. */
  warnings: Warning[];
}

/** What a new profile starts from: a Word template (or the blank one), or a built-in theme. */
export type Start = "word" | "theme";

/** Why saving did not happen: a command error, or rows that cannot become fields. */
export type SaveFailure = { message: string } | { key: MessageKey; params: Record<string, string> };

/** A deep copy: `$state.snapshot` already copies plain data, so no second clone. */
export const clone = <T>(value: T): T => $state.snapshot(value) as T;

/** The fields of `rows`, by trimmed key; with the same key the last row wins. */
const fieldsOf = (rows: FieldRow[]) => Object.fromEntries(rows.map((row) => [row.key.trim(), toField(row)]));

/** A profile family with no variant yet: the start of a new profile. */
export function emptyFamily(): ProfileFamily {
  return { id: "", name: "", default_lang: "", variants: {} };
}

/**
 * The family as saved from the editor: each variant with the fields of its `rows`, blank
 * texts left out. Rows with the same key: the last wins.
 */
export function editedFamily(
  saved: ProfileFamily,
  draft: ProfileFamily,
  rowsByLang: Record<string, FieldRow[]>,
): ProfileFamily {
  const family = clone(draft);
  for (const key of ["organization", "kind", "output_name"] as const) {
    const value = family[key]?.trim();
    if (value) family[key] = value;
    else delete family[key];
  }
  for (const [lang, rows] of Object.entries(rowsByLang)) {
    const variant = family.variants[lang];
    if (!variant) continue;
    variant.fields = fieldsOf(rows);
    const aliases = renamedAliases(rekeyedAliases(variant.option_aliases ?? {}, rows), rows);
    if (Object.keys(aliases).length > 0) variant.option_aliases = aliases;
    else delete variant.option_aliases;
    // A link whose property field was disabled or retargeted no longer applies.
    const kept = keptLinks(variant.linked_properties ?? [], rows);
    if (kept.length > 0) variant.linked_properties = kept;
    else delete variant.linked_properties;
  }
  if (family.theme) family.theme = pruned(family.theme);
  clearedTexts(saved, family);
  return family;
}

/**
 * What the theme preview of `lang` renders from: the family data, the theme and the
 * variant `lang` alone with the fields of its `rows`. Other languages and the Word part
 * are left out, so editing them changes nothing here and the preview is not rendered
 * again. `null` without a theme or without that variant.
 */
export function themeFamily(
  saved: ProfileFamily,
  draft: ProfileFamily,
  lang: string,
  rows: FieldRow[],
): ProfileFamily | null {
  const { theme, variants, ...rest } = draft;
  const variant = variants[lang];
  if (!theme || !variant) return null;
  const family: ProfileFamily = {
    ...clone(rest),
    default_lang: lang,
    theme: pruned(clone(theme)),
    variants: { [lang]: { ...clone(variant), fields: fieldsOf(rows) } },
  };
  clearedTexts(saved, family);
  return family;
}

/**
 * `row` as the installed `field` it was matched to: its place, format, options and default, with its key, label and
 * state.
 */
export function matchedRow(row: FieldRow, field: ProfileField): FieldRow {
  const [installed] = toRows({ [row.origKey ?? row.key]: field });
  return installed ? { ...installed, uid: row.uid, key: row.key, label: row.label, state: row.state } : row;
}
