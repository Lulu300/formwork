// The layout rules of a variant, the report of a template and what baking changes.

import type { TemplateReport } from "./templates";

/** How wide a table Formwork writes is: fit to its content, or the text width. */
export type TableWidth = "content" | "page";

/**
 * The layout record of a variant (`formwork_core::layout::Layout`). A rule left out leaves
 * the template as it is, except the table width, which then fits the content.
 */
export interface Layout {
  /** `false` skips every rule, the table width included; absent means on. */
  enabled?: boolean;
  tables?: {
    width?: TableWidth;
    /** `false`: a row never splits across two pages. */
    split_rows?: boolean;
    /** 4.7, LAY-15: the space around a cell's text, each a length (`0.2cm`); a pair left out follows the table style. */
    cell_padding?: { horizontal?: string; vertical?: string };
    /** 4.7, LAY-16: the borders of a table whose table style draws none. */
    borders?: TableBorders;
    /** 4.12, LAY-20: `true` right-aligns the columns of numbers the Markdown leaves unaligned. */
    align_numbers?: boolean;
  };
  /** 4.7: the pictures alone in their paragraph, diagrams included. */
  images?: {
    /** The widest a picture may be, in percent of the text width (10–100, LAY-13). */
    max_width?: number;
    /** LAY-14. */
    align?: PageNumberPosition;
    /** `true`: a numbered caption under each picture with a title (LAY-19). */
    captions?: boolean;
  };
  /** 4.12, LAY-21: the lists of the body. */
  lists?: {
    /** `true`: a list stays with the paragraph before it, a short one whole. */
    keep_with_intro?: boolean;
  };
  /** 4.7, LAY-17: the body paragraphs, on the style `Formwork Body`. */
  body?: {
    /** A length, 0 to 5 cm. */
    first_line_indent?: string;
    justify?: boolean;
    /** A multiple of single spacing, 1 to 3. */
    line_spacing?: number;
  };
  headings?: {
    /** The heading levels (1–6) that start a new page, in order; `[]` removes every break. */
    page_break_before?: number[];
    /** The heading levels (1–6) after which the next block starts a new page (LAY-12). */
    page_break_after?: number[];
    keep_with_next?: boolean;
    /** 4.7, LAY-18: `true` numbers the headings, `false` removes the template's numbers. */
    numbering?: boolean;
  };
  widow_control?: boolean;
  /** The heading levels the TOC lists, from 1 to this one (1–9). */
  toc_levels?: number;
}

/** The default borders of a body table (`formwork_core::layout::TableBorders`). */
export type TableBorders = "grid" | "horizontal";

/** What a page number says (`formwork_core::layout::PageNumberFormat`): 3, 3 / 12, Page 3 of 12. */
export type PageNumberFormat = "number" | "of_total" | "page_of_total";

/** Where a page number goes on its line (`formwork_core::layout::PageNumberPosition`). */
export type PageNumberPosition = "left" | "center" | "right";

/**
 * The page numbers of a variant (`formwork_core::layout::PageNumbers`), a key next to
 * `layout`. A setting left out follows the template.
 */
export interface PageNumbers {
  enabled?: boolean;
  format?: PageNumberFormat;
  position?: PageNumberPosition;
}

/** The page number a template shows on its body pages (`formwork_core::layout::TemplatePageNumber`). */
export interface TemplatePageNumber {
  part: "footer" | "header";
  /** `custom`: another text, shown in `text`. */
  format: PageNumberFormat | "custom";
  position: PageNumberPosition;
  /** Its text with 3 for the page and 12 for the total, e.g. `Pg. 3 – Acme`. */
  text: string;
  /** `false`: it shares its line with other content, and Formwork never changes it. */
  alone: boolean;
}

/** What a template does for one layout rule (`formwork_core::layout::TemplateState`). */
export type TemplateState = "unset" | "on" | "off" | "mixed";

/** Where a template sets a layout rule (`formwork_core::layout::RuleSource`). */
export type RuleSource =
  /** `name` as the template stores it, e.g. `heading 1`. */
  | { kind: "style"; name: string }
  | { kind: "doc_defaults" }
  | { kind: "toc_field" }
  | { kind: "page_break" };

/** What a template does for one layout rule, and where (`formwork_core::layout::RuleReport`). */
export interface RuleReport {
  state: TemplateState;
  /** Empty when the rule is unset. */
  sources: RuleSource[];
}

/** A template paragraph outside the body in a heading style (`formwork_core::layout::OutsideBody`). */
export interface OutsideBody {
  level: number;
  /** The paragraph's style as the template stores its name, e.g. `heading 1`. */
  style: string;
  text: string;
}

/** What a template gives a rule that takes a value, and where (`formwork_core::layout::ValueReport`, 4.7). */
interface ValueReport<T> {
  /** `null` when the template does not say. */
  value: T | null;
  sources: RuleSource[];
}

/** What a variant's template already does for each layout rule (`formwork_core::layout::LayoutReport`). */
export interface LayoutReport {
  /** What an unset width writes, from the table style: `on` fits the content, `off` is full width. */
  table_width: RuleReport;
  /** What unset split rows write, from the table style: `off` keeps rows whole. */
  split_rows: RuleReport;
  /** One per heading level, level 1 first. */
  page_break_before: RuleReport[];
  keep_with_next: RuleReport;
  widow_control: RuleReport;
  /** How many levels the template's TOC lists; `null` without a TOC. */
  toc_levels: number | null;
  page_break_after_toc: RuleReport;
  /** The paragraphs outside the body that a heading rule reaches too, e.g. a cover title. */
  outside_body: OutsideBody[];
  /** The page number of the body pages; `null` when the template shows none. */
  page_numbers: TemplatePageNumber | null;
  /** 4.7: the `w:jc` a picture paragraph gets from the body style (`left`, `center`, `right`, `both`). */
  image_align: ValueReport<string>;
  /** 4.7: the cell padding of the profile's table style, lengths in centimetres (`0.19cm`); a hint only. */
  cell_padding: ValueReport<{ horizontal: string; vertical: string }>;
  /** 4.7: `on` when the profile's table style draws borders, so the borders rule does nothing. */
  table_borders: RuleReport;
  /** 4.7: what the body paragraphs get without the rules, in centimetres; negative for a hanging indent. */
  first_line_indent: ValueReport<string>;
  /** 4.7: a multiple of single spacing (`1.15`), else `exact 12pt` or `at least 12pt`. */
  line_spacing: ValueReport<string>;
  justify: RuleReport;
  /** 4.7: `on` when the template numbers its headings from one list (HDG-08). */
  heading_numbering: RuleReport;
  /** 4.7: whether the template has the `caption` style; without it, Formwork adds its own (LAY-19). */
  caption_style: boolean;
}

/** A layout rule of a variant: a key of its `layout`, or its `page_numbers` (`formwork_docx::LayoutKey`). */
export type LayoutKey =
  | "table_width"
  | "split_rows"
  | "page_break_before"
  | "page_break_after"
  | "keep_with_next"
  | "widow_control"
  | "toc_levels"
  | "page_numbers"
  | "cell_padding"
  | "table_borders"
  | "image_max_width"
  | "image_align"
  | "captions"
  | "first_line_indent"
  | "justify"
  | "line_spacing"
  | "heading_numbering"
  | "align_numbers"
  | "keep_with_intro";

/** Why a rule stays in the profile after a bake (`formwork_docx::KeptReason`, LAY-09, LAY-11). */
export type KeptReason =
  | "tables"
  | "no_table_style"
  | "break_after"
  | "images"
  | "lists"
  | "no_template_toc"
  | "turned_off"
  | "depends_on_document"
  | "not_applied"
  | "still_needed";

/** A paragraph property a bake sets on a style (`formwork_docx::StyleProperty`). */
export type StyleProperty = "page_break_before" | "keep_with_next" | "keep_lines" | "widow_control";

/** One change a bake makes to a template (`formwork_docx::BakeChange`); styles named as the template stores them. */
export type BakeChange =
  | { kind: "style"; style: string; property: StyleProperty; on: boolean }
  | { kind: "doc_defaults"; on: boolean }
  | { kind: "toc_levels"; levels: number }
  | { kind: "toc_style"; style: string }
  | { kind: "page_numbers" }
  /** The profile's table style gets the default borders (LAY-16). */
  | { kind: "table_borders"; style: string }
  /** The profile's table style gets the table width, row splitting or cell padding (LAY-09, LAY-15). */
  | { kind: "table_width"; style: string; width: TableWidth }
  | { kind: "split_rows"; style: string; split: boolean }
  | { kind: "cell_padding"; style: string }
  /** The style `Formwork Body` is added or changed to hold the body rules (LAY-17). */
  | { kind: "body_style" }
  /** The heading styles are numbered, or no longer (LAY-18). */
  | { kind: "heading_numbering"; on: boolean }
  /** A code or no-proof style keeps its language when the style it is based on is aligned. */
  | { kind: "language_kept"; style: string; lang: string }
  | { kind: "language"; style: string; from: string; to: string };

/** A style whose proofing language differs from the variant's (`formwork_docx::StyleLanguage`, V4-D4). */
interface StyleLanguage {
  style: string;
  /** Its language, e.g. `en-US`. */
  lang: string;
  /** The variant's language aligning it gives, e.g. `fr-FR`. */
  to: string;
  aligned: boolean;
  /** The styles that inherit its language through `basedOn`, which aligning it aligns too. */
  inherited: string[];
  /** The code and no-proof styles among them, which keep their language. */
  kept: string[];
}

/** What baking a variant's layout rules into its template does (`formwork_ops::BakeOutcome`, L5). */
export interface BakeOutcome {
  changes: BakeChange[];
  /** The rules that leave the profile: the template now does what they ask. */
  removed: LayoutKey[];
  /** The rules that stay in the profile, and why. */
  kept: { rule: LayoutKey; reason: KeptReason }[];
  languages: StyleLanguage[];
  /** The variant's layout and page numbers after the bake. */
  layout: Layout;
  page_numbers: PageNumbers;
  /** What became of the fields once installed; `null` for a dry run or an export. */
  fields: TemplateReport | null;
  /** The file written by an export. */
  output: string | null;
}

/** What a bake takes: the rules as edited, and the styles to align. */
export interface BakeRequest {
  layout: Layout;
  pageNumbers: PageNumbers;
  align: string[];
}
