// The logic of the Layout tab of the editor, apart from the UI: the rows it shows for a
// variant's `layout` and `page_numbers` records and the records they give back, the chips
// that say what the template already does, the choices that change nothing, and the cover
// warnings.

import type {
  Layout,
  LayoutReport,
  OutsideBody,
  PageNumberFormat,
  PageNumberPosition,
  PageNumbers,
  RuleReport,
  RuleSource,
  TableBorders,
  TableWidth,
  TemplateState,
} from "#lib/api/layout.ts";
import type { ProfileFamily, Variant, VariantOptions } from "#lib/api/profile.ts";
import type { Language, MessageKey } from "#lib/i18n/index.ts";
import { formatNumber, rounded } from "#lib/ui/number.ts";
import type { Change } from "#lib/profiles/changes.ts";
import type { AdvancedChange } from "./advanced";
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
  /** `template`: unset, the table style's width applies. */
  tableWidth: TableWidth | "template";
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
  /** 4.7: each side pair as stored (`0.2cm`, `6pt`); `null` follows the table style. */
  cellPadding: { horizontal: string | null; vertical: string | null };
  /** `null`: as the template, no borders on a table style without any. */
  borders: TableBorders | null;
  /** 4.12: no template aligns Formwork's tables, so off is as the template (LAY-20). */
  alignNumbers: boolean;
  /** The widest a picture may be, in percent; `null`: as the template, 100 %. */
  imageWidth: number | null;
  imageAlign: PageNumberPosition | null;
  /** No template captions Formwork's pictures: off is as the template (LAY-19). */
  captions: boolean;
  /** The first-line indent as stored; `null`: as the template. */
  indent: string | null;
  justify: Choice;
  /** A multiple of single spacing; `null`: as the template. */
  lineSpacing: number | null;
  numbering: Choice;
  /** 4.12: no style can tell a list's introduction, so off is as the template (LAY-21). */
  keepWithIntro: boolean;
}

/** The choice an optional on/off rule stands for. */
const choiceOf = (value: boolean | undefined): Choice =>
  value === undefined ? "template" : value ? "on" : "off";

/** The value a choice writes; `undefined` leaves the rule unset. */
const valueOf = (choice: Choice): boolean | undefined =>
  choice === "template" ? undefined : choice === "on";

/** The rows of a `layout` record; unset rules show "as the template", tables fit their content. */
export function toRows(layout: Layout = {}): LayoutRows {
  return {
    enabled: layout.enabled !== false,
    ...tableRows(layout.tables),
    ...headingRows(layout.headings),
    ...imageRows(layout.images),
    ...bodyRows(layout.body),
    widowControl: choiceOf(layout.widow_control),
    tocLevels: layout.toc_levels ?? null,
    keepWithIntro: layout.lists?.keep_with_intro === true,
  };
}

const tableRows = (tables: NonNullable<Layout["tables"]> = {}) => ({
  tableWidth: tables.width ?? ("template" as const),
  splitRows: choiceOf(tables.split_rows),
  cellPadding: {
    horizontal: tables.cell_padding?.horizontal ?? null,
    vertical: tables.cell_padding?.vertical ?? null,
  },
  borders: tables.borders ?? null,
  alignNumbers: tables.align_numbers === true,
});

function headingRows(headings: NonNullable<Layout["headings"]> = {}) {
  const breaks = headings.page_break_before;
  const after = headings.page_break_after ?? [];
  return {
    pageBreaks: choiceOf(breaks && breaks.length > 0),
    levels: breaks ?? [],
    breaksAfter: after.length > 0,
    afterLevels: after,
    keepWithNext: choiceOf(headings.keep_with_next),
    numbering: choiceOf(headings.numbering),
  };
}

const imageRows = (images: NonNullable<Layout["images"]> = {}) => ({
  imageWidth: images.max_width ?? null,
  imageAlign: images.align ?? null,
  captions: images.captions === true,
});

const bodyRows = (body: NonNullable<Layout["body"]> = {}) => ({
  indent: body.first_line_indent ?? null,
  justify: choiceOf(body.justify),
  lineSpacing: body.line_spacing ?? null,
});

/** `record` without its unset (`undefined` or `null`) keys; `undefined` when none is set. */
function setOnly<T extends object>(record: T): { [K in keyof T]?: NonNullable<T[K]> } | undefined {
  const set = Object.fromEntries(Object.entries(record).filter(([, value]) => value !== undefined && value !== null));
  return Object.keys(set).length > 0 ? (set as { [K in keyof T]?: NonNullable<T[K]> }) : undefined;
}

/** The `headings` rules of the rows, `undefined` when they set nothing. */
function headingRecord(rows: LayoutRows): Layout["headings"] {
  const sorted = (levels: number[]) => [...new Set(levels)].toSorted((a, b) => a - b);
  return setOnly({
    page_break_before: rows.pageBreaks === "template" ? undefined : rows.pageBreaks === "on" ? sorted(rows.levels) : [],
    page_break_after: rows.breaksAfter ? sorted(rows.afterLevels) : undefined,
    keep_with_next: valueOf(rows.keepWithNext),
    numbering: valueOf(rows.numbering),
  });
}

/**
 * The `layout` record of the rows, `undefined` when it sets nothing, so a variant without
 * one stays without one. Rules turned off keep their values, for when they are turned on
 * again.
 */
export function toLayout(rows: LayoutRows): Layout | undefined {
  const layout: Layout = {};
  if (!rows.enabled) layout.enabled = false;
  const tables = setOnly({
    width: rows.tableWidth === "template" ? undefined : rows.tableWidth,
    split_rows: valueOf(rows.splitRows),
    cell_padding: setOnly(rows.cellPadding),
    borders: rows.borders ?? undefined,
    align_numbers: rows.alignNumbers || undefined,
  });
  if (tables) layout.tables = tables;
  const lists = setOnly({ keep_with_intro: rows.keepWithIntro || undefined });
  if (lists) layout.lists = lists;
  const images = setOnly({
    max_width: rows.imageWidth ?? undefined,
    align: rows.imageAlign ?? undefined,
    captions: rows.captions || undefined,
  });
  if (images) layout.images = images;
  const body = setOnly({
    first_line_indent: rows.indent ?? undefined,
    justify: valueOf(rows.justify),
    line_spacing: rows.lineSpacing ?? undefined,
  });
  if (body) layout.body = body;
  const headings = headingRecord(rows);
  if (headings) layout.headings = headings;
  const widows = valueOf(rows.widowControl);
  if (widows !== undefined) layout.widow_control = widows;
  if (rows.tocLevels !== null) layout.toc_levels = rows.tocLevels;
  return Object.keys(layout).length > 0 ? layout : undefined;
}

/**
 * The levels "Yes" starts with: those the template already breaks before, else level 1,
 * the usual wish (a chapter per page).
 */
export function prefilledLevels(report: LayoutReport | null): number[] {
  const levels = HEADING_LEVELS.filter((level) => report?.page_break_before[level - 1]?.state === "on");
  return levels.length > 0 ? levels : [1];
}

/** The rows of the page numbers group, as the user sets them; `null`: as the template. */
export interface PageNumberRows {
  enabled: Choice;
  format: PageNumberFormat | null;
  position: PageNumberPosition | null;
}

/** The rows of a `page_numbers` record; unset settings show "as the template". */
export function toPageRows(numbers: PageNumbers | undefined): PageNumberRows {
  return {
    enabled: choiceOf(numbers?.enabled),
    format: numbers?.format ?? null,
    position: numbers?.position ?? null,
  };
}

/** The `page_numbers` record of the rows, `undefined` when it sets nothing. */
export function toPageNumbers(rows: PageNumberRows): PageNumbers | undefined {
  const numbers: PageNumbers = {};
  const enabled = valueOf(rows.enabled);
  if (enabled !== undefined) numbers.enabled = enabled;
  if (rows.format !== null) numbers.format = rows.format;
  if (rows.position !== null) numbers.position = rows.position;
  return Object.keys(numbers).length > 0 ? numbers : undefined;
}

/** The formats of a page number, in order. */
export const PAGE_FORMATS: PageNumberFormat[] = ["number", "of_total", "page_of_total"];

/** The positions of a page number, in order. */
export const PAGE_POSITIONS: PageNumberPosition[] = ["left", "center", "right"];

/**
 * A page number of `format` as it reads, page 3 of 12, in the variant language `lang`:
 * `page_of_total` is French in a French variant, English otherwise, as the conversion
 * writes it.
 */
export function formatSample(format: PageNumberFormat, lang: string): string {
  switch (format) {
    case "number":
      return "3";
    case "of_total":
      return "3 / 12";
    case "page_of_total":
      return /^fr(?:[-_]|$)/i.test(lang) ? "Page 3 sur 12" : "Page 3 of 12";
  }
}

const POSITION_TEXTS: Record<PageNumberPosition, MessageKey> = {
  left: "layout.positionLeft",
  center: "layout.positionCenter",
  right: "layout.positionRight",
};

/** The label of a position. */
export const positionText = (position: PageNumberPosition, t: Translate) => t(POSITION_TEXTS[position]);

/**
 * The chips of the page numbers group: what the template shows, its format and its
 * position. A template without a number says so once, on the first row.
 */
export function pageNumberChips(
  report: LayoutReport,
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
export function pageNoEffect(row: PageRow, rows: PageNumberRows, enabled: boolean, report: LayoutReport | null) {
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
export const pageShared = (report: LayoutReport | null) => report?.page_numbers?.alone === false;

/** Whether the page break after the TOC is on: the default when the option is absent. */
export const breaksAfterToc = (options: VariantOptions) => options.page_break_after_toc !== false;

/** Whether the layout rows, the page numbers or the TOC options (page break, fill on open) differ between two variants. */
function layoutChanged(before: Variant, after: Variant): boolean {
  const record = (variant: Variant) =>
    JSON.stringify([toLayout(toRows(variant.layout)) ?? {}, toPageNumbers(toPageRows(variant.page_numbers)) ?? {}]);
  const options = (variant: Variant) => [breaksAfterToc(variant.options), variant.options.toc_update_on_open === true];
  return record(before) !== record(after) || JSON.stringify(options(before)) !== JSON.stringify(options(after));
}

/** One line of the summary of unsaved changes: one of `changes`, a variant's layout, or a bake into its template. */
export type EditorChange = Change | ThemeChange | AdvancedChange | { kind: "layout" | "bake"; lang: string };

/**
 * The variants whose layout differs between the profile as saved and as edited, for the
 * summary shown before leaving the editor. Only the variants both have are compared.
 */
export function layoutChanges(saved: ProfileFamily, edited: ProfileFamily): EditorChange[] {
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
  "table grid": { en: "Table Grid", fr: "Grille du tableau" },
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
function sourcesText(sources: RuleSource[], lang: Language, t: Translate): string {
  const styles = sources.flatMap((source) => (source.kind === "style" ? [styleName(source.name, lang)] : []));
  const parts: string[] = [];
  if (styles.length > 0) {
    parts.push(t(styles.length === 1 ? "layout.sourceStyle" : "layout.sourceStyles", { names: styles.join(", ") }));
  }
  const others: Record<Exclude<RuleSource["kind"], "style">, MessageKey> = {
    doc_defaults: "layout.sourceDefaults",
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
function chip(text: string, report: RuleReport, lang: Language, t: Translate): Chip {
  const where = sourcesText(report.sources, lang, t);
  return { text: where ? `${text} · ${where}` : text, on: report.state === "on" };
}

const STATE_TEXTS: Record<TemplateState, MessageKey> = {
  on: "layout.templateOn",
  off: "layout.templateOff",
  mixed: "layout.templateMixed",
  unset: "layout.templateUnset",
};

/** The chip of a style or settings rule: keep with next, widow control. */
export function ruleChip(report: RuleReport, lang: Language, t: Translate): Chip {
  return chip(t(STATE_TEXTS[report.state]), report, lang, t);
}

/**
 * The chip of the heading page breaks: the levels the template breaks before and their
 * styles, else whether it turns them off.
 */
export function pageBreakChip(report: LayoutReport, lang: Language, t: Translate): Chip {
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
 * The chip of a table rule: what an unset rule writes, which only the table style decides
 * (LAY-09). The template's sample tables never reach the tables Formwork writes.
 */
export function tableChip(rule: "width" | "split", report: LayoutReport, t: Translate): Chip {
  const fits = (rule === "width" ? report.table_width : report.split_rows).state !== "off";
  const keys = {
    width: ["layout.tablesContent", "layout.tablesPage"],
    split: ["layout.rowsSplit", "layout.rowsKept"],
  } as const;
  return { text: t(keys[rule][fits ? 0 : 1]), on: false };
}

/** The chip of the TOC depth: the levels the template's TOC lists, or that it has none. */
export function tocChip(report: LayoutReport, t: Translate, plural: (count: number) => string): Chip {
  if (report.toc_levels === null) return { text: t("layout.noToc"), on: false };
  return { text: `${plural(report.toc_levels)} · ${t("layout.sourceToc")}`, on: true };
}

/** The chip of the page break after the TOC. */
export function tocBreakChip(report: LayoutReport, lang: Language, t: Translate): Chip {
  if (report.toc_levels === null) return { text: t("layout.noToc"), on: false };
  if (report.page_break_after_toc.state === "on") return ruleChip(report.page_break_after_toc, lang, t);
  return { text: t("layout.templateOff"), on: false };
}

/** Whether the page break after the TOC changes nothing: on, while the template already breaks (TPL-18). */
export const tocBreakNoEffect = (on: boolean, report: LayoutReport | null) =>
  on && report?.page_break_after_toc.state === "on";

/** A row of the Layout tab whose choice may equal what the template does. */
export type Row =
  | "pageBreaks"
  | "keepWithNext"
  | "widowControl"
  | "tocLevels"
  | "imageWidth"
  | "imageAlign"
  | "indent"
  | "justify"
  | "lineSpacing"
  | "numbering";

/** Whether the heading page breaks chosen are those of the template: a level it leaves unset has none. */
function samePageBreaks(rows: LayoutRows, report: LayoutReport): boolean {
  return (
    rows.pageBreaks !== "template" &&
    HEADING_LEVELS.every((level) => {
      const wanted = rows.pageBreaks === "on" && rows.levels.includes(level);
      const state = report.page_break_before[level - 1]?.state ?? "unset";
      return wanted ? state === "on" : state === "off" || state === "unset";
    })
  );
}

/**
 * Whether the choice of a row changes nothing, since the template already does it: the
 * row says "no effect", and stays usable. "As the template" never is, nor is any rule
 * while the rules are turned off, nor are the table rules, since the sample tables never
 * reach Formwork's tables. A heading style without a page break has none, so "off" equals
 * an unset level; keep with next and widow control must match what the template states,
 * since Formwork's own heading styles and Word's defaults may differ.
 */
export function noEffect(row: Row, rows: LayoutRows, report: LayoutReport | null): boolean {
  if (!report || !rows.enabled) return false;
  const same = (choice: Choice, rule: RuleReport) =>
    (choice === "on" && rule.state === "on") || (choice === "off" && rule.state === "off");
  switch (row) {
    case "pageBreaks":
      return samePageBreaks(rows, report);
    case "keepWithNext":
      return same(rows.keepWithNext, report.keep_with_next);
    case "widowControl":
      return same(rows.widowControl, report.widow_control);
    case "tocLevels":
      return rows.tocLevels !== null && rows.tocLevels === report.toc_levels;
    // As the template, a picture is as wide as the text: the IMG-02 cap.
    case "imageWidth":
      return rows.imageWidth === 100;
    case "imageAlign":
      return rows.imageAlign !== null && rows.imageAlign === report.image_align.value;
    case "indent": {
      const template = report.first_line_indent.value;
      return rows.indent !== null && template !== null && lengthCm(rows.indent) === lengthCm(template);
    }
    case "justify":
      return same(rows.justify, report.justify);
    case "lineSpacing":
      return rows.lineSpacing !== null && Number(report.line_spacing.value) === rows.lineSpacing;
    // Without a numbered chain, there is no number to remove (LAY-18).
    case "numbering":
      return rows.numbering === (report.heading_numbering.state === "on" ? "on" : "off");
  }
}

/**
 * The template paragraphs outside the body that the heading page breaks reach (LAY-02):
 * those of the levels "Yes" checks, and of the levels whose template break "Yes" or "No"
 * removes (LAY-03). None while the rules are turned off.
 */
export function coverReached(rows: LayoutRows, report: LayoutReport | null): OutsideBody[] {
  if (!report || !rows.enabled || rows.pageBreaks === "template") return [];
  const reached = (level: number) =>
    (rows.pageBreaks === "on" && rows.levels.includes(level)) ||
    report.page_break_before[level - 1]?.state === "on";
  return report.outside_body.filter((paragraph) => reached(paragraph.level));
}

// The 4.7 rules

/** Centimetres in each unit a profile length may use. */
const CM_PER_UNIT: Record<string, number> = { cm: 1, mm: 0.1, pt: 2.54 / 72, in: 2.54 };

/**
 * A length as a profile or a layout report writes it (`1.25cm`, `6pt`, `-0.63cm`, a bare
 * `0`) in centimetres, rounded to hundredths; `null` when it is not one.
 */
export function lengthCm(length: string): number | null {
  const match = /^\s*(-?\d+(?:\.\d+)?)\s*(cm|mm|pt|in)?\s*$/.exec(length);
  if (!match || (match[2] === undefined && Number(match[1]) !== 0)) return null;
  return rounded(Number(match[1]) * CM_PER_UNIT[match[2] ?? "cm"]);
}

/** `cm` centimetres as a profile stores a length: `1.25cm`, without trailing zeros. */
export const cmLength = (cm: number) => `${rounded(cm)}cm`;

/** A length in centimetres as the UI shows it, with its decimal sign: `1,25 cm`. */
export const shownCm = (cm: number, lang: Language) => `${formatNumber(cm, lang)} cm`;

/** The line spacings offered as a choice; another one is "Other". */
export const LINE_SPACINGS = [1, 1.15, 1.5, 2];

/** The line spacing "Other" starts from. */
export const OTHER_SPACING = 1.25;

/** The picture widths offered, in percent, from the widest; a stored width not listed is added. */
export function imageWidths(current: number | null): number[] {
  const widths = [100, 90, 80, 75, 70, 60, 50, 40, 30, 20, 10];
  return current === null || widths.includes(current) ? widths : [...widths, current].toSorted((a, b) => b - a);
}

/**
 * The cell padding "Custom" starts from: the table style's, so that only the side the
 * user changes does something; Word's (0.19 cm, 0) when the report says nothing.
 */
export function prefilledPadding(report: LayoutReport | null): { horizontal: string; vertical: string } {
  const padding = report?.cell_padding.value;
  return { horizontal: padding?.horizontal ?? "0.19cm", vertical: padding?.vertical ?? "0cm" };
}

/** `value` as the UI shows it in a chip: `Modèle : …`, with where the template says it. */
function valueChip(value: string, sources: RuleSource[], lang: Language, t: Translate, on = true): Chip {
  return chip(t("layout.templateValue", { value }), { state: on ? "on" : "unset", sources }, lang, t);
}

const ALIGN_TEXTS: Record<string, MessageKey> = {
  left: "layout.alignLeft",
  center: "layout.alignCenter",
  right: "layout.alignRight",
  both: "layout.alignJustified",
};

/**
 * The chips of the 4.7 and 4.12 rows: what the template does for each, as `Modèle : …`
 * with its style. The table rules stay hints (never in the accent colour); the captions,
 * the number columns and the lists kept with their introduction have no template state,
 * as no template can carry them.
 */
export function chips47(report: LayoutReport, lang: Language, t: Translate) {
  const unset: Chip = { text: t("layout.templateUnset"), on: false };
  const padding = report.cell_padding;
  const cm = (length: string) => {
    const value = lengthCm(length);
    return value === null ? length : shownCm(value, lang);
  };
  const indent = report.first_line_indent.value;
  const spacing = report.line_spacing.value;
  const align = report.image_align.value;
  return {
    padding: padding.value
      ? valueChip(
          t("layout.paddingValue", { horizontal: cm(padding.value.horizontal), vertical: cm(padding.value.vertical) }),
          padding.sources,
          lang,
          t,
          false,
        )
      : unset,
    borders:
      report.table_borders.state === "on"
        ? chip(t("layout.bordersOn"), report.table_borders, lang, t)
        : { text: t("layout.bordersNone"), on: false },
    imageWidth: { text: t("layout.templateValue", { value: t("layout.widthFull") }), on: false },
    imageAlign:
      align === null
        ? unset
        : valueChip(t(ALIGN_TEXTS[align] ?? "layout.alignLeft"), report.image_align.sources, lang, t),
    captions: { text: t("layout.captionsChip"), on: false },
    alignNumbers: { text: t("layout.alignNumbersChip"), on: false },
    keepWithIntro: { text: t("layout.keepWithIntroChip"), on: false },
    indent: indent === null ? unset : valueChip(indentText(indent, lang, t), report.first_line_indent.sources, lang, t),
    justify: ruleChip(report.justify, lang, t),
    lineSpacing: spacing === null ? unset : valueChip(spacingText(spacing, lang, t), report.line_spacing.sources, lang, t),
    numbering:
      report.heading_numbering.state === "on"
        ? chip(t("layout.numberingOn"), report.heading_numbering, lang, t)
        : { text: t("layout.numberingNone"), on: false },
  };
}

/** A first-line indent of the report as it reads: `1,25 cm`, none, or a hanging indent. */
function indentText(length: string, lang: Language, t: Translate): string {
  const cm = lengthCm(length);
  if (cm === null) return length;
  if (cm === 0) return t("layout.indentNone");
  return cm < 0 ? t("layout.indentHanging", { length: shownCm(-cm, lang) }) : shownCm(cm, lang);
}

/** A line spacing of the report as it reads: `1,15`, `exactement 12 pt`, `au moins 12 pt`. */
function spacingText(spacing: string, lang: Language, t: Translate): string {
  const fixed = /^(exact|at least) (\d+(?:\.\d+)?)pt$/.exec(spacing);
  if (fixed) {
    const points = formatNumber(Number(fixed[2]), lang);
    return t(fixed[1] === "exact" ? "layout.spacingExact" : "layout.spacingAtLeast", { points });
  }
  const multiple = Number(spacing);
  return Number.isNaN(multiple) ? spacing : formatNumber(multiple, lang);
}

/** The caption label of each language Formwork writes captions in (LAY-19), and a sample title. */
const CAPTIONS: Record<string, { label: string; title: string; colon: string }> = {
  en: { label: "Figure", title: "Image title", colon: ":" },
  fr: { label: "Figure", title: "Titre de l’image", colon: "\u00a0:" },
  de: { label: "Abbildung", title: "Bildtitel", colon: ":" },
  es: { label: "Figura", title: "Título de la imagen", colon: ":" },
  it: { label: "Figura", title: "Titolo dell’immagine", colon: ":" },
  pt: { label: "Figura", title: "Título da imagem", colon: ":" },
  nl: { label: "Figuur", title: "Titel van de afbeelding", colon: ":" },
};

/**
 * A caption as the conversion writes it in the variant language `lang`: `Figure 1 : Titre
 * de l’image`; another language gets the English label (with a warning at conversion).
 */
export function captionSample(lang: string): string {
  const caption = CAPTIONS[lang.toLowerCase().split(/[-_]/)[0]] ?? CAPTIONS.en;
  return `${caption.label} 1${caption.colon} ${caption.title}`;
}
