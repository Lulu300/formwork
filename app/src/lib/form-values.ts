// The values of the conversion form: which fields it shows, how they are prefilled and kept
// through reloads and variant switches, and which are sent.

import type { FormField } from "./api/documents";
import type { ProfileField } from "./api/profile";

/**
 * The fields that only copy another one (WP-184, TPL-40): several fields reading one
 * Markdown key (`source`, else their own key) have one that is typed, and the others show
 * its value. The typed one is the field named like the key, else the first that is not a
 * document property, else the first. Returns each copy's key mapped to the key of the field
 * it copies.
 */
export function copiesOf(
  fields: FormField[],
  profileFields: Record<string, ProfileField> | undefined,
): Record<string, string> {
  const isProperty = (field: FormField) => profileFields?.[field.key]?.target?.startsWith("prop:") ?? false;
  const reads = (field: FormField) => profileFields?.[field.key]?.source ?? field.key;
  const groups = new Map<string, FormField[]>();
  for (const field of fields) groups.set(reads(field), [...(groups.get(reads(field)) ?? []), field]);
  const copies: Record<string, string> = {};
  for (const [read, group] of groups) {
    const typed =
      group.find((field) => field.key === read) ?? group.find((field) => !isProperty(field)) ?? group[0];
    for (const field of group) if (field !== typed) copies[field.key] = typed.key;
  }
  return copies;
}

/**
 * The fields the form shows in its main part and in its "Document properties" group (4.10).
 * The group takes the fields whose place is a document property, the ones that copy another
 * field included (they show its value, read-only); the title and subtitle stay in the main part.
 */
export function splitProperties(
  fields: FormField[],
  profileFields: Record<string, ProfileField> | undefined,
  main: string[] = ["title", "subtitle"],
): { main: FormField[]; properties: FormField[] } {
  const isProperty = (field: FormField) => profileFields?.[field.key]?.target?.startsWith("prop:") ?? false;
  return {
    main: fields.filter((field) => main.includes(field.key) || !isProperty(field)),
    properties: fields.filter((field) => !main.includes(field.key) && isProperty(field)),
  };
}

/** The keys of the required fields that have neither a value nor a profile default. */
export function missingFields(fields: FormField[], values: Record<string, string>): string[] {
  return fields
    .filter((field) => field.required && !field.default && !values[field.key]?.trim())
    .map((field) => field.key);
}

/** The lines of a value of several values, one per line; empty lines are left out. */
export function valueLines(value: string): string[] {
  return value.split(/\r?\n/).filter((line) => line.trim() !== "");
}

/**
 * What the form shows for a field the user did not touch: the document value, else the
 * profile default. A date default is its ISO day.
 */
export function shownValue(field: FormField): string {
  return field.value?.trim() ? field.value : (field.default ?? "");
}

/** Whether `value` is the profile default standing in for a value the document lacks. */
export function isDefaultShown(field: FormField, value: string | undefined): boolean {
  return !!field.default && !field.value?.trim() && value === field.default;
}

/**
 * The form values to show for `fields`: what the user typed for the same key, else the
 * document value, else the profile default. A choice keeps only its own options: an option
 * of another variant gives way to the document value, which ops gives in this variant's options.
 */
export function prefill(
  fields: FormField[],
  typed: Record<string, string> = {},
): Record<string, string> {
  const kept = (field: FormField, value: string | undefined): value is string =>
    !!value?.trim() &&
    (field.options.length === 0 || valueLines(value).every((line) => field.options.includes(line)));
  return Object.fromEntries(
    fields.map((field) => [field.key, kept(field, typed[field.key]) ? typed[field.key] : shownValue(field)]),
  );
}

/**
 * The values once the form changed, e.g. to another variant: the new fields are
 * prefilled, and the values of the fields it lacks stay for a switch back. A value that is
 * the default of the `before` form, unedited, gives way to the new form's default.
 */
export function switchValues(
  fields: FormField[],
  values: Record<string, string>,
  before: FormField[] = [],
): Record<string, string> {
  const defaults = new Map(before.map((field) => [field.key, field]));
  const typed = Object.fromEntries(
    Object.entries(values).filter(([key, value]) => {
      const old = defaults.get(key);
      return !old || !isDefaultShown(old, value);
    }),
  );
  return { ...values, ...prefill(fields, typed) };
}

/**
 * The values once the document changed on disk: a field the user typed in keeps its value,
 * one left as the document showed it takes the document's new value, and the values of
 * fields the form lacks stay for a switch back.
 */
export function reloadValues(
  before: FormField[],
  after: FormField[],
  values: Record<string, string>,
): Record<string, string> {
  const shown = new Map(before.map((field) => [field.key, shownValue(field)]));
  const typed = Object.fromEntries(
    Object.entries(values).filter(([key, value]) => !shown.has(key) || shown.get(key) !== value),
  );
  return { ...values, ...prefill(after, typed) };
}

/**
 * The values once a form is loaded: with the `previous` fields, the document changed on
 * disk (`reloadValues`); without, the profile or variant changed (`switchValues`, given the
 * fields `shown` before).
 */
export function loadedValues(
  previous: FormField[] | null,
  loaded: FormField[],
  values: Record<string, string>,
  shown: FormField[] = [],
): Record<string, string> {
  return previous ? reloadValues(previous, loaded, values) : switchValues(loaded, values, shown);
}

/**
 * The values a conversion sends: those of the form's fields that differ from what the form
 * showed for the document. Left as shown, the title the heading gives, the version the cover
 * shows, a choice shown in this variant's language and a profile default are not sent, so the
 * write-back leaves the front matter as written (HDG-05, FMT-10, TPL-22). A default the user
 * emptied is not sent either: the engine falls back to it.
 */
export function formValues(fields: FormField[], values: Record<string, string>): Record<string, string> {
  return Object.fromEntries(
    fields
      .filter((field) => {
        const value = values[field.key] ?? "";
        return value !== shownValue(field) && !(value === "" && !field.value);
      })
      .map((field) => [field.key, values[field.key] ?? ""]),
  );
}

/** How many fields are filled: with a value, typed or from the document, or with a profile default. */
export function filledCount(fields: FormField[], values: Record<string, string>): number {
  return fields.filter((field) => values[field.key]?.trim() || field.default).length;
}
