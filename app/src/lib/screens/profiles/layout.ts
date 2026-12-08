// The logic of the Layout tab of the editor, apart from the UI: the rows it shows for a
// variant's `layout` and `page_numbers` records and the records they give back, the chips
// that say what the template already does, the choices that change nothing, and the cover
// warnings.

import type * as api from "$lib/api";
import type { Language, MessageKey } from "$lib/i18n";
import type { Change } from "$lib/profiles";
import type { ThemeChange } from "./theme";

/** A translation function, as `t` of the UI. */
type Translate = (key: MessageKey, params?: Record<string, string | number>) => string;

/** The three choices of a rule: leave the template as it is, turn it on, turn it off. */
export type Choice = "template" | "on" | "off";

/** The heading levels a page-break rule names. */
export const HEADING_LEVELS = [1, 2, 3, 4, 5, 6];

/** The depths a TOC can have. */
export const TOC_LEVELS = [1, 2, 3, 4, 5, 6, 7, 8, 9];

/** The rows of the Layout tab, as the user sets them. */
export interface LayoutRows {
  /** `false`: no rule applies, the table width included, as in Formwork 3.0. */
  enabled: boolean;
  tableWidth: api.TableWidth;
  splitRows: Choice;
  pageBreaks: Choice;
  /** The levels that start a new page while `pageBreaks` is `on`, in order. */
  levels: number[];
  /** Whether the block after the headings of `afterLevels` starts a new page (LAY-12). */
  breaksAfter: boolean;
  /** The levels after which the next block starts a new page, while `breaksAfter`. */
  afterLevels: number[];
  keepWithNext: Choice;
  widowControl: Choice;
  /** `null`: the template's depth. */
  tocLevels: number | null;
}

/** The choice an optional on/off rule stands for. */
const choiceOf = (value: boolean | undefined): Choice =>
  value === undefined ? "template" : value ? "on" : "off";

/** The value a choice writes; `undefined` leaves the rule unset. */
const valueOf = (choice: Choice): boolean | undefined =>
  choice === "template" ? undefined : choice === "on";

/** The rows of a `layout` record; unset rules show "as the template", tables fit their content. */
export function toRows(layout: api.Layout | undefined): LayoutRows {
  const breaks = layout?.headings?.page_break_before;
  const after = layout?.headings?.page_break_after ?? [];
  return {
    enabled: layout?.enabled !== false,
    tableWidth: layout?.tables?.width ?? "content",
    splitRows: choiceOf(layout?.tables?.split_rows),
    pageBreaks: breaks === undefined ? "template" : breaks.length > 0 ? "on" : "off",
    levels: breaks ?? [],
    breaksAfter: after.length > 0,
    afterLevels: after,
    keepWithNext: choiceOf(layout?.headings?.keep_with_next),
    widowControl: choiceOf(layout?.widow_control),
    tocLevels: layout?.toc_levels ?? null,
  };
}

/**
 * The `layout` record of the rows, `undefined` when it sets nothing, so a variant without
 * one stays without one. "Fit to content" is the default, so it is left out. Rules turned
 * off keep their values, for when they are turned on again.
 */
export function toLayout(rows: LayoutRows): api.Layout | undefined {
  const layout: api.Layout = {};
  if (!rows.enabled) layout.enabled = false;
  const tables: NonNullable<api.Layout["tables"]> = {};
  if (rows.tableWidth === "page") tables.width = "page";
  const split = valueOf(rows.splitRows);
  if (split !== undefined) tables.split_rows = split;
  if (Object.keys(tables).length > 0) layout.tables = tables;
  const headings: NonNullable<api.Layout["headings"]> = {};
  if (rows.pageBreaks === "on") headings.page_break_before = [...new Set(rows.levels)].toSorted((a, b) => a - b);
  if (rows.pageBreaks === "off") headings.page_break_before = [];
  if (rows.breaksAfter) headings.page_break_after = [...new Set(rows.afterLevels)].toSorted((a, b) => a - b);
  const keep = valueOf(rows.keepWithNext);
  if (keep !== undefined) headings.keep_with_next = keep;
  if (Object.keys(headings).length > 0) layout.headings = headings;
  const widows = valueOf(rows.widowControl);
  if (widows !== undefined) layout.widow_control = widows;
  if (rows.tocLevels !== null) layout.toc_levels = rows.tocLevels;
  return Object.keys(layout).length > 0 ? layout : undefined;
}

/**
 * The levels "Yes" starts with: those the template already breaks before, else level 1,
 * the usual wish (a chapter per page).
 */
export function prefilledLevels(report: api.LayoutReport | null): number[] {
  const levels = HEADING_LEVELS.filter((level) => report?.page_break_before[level - 1]?.state === "on");
  return levels.length > 0 ? levels : [1];
}

/** The rows of the page numbers group, as the user sets them; `null`: as the template. */
export interface PageNumberRows {
  enabled: Choice;
  format: api.PageNumberFormat | null;
  position: api.PageNumberPosition | null;
}

/** The rows of a `page_numbers` record; unset settings show "as the template". */
export function toPageRows(numbers: api.PageNumbers | undefined): PageNumberRows {
  return {
    enabled: choiceOf(numbers?.enabled),
    format: numbers?.format ?? null,
    position: numbers?.position ?? null,
  };
}

/** The `page_numbers` record of the rows, `undefined` when it sets nothing. */
export function toPageNumbers(rows: PageNumberRows): api.PageNumbers | undefined {
  const numbers: api.PageNumbers = {};
  const enabled = valueOf(rows.enabled);
  if (enabled !== undefined) numbers.enabled = enabled;
  if (rows.format !== null) numbers.format = rows.format;
  if (rows.position !== null) numbers.position = rows.position;
  return Object.keys(numbers).length > 0 ? numbers : undefined;
}

/** The formats of a page number, in order. */
export const PAGE_FORMATS: api.PageNumberFormat[] = ["number", "of_total", "page_of_total"];

/** The positions of a page number, in order. */
export const PAGE_POSITIONS: api.PageNumberPosition[] = ["left", "center", "right"];

/**
 * A page number of `format` as it reads, page 3 of 12, in the variant language `lang`:
 * `page_of_total` is French in a French variant, English otherwise, as the conversion
 * writes it.
 */
export function formatSample(format: api.PageNumberFormat, lang: string): string {
  switch (format) {
    case "number":
      return "3";
    case "of_total":
      return "3 / 12";
    case "page_of_total":
      return /^fr(?:[-_]|$)/i.test(lang) ? "Page 3 sur 12" : "Page 3 of 12";
  }
}

const POSITION_TEXTS: Record<api.PageNumberPosition, MessageKey> = {
  left: "layout.positionLeft",
  center: "layout.positionCenter",
  right: "layout.positionRight",
};

/** The label of a position. */
export const positionText = (position: api.PageNumberPosition, t: Translate) => t(POSITION_TEXTS[position]);

/**
 * The chips of the page numbers group: what the template shows, its format and its
 * position. A template without a number says so once, on the first row.
 */
export function pageNumberChips(
  report: api.LayoutReport,
  lang: Language,
  t: Translate,
): { enabled: Chip; format: Chip | null; position: Chip | null } {
  const number = report.page_numbers;
  if (!number) return { enabled: { text: t("layout.pageNone"), on: false }, format: null, position: null };
  const value = (text: string) => ({ text: t("layout.templateValue", { value: text }), on: true });
  const position = positionText(number.position, t);
  return {
    enabled: value(t(number.part === "footer" ? "layout.pageInFooter" : "layout.pageInHeader")),
    format: value(number.format === "custom" ? t("layout.pageCustomText", { text: number.text }) : number.text),
    // Mid-sentence, the position reads in lower case: "Modèle : à droite".
    position: value(position.charAt(0).toLocaleLowerCase(lang) + position.slice(1)),
  };
}

/** A setting of the page numbers group whose choice may equal what the template does. */
export type PageRow = "enabled" | "format" | "position";

/**
 * Whether a page numbers setting changes nothing: "Yes" while the template shows a number,
 * "No" while it shows none, a format or a position it already has, and a format or a
 * position while "As the template" keeps a template without a number. Never while the
 * rules are turned off, nor for a number that shares its line, which the conversion leaves
 * alone anyway (its own warning says so).
 */
export function pageNoEffect(row: PageRow, rows: PageNumberRows, enabled: boolean, report: api.LayoutReport | null) {
  if (!report || !enabled) return false;
  const number = report.page_numbers;
  switch (row) {
    case "enabled":
      return (rows.enabled === "on" && number !== null) || (rows.enabled === "off" && number === null);
    case "format":
      if (number === null) return rows.enabled === "template" && rows.format !== null;
      return rows.format === number.format;
    case "position":
      if (number === null) return rows.enabled === "template" && rows.position !== null;
      return rows.position === number.position;
  }
}

/** Whether the page numbers group says that its settings cannot change the template's number. */
export const pageShared = (report: api.LayoutReport | null) => report?.page_numbers?.alone === false;

/** Whether the page break after the TOC is on: the default when the option is absent. */
export const breaksAfterToc = (options: api.VariantOptions) => options.page_break_after_toc !== false;

/** Whether the layout rows, the page numbers or the page break after the TOC differ between two variants. */
function layoutChanged(before: api.Variant, after: api.Variant): boolean {
  const record = (variant: api.Variant) =>
    JSON.stringify([toLayout(toRows(variant.layout)) ?? {}, toPageNumbers(toPageRows(variant.page_numbers)) ?? {}]);
  return record(before) !== record(after) || breaksAfterToc(before.options) !== breaksAfterToc(after.options);
}

/** One line of the summary of unsaved changes: one of `changes`, a variant's layout, or a bake into its template. */
export type EditorChange = Change | ThemeChange | { kind: "layout" | "bake"; lang: string };

/**
 * The variants whose layout differs between the profile as saved and as edited, for the
 * summary shown before leaving the editor. Only the variants both have are compared.
 */
export function layoutChanges(saved: api.ProfileFamily, edited: api.ProfileFamily): EditorChange[] {
  return Object.entries(edited.variants).flatMap(([lang, after]) => {
    const before = saved.variants[lang];
    return before && layoutChanged(before, after) ? [{ kind: "layout" as const, lang }] : [];
  });
}

// What the template does

/**
 * Word's built-in style names as its interface shows them, by stored name in lower case.
 * A name not listed shows as stored.
 */
const WORD_NAMES: Record<string, Record<Language, string>> = {
  normal: { en: "Normal", fr: "Normal" },
  title: { en: "Title", fr: "Titre" },
  subtitle: { en: "Subtitle", fr: "Sous-titre" },
  caption: { en: "Caption", fr: "Légende" },
  quote: { en: "Quote", fr: "Citation" },
  "toc heading": { en: "TOC Heading", fr: "En-tête de table des matières" },
};

/**
 * A style name as Word shows it in the UI language, e.g. `heading 1` → `Titre 1` in
 * French; the stored name when Word gives it no other.
 */
export function styleName(stored: string, lang: Language): string {
  const name = stored.trim().toLowerCase();
  const level = /^(heading|toc) ([1-9])$/.exec(name);
  if (level) {
    const [, kind, n] = level;
    const words = kind === "heading" ? { en: "Heading", fr: "Titre" } : { en: "TOC", fr: "TM" };
    return `${words[lang]} ${n}`;
  }
  return WORD_NAMES[name]?.[lang] ?? stored;
}

/** Where a template sets a rule, as a short text: `style Titre 1`, `styles Titre 1, Titre 2`, … */
function sourcesText(sources: api.RuleSource[], lang: Language, t: Translate): string {
  const styles = sources.flatMap((source) => (source.kind === "style" ? [styleName(source.name, lang)] : []));
  const parts: string[] = [];
  if (styles.length > 0) {
    parts.push(t(styles.length === 1 ? "layout.sourceStyle" : "layout.sourceStyles", { names: styles.join(", ") }));
  }
  const others: Record<Exclude<api.RuleSource["kind"], "style">, MessageKey> = {
    doc_defaults: "layout.sourceDefaults",
    sample_table: "layout.sourceTables",
    toc_field: "layout.sourceToc",
    page_break: "layout.sourcePageBreak",
  };
  for (const source of sources) {
    if (source.kind === "style") continue;
    const text = t(others[source.kind]);
    if (!parts.includes(text)) parts.push(text);
  }
  return parts.join(", ");
}

/** A chip of the Layout tab: what the template does for a rule. */
export interface Chip {
  text: string;
  /** The template does it: shown in the accent colour. */
  on: boolean;
}

/** `text`, then ` · ` and where the template says it when it does. */
function chip(text: string, report: api.RuleReport, lang: Language, t: Translate): Chip {
  const where = sourcesText(report.sources, lang, t);
  return { text: where ? `${text} · ${where}` : text, on: report.state === "on" };
}

const STATE_TEXTS: Record<api.TemplateState, MessageKey> = {
  on: "layout.templateOn",
  off: "layout.templateOff",
  mixed: "layout.templateMixed",
  unset: "layout.templateUnset",
};

/** The chip of a style or settings rule: keep with next, widow control. */
export function ruleChip(report: api.RuleReport, lang: Language, t: Translate): Chip {
  return chip(t(STATE_TEXTS[report.state]), report, lang, t);
}

/**
 * The chip of the heading page breaks: the levels the template breaks before and their
 * styles, else whether it turns them off.
 */
export function pageBreakChip(report: api.LayoutReport, lang: Language, t: Translate): Chip {
  const levels = report.page_break_before;
  const on = levels.filter((level) => level.state === "on");
  if (on.length > 0) {
    return chip(t("layout.templateOn"), { state: "on", sources: on.flatMap((level) => level.sources) }, lang, t);
  }
  const off = levels.filter((level) => level.state === "off");
  if (off.length > 0) {
    return chip(t("layout.templateOff"), { state: "off", sources: off.flatMap((level) => level.sources) }, lang, t);
  }
  return { text: t("layout.templateUnset"), on: false };
}

/**
 * The chip of a table rule. The template's sample tables never reach the tables Formwork
 * writes, so it only tells what they do, as a hint.
 */
export function tableChip(rule: "width" | "split", report: api.LayoutReport, t: Translate): Chip {
  // Without sample tables, no table rule can say anything: both rows say so alike.
  if (report.table_width.state === "unset") return { text: t("layout.tablesNone"), on: false };
  const keys: Record<"width" | "split", Record<api.TemplateState, MessageKey>> = {
    width: {
      on: "layout.tablesContent",
      off: "layout.tablesPage",
      mixed: "layout.tablesMixed",
      unset: "layout.tablesNone",
    },
    split: {
      on: "layout.rowsSplit",
      off: "layout.rowsKept",
      mixed: "layout.tablesMixed",
      unset: "layout.templateUnset",
    },
  };
  const state = rule === "width" ? report.table_width.state : report.split_rows.state;
  return { text: t(keys[rule][state]), on: false };
}

/** The chip of the TOC depth: the levels the template's TOC lists, or that it has none. */
export function tocChip(report: api.LayoutReport, t: Translate, plural: (count: number) => string): Chip {
  if (report.toc_levels === null) return { text: t("layout.noToc"), on: false };
  return { text: `${plural(report.toc_levels)} · ${t("layout.sourceToc")}`, on: true };
}

/** The chip of the page break after the TOC. */
export function tocBreakChip(report: api.LayoutReport, lang: Language, t: Translate): Chip {
  if (report.toc_levels === null) return { text: t("layout.noToc"), on: false };
  if (report.page_break_after_toc.state === "on") return ruleChip(report.page_break_after_toc, lang, t);
  return { text: t("layout.templateOff"), on: false };
}

/** Whether the page break after the TOC changes nothing: on, while the template already breaks (TPL-18). */
export const tocBreakNoEffect = (on: boolean, report: api.LayoutReport | null) =>
  on && report?.page_break_after_toc.state === "on";

/** A row of the Layout tab whose choice may equal what the template does. */
export type Row = "pageBreaks" | "keepWithNext" | "widowControl" | "tocLevels";

/**
 * Whether the choice of a row changes nothing, since the template already does it: the
 * row says "no effect", and stays usable. "As the template" never is, nor is any rule
 * while the rules are turned off, nor are the table rules, since the sample tables never
 * reach Formwork's tables. A heading style without a page break has none, so "off" equals
 * an unset level; keep with next and widow control must match what the template states,
 * since Formwork's own heading styles and Word's defaults may differ.
 */
export function noEffect(row: Row, rows: LayoutRows, report: api.LayoutReport | null): boolean {
  if (!report || !rows.enabled) return false;
  const same = (choice: Choice, rule: api.RuleReport) =>
    (choice === "on" && rule.state === "on") || (choice === "off" && rule.state === "off");
  switch (row) {
    case "pageBreaks":
      return (
        rows.pageBreaks !== "template" &&
        HEADING_LEVELS.every((level) => {
          const wanted = rows.pageBreaks === "on" && rows.levels.includes(level);
          const state = report.page_break_before[level - 1]?.state ?? "unset";
          return wanted ? state === "on" : state === "off" || state === "unset";
        })
      );
    case "keepWithNext":
      return same(rows.keepWithNext, report.keep_with_next);
    case "widowControl":
      return same(rows.widowControl, report.widow_control);
    case "tocLevels":
      return rows.tocLevels !== null && rows.tocLevels === report.toc_levels;
  }
}

/**
 * The template paragraphs outside the body that the heading page breaks reach (LAY-02):
 * those of the levels "Yes" checks, and of the levels whose template break "Yes" or "No"
 * removes (LAY-03). None while the rules are turned off.
 */
export function coverReached(rows: LayoutRows, report: api.LayoutReport | null): api.OutsideBody[] {
  if (!report || !rows.enabled || rows.pageBreaks === "template") return [];
  const reached = (level: number) =>
    (rows.pageBreaks === "on" && rows.levels.includes(level)) ||
    report.page_break_before[level - 1]?.state === "on";
  return report.outside_body.filter((paragraph) => reached(paragraph.level));
}
