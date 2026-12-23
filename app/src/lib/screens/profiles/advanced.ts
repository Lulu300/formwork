// What the Advanced tab edits: the tool options with no other home (HDG-04, HDG-05, FMT-06,
// FMT-07, COD-11, BRK-01, TPL-16, PRF-09), the template's version table (TPL-07) and the
// style names of the roles (SPEC §7). Every setting is unset until the user sets it, and
// "back to the default" removes the key, so an untouched profile saves byte for byte.

import type {
  FirstH1,
  HistoryColumn,
  ProfileFamily,
  ProfilePdfEngine,
  StyleRole,
  ThematicBreak,
  Variant,
  VariantOptions,
  VersionTable,
} from "#lib/api/profile.ts";
import type { StyleKind, TemplateStyle } from "#lib/api/templates.ts";

/** The options of the Advanced tab, in the order they show. */
export const ADVANCED_OPTIONS = [
  "first_h1",
  "strip_heading_numbers",
  "date_format",
  "code_theme",
  "thematic_break",
  "styles_from_samples",
  "author_separator",
  "pdf_engine",
] as const satisfies readonly (keyof VariantOptions)[];

/** One of `ADVANCED_OPTIONS`. */
export type AdvancedOption = (typeof ADVANCED_OPTIONS)[number];

/** The color themes shipped with the engine (`syntect`'s defaults); another name falls back with COD-11. */
export const CODE_THEMES = [
  "InspiredGitHub",
  "base16-ocean.light",
  "base16-ocean.dark",
  "base16-eighties.dark",
  "base16-mocha.dark",
  "Solarized (light)",
  "Solarized (dark)",
];

/** The values of the profile's `pdf_engine`; a value written by hand outside this list is kept as it is. */
export const PDF_ENGINES: ProfilePdfEngine[] = ["auto", "word", "libreoffice"];

/** The values of `first_h1`, `thematic_break` and the history columns, in the order they show. */
export const FIRST_H1S: FirstH1[] = ["title", "heading", "keep"];
export const THEMATIC_BREAKS: ThematicBreak[] = ["rule", "hidden"];
export const HISTORY_COLUMNS: HistoryColumn[] = ["version", "date", "author", "changes"];

/**
 * Sets an option of a variant, or unsets it when `value` is `undefined` or an empty text:
 * the key goes, so the default applies and nothing is written. A text of spaces is unset
 * too, except for the author separator, where a single space is a value (FMT-06).
 */
export function setOption<K extends AdvancedOption>(variant: Variant, key: K, value: VariantOptions[K] | undefined): void {
  const blank = typeof value === "string" && (key === "author_separator" ? value === "" : value.trim() === "");
  if (value === undefined || blank) delete variant.options[key];
  else variant.options[key] = value;
}

/** A style role with the name Formwork gives it when the profile names none (SPEC §7). */
export interface RoleRow {
  role: StyleRole;
  /** The name of the style in the default template. */
  fallback: string;
  /** What the style formats: the template styles the role can take are of this kind. */
  kind: StyleKind;
}

/** The style roles, in the order SPEC §7 lists them. */
export const STYLE_ROLES: RoleRow[] = [
  { role: "heading1", fallback: "Heading 1", kind: "paragraph" },
  { role: "heading2", fallback: "Heading 2", kind: "paragraph" },
  { role: "heading3", fallback: "Heading 3", kind: "paragraph" },
  { role: "heading4", fallback: "Heading 4", kind: "paragraph" },
  { role: "heading5", fallback: "Heading 5", kind: "paragraph" },
  { role: "heading6", fallback: "Heading 6", kind: "paragraph" },
  { role: "body", fallback: "Normal", kind: "paragraph" },
  { role: "code_char", fallback: "Code Char", kind: "character" },
  { role: "code_block", fallback: "Code Block", kind: "paragraph" },
  { role: "list_bullet", fallback: "List Bullet", kind: "paragraph" },
  { role: "list_number", fallback: "List Number", kind: "paragraph" },
  { role: "quote", fallback: "Quote", kind: "paragraph" },
  { role: "callout_note", fallback: "Callout Note", kind: "paragraph" },
  { role: "callout_tip", fallback: "Callout Tip", kind: "paragraph" },
  { role: "callout_important", fallback: "Callout Important", kind: "paragraph" },
  { role: "callout_warning", fallback: "Callout Warning", kind: "paragraph" },
  { role: "callout_caution", fallback: "Callout Caution", kind: "paragraph" },
  { role: "table", fallback: "Table Grid", kind: "table" },
  { role: "table_text", fallback: "Normal", kind: "paragraph" },
  { role: "hyperlink", fallback: "Hyperlink", kind: "character" },
  { role: "footnote_text", fallback: "Footnote Text", kind: "paragraph" },
  { role: "horizontal_rule", fallback: "Horizontal Rule", kind: "paragraph" },
];

/** The names of the template styles a role can take: those of its kind, each once, in template order. */
export function styleNames(styles: TemplateStyle[], kind: StyleKind): string[] {
  return [...new Set(styles.filter((style) => style.kind === kind).map((style) => style.name))];
}

/** Names the style of a role, or unsets it (an empty name); `styles` goes once it holds nothing. */
export function setStyle(variant: Variant, role: StyleRole, name: string): void {
  const styles = { ...variant.styles };
  const trimmed = name.trim();
  if (trimmed) styles[role] = trimmed;
  else delete styles[role];
  if (Object.keys(styles).length > 0) variant.styles = styles;
  else delete variant.styles;
}

/** Sets a setting of the version table; a date format left empty is unset. */
export function setTable(variant: Variant, change: Partial<Omit<VersionTable, "header">>): void {
  if (!variant.version_table) return;
  const table = { ...variant.version_table, ...change };
  if (!table.date_format?.trim()) delete table.date_format;
  variant.version_table = table;
}

/**
 * Shows `key` in column `index`. A key another column already shows trades places with
 * it, since each history key has one column (TPL-07).
 */
export function setColumn(variant: Variant, index: number, key: HistoryColumn): void {
  const table = variant.version_table;
  if (!table) return;
  const columns = [...table.columns];
  const other = columns.indexOf(key);
  if (other >= 0) columns[other] = columns[index];
  columns[index] = key;
  setTable(variant, { columns });
}

/** The settings of a variant the Advanced tab edits, as one comparable value. */
const settings = (variant: Variant) =>
  JSON.stringify([ADVANCED_OPTIONS.map((key) => variant.options[key] ?? null), variant.version_table ?? null, variant.styles ?? {}]);

/** A line of the summary of unsaved changes: the Advanced settings of a variant differ. */
export type AdvancedChange = { kind: "advanced"; lang: string };

/** The variants, both in `saved` and `edited`, whose Advanced settings differ. */
export function advancedChanges(saved: ProfileFamily, edited: ProfileFamily): AdvancedChange[] {
  return Object.entries(edited.variants).flatMap(([lang, after]) => {
    const before = saved.variants[lang];
    return before && settings(before) !== settings(after) ? [{ kind: "advanced" as const, lang }] : [];
  });
}
