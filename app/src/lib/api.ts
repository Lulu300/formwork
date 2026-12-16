// Typed calls to the app commands (src-tauri/src/commands.rs), which wrap `formwork-ops`.

import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

import type { DarkVariant, Theme } from "./appearance";
import type { Format } from "./convert";
import type { Language } from "./i18n";
import type { Parts } from "./parts";

/**
 * The default value of a field (D8), used only when the document has no value: a fixed
 * text, or for a date field the day of the conversion or the day the input file was last
 * modified.
 */
export type FieldDefault = string | { date: "conversion" | "file" };

/** How the values of a field with several values show in Word: one per line, or on one line separated by commas. */
export type Join = "line" | "comma";

/** One field of a profile variant (`formwork_core::profile::Field`); unset parts are absent. */
export interface ProfileField {
  /** Place in the template, e.g. `text:TITRE`; absent only for a disabled field. */
  target?: string;
  /** Front matter key to read, when it differs from the field key. */
  source?: string;
  required?: boolean;
  /** Date format in LDML letters (`dd/MM/yyyy`) or version format (`x.yz`). */
  format?: string;
  /** The values the form offers: the options of a checkbox group or a drop-down list, or a list for any other place. */
  options?: string[];
  /** The field holds several values: a YAML list in the front matter, one value per line in an explicit value (TPL-41). */
  multiple?: boolean;
  /** How the values of a `multiple` field show in a text place; absent: one per line. */
  join?: Join;
  default?: FieldDefault;
  disabled?: boolean;
  /** Name shown in the conversion form; absent: the usual name of a reserved key, else the key. */
  label?: string;
}

/** Space before `; : ! ?` (SPEC §7.1). */
export type SpaceBefore = "thin" | "nbsp" | "none" | "keep";
/** What straight double quotes become. */
export type Quotes = "french" | "english" | "german" | "keep";
/** What a spaced em dash becomes. */
export type EmDash = "keep" | "semicolon" | "comma" | "colon" | "en_dash" | "parentheses";
/** How numbers in the text are written. */
export type Numbers = "keep" | "french" | "german" | "english" | "plain";

/**
 * The typography record of a variant (`formwork_core::typography::Typography`). A rule
 * left out follows the variant language.
 */
export interface Typography {
  /** `false` skips every rule; absent means on. */
  enabled?: boolean;
  space_before?: SpaceBefore;
  quotes?: Quotes;
  apostrophe?: boolean;
  ellipsis?: boolean;
  em_dash?: EmDash;
  /** `keep` or a date format in LDML letters. */
  dates?: string;
  numbers?: Numbers;
  hyphenation?: boolean;
}

/** What a leading `# Heading` becomes (HDG-05). */
export type FirstH1 = "title" | "heading" | "keep";
/** How thematic breaks show in Word (BRK-01). */
export type ThematicBreak = "rule" | "hidden";
/** The PDF engine a profile may name; never the theme, never ONLYOFFICE (PRF-09). */
export type ProfilePdfEngine = "auto" | "word" | "libreoffice";

/**
 * The tool options of a variant; the window edits every one of them (the Advanced tab
 * the ones below `mermaid`) and keeps the keys it does not know.
 */
export interface VariantOptions {
  /** Names built from the output name pattern lose accents, spaces and symbols (D16); on when absent. */
  clean_file_names?: boolean;
  /** The body starts on a new page after the TOC (TPL-18); on when absent. */
  page_break_after_toc?: boolean;
  /** Word fills the TOC page numbers when it opens the file, after asking (FLD-01); off when absent. */
  toc_update_on_open?: boolean;
  /** `$…$`, `$$…$$` and ```` ```math ```` are written as Word equations (MTH-01); on when absent. */
  math?: boolean;
  /** ```` ```mermaid ```` fences are drawn as pictures of their diagrams (MER-01); on when absent. */
  mermaid?: boolean;
  first_h1?: FirstH1;
  /** Remove manual numbers like `1.2` from headings (HDG-04); unset: removed when the template numbers its headings. */
  strip_heading_numbers?: boolean;
  /** Default date format in LDML letters (FMT-07). */
  date_format?: string;
  /** A syntax highlighting theme of the code blocks (COD-11). */
  code_theme?: string;
  thematic_break?: ThematicBreak;
  /** `false`: the template's own sample paragraphs no longer teach Formwork its styles (TPL-16). */
  styles_from_samples?: boolean;
  /** Joins a list of authors into one field value (FMT-06). */
  author_separator?: string;
  pdf_engine?: ProfilePdfEngine;
  [option: string]: unknown;
}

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
export interface ValueReport<T> {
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
export interface StyleLanguage {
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

/** Where the generated body goes in a Word template (`formwork_core::profile::BodyStart`). */
export type BodyStart = "marker" | "after-toc" | "first-heading" | "replace-all";

/**
 * One language variant of a profile (`formwork_core::family::Variant`). The window edits
 * the fields, the options, the typography, the layout, the page numbers and where the body
 * starts, the version table and the styles; the template path travels back unchanged.
 */
export interface Variant {
  /** Path of the Word template inside the package, e.g. `templates/fr.docx`; absent for a language that has the theme only. */
  template?: string;
  /** Path of the template as the user gave it, kept next to the marked copy in `template` (4.1); absent for a variant never marked. */
  original?: string;
  /** Where the body goes in the Word template; set exactly when `template` is. */
  body?: { start: BodyStart } | null;
  /** In `profile.yaml` order. */
  fields: Record<string, ProfileField>;
  /** The template's version table (TPL-07); absent when it has none or it was removed. */
  version_table?: VersionTable;
  /** Style name overrides by role (§7); a role left out uses its default name. */
  styles?: Partial<Record<StyleRole, string>>;
  options: VariantOptions;
  typography?: Typography;
  layout?: Layout;
  page_numbers?: PageNumbers;
  /**
   * One proofing language (4.4, TPL-14): every template style in another proofing language
   * takes the document's, except code and no-proof styles. Off when absent.
   */
  align_proofing?: boolean;
  /** Standard properties (`Title`, `Company`…) bound to the content controls of their field (4.10, TPL-40); absent when none. */
  linked_properties?: string[];
  /** This language's theme override (`formwork_core::theme::VariantTheme`); `pdf: "default"` makes its PDF come from the theme. */
  theme?: VariantTheme;
  /** The option labels of other languages of the check box fields, by field key: label → option (TPL-22). */
  option_aliases?: OptionAliases;
}

/** A key of a front matter `history` entry: a column of the version table. */
export type HistoryColumn = "version" | "date" | "author" | "changes";

/** The template's version table (`formwork_core::profile::VersionTable`). */
export interface VersionTable {
  /** The header row cells, as the template has them; renamed through the template texts. */
  header: string[];
  /** The history key shown in each column, in column order. */
  columns: HistoryColumn[];
  /** The date format of the date column, e.g. `MM/yy`. */
  date_format?: string;
  order: "oldest-first" | "newest-first";
}

/** A role of a Word style Formwork uses (`formwork_core::profile::StyleRole`, SPEC §7). */
export type StyleRole =
  | "heading1"
  | "heading2"
  | "heading3"
  | "heading4"
  | "heading5"
  | "heading6"
  | "body"
  | "code_char"
  | "code_block"
  | "list_bullet"
  | "list_number"
  | "quote"
  | "callout_note"
  | "callout_tip"
  | "callout_important"
  | "callout_warning"
  | "callout_caution"
  | "table"
  | "table_text"
  | "hyperlink"
  | "footnote_text"
  | "horizontal_rule";

/** When a theme shows its table of contents: as the document's `toc` key says, always or never. */
export type TocShow = "auto" | "always" | "never";

/** The paper size of a theme PDF. */
export type PageSize = "a4" | "letter";

/** The colours of a theme web page; `auto` follows the reader's system. */
export type ColorScheme = "auto" | "light" | "dark";

/** Where the fonts of a theme web page come from: inside the file, or the reader's own. */
export type HtmlFonts = "embed" | "system";

/**
 * The theme part of a profile (`formwork_core::theme::Theme`, V4-D12): one look for every
 * language. A setting left out takes the value of the built-in theme `base`.
 */
export interface ThemeRecord {
  /** The built-in theme it starts from, e.g. `report`; `paper` when absent. */
  base?: string;
  /** `#RRGGBB`. */
  accent?: string;
  fonts?: { text?: string; headings?: string; code?: string };
  /** A file of the package, e.g. `theme/logo.svg`. */
  logo?: string;
  cover?: boolean;
  toc?: { show?: TocShow; depth?: number };
  numbering?: boolean;
  /** With field tokens, e.g. `{title}`; a language may give its own. */
  header?: string;
  footer?: string;
  /** One line above the title (4.2). */
  notice?: string;
  /** Under the title block, or at the foot of the cover (4.2). */
  cover_note?: string;
  /** After the body (4.2). */
  closing?: string;
  page?: PageSize;
  html?: { color_scheme?: ColorScheme; fonts?: HtmlFonts };
  /** Typst and CSS files of the package that extend the theme (theme API 1). */
  custom?: { typst?: string; css?: string };
}

/** The `theme` override of a variant (`formwork_core::theme::VariantTheme`): what differs in that language. */
export interface VariantTheme {
  /** The texts this language sets instead of the family's; `""` shows none (4.2). */
  header?: string;
  footer?: string;
  notice?: string;
  cover_note?: string;
  closing?: string;
  /** The theme words this language changes, by word key, and only those (4.2). */
  words?: Record<string, string>;
  /**
   * The typography of this language's theme outputs (4.2). Absent, they follow the
   * variant's `typography` (linked); present, even empty, this record alone (unlinked).
   */
  typography?: Typography;
  /** `default`: the PDF of this language comes from the theme unless the conversion asks for another engine. */
  pdf?: "default";
  [setting: string]: unknown;
}

/** By field key, the option labels of other languages, each mapped to the option at its position. */
export type OptionAliases = Record<string, Record<string, string>>;

/** A profile: a family of language variants (`formwork_core::family::ProfileFamily`, D5). */
export interface ProfileFamily {
  id: string;
  name: string;
  organization?: string;
  /** Kind of document, e.g. `Report`. */
  kind?: string;
  output_name?: string;
  /** Key of the variant used when no language is asked for. */
  default_lang: string;
  /** Last save, UTC; absent in files saved before 3.0.0. */
  modified?: string;
  /** The theme part; absent for a profile with Word templates only. */
  theme?: ThemeRecord;
  /** By language code, e.g. `fr`, in `profile.yaml` order. */
  variants: Record<string, Variant>;
}

/**
 * One variant merged with its family's id, name and output name pattern
 * (`formwork_core::profile::Profile`): what inspecting a template proposes for a new profile.
 */
export interface Profile extends Omit<Variant, "options"> {
  id: string;
  name: string;
  output_name?: string;
  options?: VariantOptions;
}

/** The family data of a new profile that its variant does not hold (`formwork_ops::FamilyInfo`). */
export interface FamilyInfo {
  organization?: string;
  kind?: string;
  /** Language of the variant; detected from the template when absent. */
  lang?: string;
}

/** What kind of place of a template a field can target. */
export type PlaceKind = "control" | "property" | "choice" | "placeholder" | "text";

/** A place of a template that a field can target (`formwork_ops::ProfilePlace`, D10). */
export interface ProfilePlace {
  /** The target a field gives to write there, e.g. `text:Prénom NOM#2`. */
  target: string;
  kind: PlaceKind;
  part: "cover" | "header" | "footer";
  /** What the template shows there. */
  text: string;
  /** 1-based position among the identical texts; 1 for the other kinds. */
  occurrence: number;
  /** The label next to it; empty when there is none. */
  label: string;
  /** Inspection proposes a field for it. */
  proposed: boolean;
  /** A content control that is a Word drop-down list, which holds one value (TPL-41). */
  drop_down?: boolean;
  /** Keys of the edited fields that write there. */
  used_by: string[];
}

/** A field of a template replacement report. */
export interface ReplacedField {
  key: string;
  /** Its target in the new template; for a lost field, the target it keeps. */
  target: string;
  /** Its target in the old template, when a `text:…#n` occurrence moved or the field was matched by position. */
  moved_from?: string;
}

/** What replacing a template found (`formwork_ops::TemplateReport`, D10). */
export interface TemplateReport {
  found: ReplacedField[];
  /** Found at the same position in a template that is the same document translated (TPL-22). */
  matched: ReplacedField[];
  /** They become disabled and keep their target. */
  lost: ReplacedField[];
  /** The fields the new template suggests, by key. */
  new: Record<string, ProfileField>;
  /**
   * For the first Word template of a language that had the theme only: the fields it has
   * no place for, which become disabled and keep their settings.
   */
  disabled?: string[];
  /** The keys of the fields Formwork marked in the new copy of the template (TPL-28); absent when nothing was marked. */
  marked?: string[];
}

/** The fix the app offers for a problem of a template check (`formwork_ops::CheckFix`). */
export type CheckFix = { kind: "field"; key: string } | { kind: "body_start" } | { kind: "repair_properties" };

/** A problem a template check found: a warning with its pitfall ID, and its fix when the app has one. */
export interface CheckProblem extends Warning {
  fix?: CheckFix;
}

/** What checking a variant's Word template found (`formwork_ops::TemplateCheck`, TPL-23). */
export interface TemplateCheck {
  problems: CheckProblem[];
  /** The fields a pending replace matched at the same position (TPL-22). */
  matched: ReplacedField[];
  /** The sample document a preview draws converts: a preview can be rendered. */
  preview: boolean;
  /** The previous template is kept until the new one is accepted or restored. */
  pending: boolean;
}

/** What replacing a template did: the report on the fields and the check of the new template. */
export interface Replaced extends TemplateReport {
  check: TemplateCheck;
}

/** The preview images of a variant as files under the Formwork folder (`formwork_ops::Preview`, D11). */
export interface Preview {
  lang: string;
  /** Page count of the sample document; the images show the first pages only. */
  pages: number;
  /** `word`, `libreoffice`, `onlyoffice`, or `theme` for theme pages. */
  engine: string;
  /** When the images were made, local time. */
  date: string;
  files: string[];
  /** Compact thumbnail paths matching `files`, used by cards, gallery tiles and pager strips. */
  thumbs?: string[];
  /**
   * The images were rendered before a change counted in the profile hash (template,
   * styles, typography, layout…), so they may not show the profile any more. Only
   * `profilePreviews` tells; a render just made is never stale.
   */
  stale?: boolean;
}

/** A profile of a bundle file (`formwork_ops::BundleEntry`, D13). */
export interface BundleEntry {
  id: string;
  name: string;
  organization?: string;
  kind?: string;
  languages: string[];
  /** What it can produce. */
  parts: Parts;
  /** Its theme carries custom Typst or CSS, which can change what a document shows: import it only from someone you trust. */
  custom_theme?: boolean;
  modified?: string;
  status: "new" | "installed";
  /** When the installed profile with this id was last saved. */
  installed_modified?: string;
}

/** What to do with a bundle profile whose id is installed. */
export type ImportChoice = "replace" | "keep_both" | "skip";

/** What importing did with one profile of a bundle (`formwork_ops::ImportedProfile`). */
export interface ImportedProfile {
  id: string;
  /** The id it is installed under; absent when it was not imported. */
  installed_as?: string;
  outcome: "added" | "replaced" | "kept_both" | "skipped" | "conflict";
}

/** One field of the metadata form (`formwork_ops::FormField`). */
export interface FormField {
  key: string;
  required: boolean;
  /**
   * The document value; for a title field, the title the conversion uses, the leading `# Heading` included (HDG-05);
   * for a choice written in another language, the option it checks (TPL-22).
   */
  value: string | null;
  format: string | null;
  default: string | null;
  /** The values to pick from: a checkbox group, a drop-down list, or a list for another place. */
  options: string[];
  /** The field holds several values: `value` and its explicit value have one per line (TPL-41). */
  multiple: boolean;
  /** How the document shows the values of a `multiple` field. */
  join: Join;
  /** The field fills a place of the Word document; one without reaches only the theme outputs. */
  word: boolean;
}

/** One entry of the front matter `history`, a row of the version table (`formwork_core::front_matter::HistoryEntry`). */
export interface HistoryEntry {
  version: string;
  /** As written: ISO, or a form the engine reads (FMT-07). */
  date: string;
  author: string | null;
  changes: string | null;
}

/** The metadata form of a Markdown file (`formwork_ops::Form`). */
export interface Form {
  profile: string;
  fields: FormField[];
  /** The authors of the front matter, one per item, written as one name or a list (FMT-06). */
  author: string[];
  /** The front matter `toc`; `null` when the key is absent. */
  toc: boolean | null;
  /** The front matter `lang`, as written; `null` when absent. */
  lang: string | null;
  /** The `history` entries, in the order written. */
  history: HistoryEntry[];
  /** The SHA-256 of the file's text as read for this form: an edit made from it passes it as `expected` (ENC-06). */
  hash: string;
}

/** What a new version records (`formwork_ops::BumpRequest`, `formwork version bump`). */
export interface BumpRequest {
  /** The change note of the history entry. */
  changes: string;
  /** Increment the major part: `1.04` → `2.00`. */
  major: boolean;
  /** The author of the change; the first front matter author when absent. */
  author?: string;
}

/** What the version history editor saves (`formwork_ops::DocumentEdit`); a key left out stays as it is. */
export interface DocumentEdit {
  /** The whole history; an empty one removes the key. */
  history?: HistoryEntry[];
  /** The authors, one per item. */
  author?: string[];
  toc?: boolean;
  /** The `hash` of the form the edit was made from: a file changed since is left as it is, and the edit fails (ENC-06). */
  expected?: string;
}

/** A non-fatal problem, identified by its pitfall ID. */
export interface Warning {
  id: string;
  /** The catalog key of the message, e.g. `TPL-14.other-languages`. */
  key?: string;
  /** The explanation, in the UI language. */
  message: string;
  location: { line: number } | { paragraph: { part: string; index: number } } | null;
}

/** A value and the warnings raised while producing it. */
export interface Output<T> {
  value: T;
  warnings: Warning[];
}

/** What a conversion wrote (`formwork_ops::Converted`). */
export interface Converted {
  output: string;
  images: string[];
  review: string | null;
  profile: string;
  /** Language of the profile variant used, e.g. `fr`. */
  lang: string;
  input_updated: boolean;
  /** The PDF, when one was written. */
  pdf?: string;
  /** The engine that wrote the PDF, or beside `pdf_error` the one it was asked of (`auto`: Word, else LibreOffice, else ONLYOFFICE). */
  pdf_engine?: PdfMaker | "auto";
  /** Why the PDF asked for next to the document was not written; the document was (D18). */
  pdf_error?: PdfError;
  /** The web page, when one was written. */
  html?: string;
  /** The built-in theme used instead of a profile; `profile` is then empty. */
  theme?: string;
}

/** A PDF export that failed after the document was written (`formwork_ops::PdfError`, D18). */
export interface PdfError {
  /** The catalog key of the message, e.g. `unsupported.typst`. */
  key: string;
  /** The message, in the UI language. */
  message: string;
  /** What the engine or the system reported, else the message. */
  detail: string;
}

/** A PDF engine Formwork can drive (`formwork_pdf::Engine::id`). */
export type PdfEngine = "word" | "libreoffice" | "onlyoffice";

/** What made a PDF: an engine, or the theme (`formwork_ops::Converted::pdf_engine`). */
export type PdfMaker = PdfEngine | "theme";

/** An engine that makes a PDF from Word: `auto` is Word, else LibreOffice, else ONLYOFFICE. */
export type WordEngine = PdfEngine | "auto";

/** The PDF engine a conversion asks for (`formwork_core::profile::PdfEngine`): `theme` makes the PDF from the theme. */
export type PdfChoice = WordEngine | "theme";

/** What to convert (`formwork_ops::ConvertRequest`). Omitted parts take the ops defaults. */
export interface ConvertRequest {
  input: string;
  /** Names the document when one is asked for, else the PDF. */
  output?: string;
  /** Folder for the default outputs when `output` is not set; their names stay the default ones. */
  output_dir?: string;
  /** The formats to write; empty or omitted: the other document format. */
  to?: Format[];
  /** Omitted: the document's engine, else the variant's theme default, else the profile's, else auto. */
  pdf_engine?: PdfChoice;
  profile?: string;
  /** A built-in theme to convert with instead of a profile; never with `profile`. */
  theme?: string;
  /** Language of the profile variant; omitted: the document's, else the profile's default. */
  lang?: string;
  values?: Record<string, string>;
  allow_missing?: boolean;
  /** What to do when an output file exists; `fail` by default. */
  on_existing?: OnExisting;
  force?: boolean;
  write_back?: boolean;
  /** Skip every typography rule of the variant for this conversion; Markdown input only (PDF-10). */
  skip_typography?: boolean;
  /** Skip every layout rule of the variant for this conversion; Markdown input only (PDF-10). */
  skip_layout?: boolean;
  /** Formulas on or off for this conversion; `null` or omitted: the document's, then the profile's (MTH-01). Markdown input only. */
  math?: boolean | null;
  /** Mermaid diagrams on or off for this conversion, as `math` (MER-01). Markdown input only. */
  mermaid?: boolean | null;
}

/** What a conversion does when an output file exists (`formwork_ops::OnExisting`): `fail` makes the app ask. */
export type OnExisting = "fail" | "replace" | "keep_both";

/** The view of the Convert tab at start (`settings::StartView`). */
export type StartView = "advanced" | "simple";

/** The side of the folder column on the home page (`settings::ColumnSide`). */
export type ColumnSide = "left" | "right";

/** What the app does once a conversion is done (`settings::AfterConversion`). */
export type AfterConversion = "show_result" | "open_file" | "open_folder" | "nothing";

/** The app settings (`settings::Settings`); `null` is the default of each that may be unset. */
export interface Settings {
  /** Profile preselected when the document names none; `null` for `default`. */
  default_profile: string | null;
  /** `null` for auto: the document and the profile decide. */
  pdf_engine: PdfEngine | null;
  /** Folder the outputs go to; `null` for next to the input. */
  output_folder: string | null;
  /** The folder chosen last, kept while the outputs go next to the input. */
  chosen_folder: string | null;
  /** `null` to follow the OS. */
  language: Language | null;
  theme: Theme;
  /** The dark theme of the automatic theme. */
  dark_variant: DarkVariant;
  /** Interface size in percent: one of `UI_SCALES`. */
  ui_scale: number;
  start_view: StartView;
  folder_column: ColumnSide;
  /** How many recent files the home page lists. */
  recent_count: number;
  /** The formats checked at first on the work screen: `docx` stands for the document, and `pdf`. */
  default_formats: Format[];
  on_existing: OnExisting;
  after_conversion: AfterConversion;
  /** The organization whose profiles the lists show (D23): `null` for all, `""` for the profiles without one. */
  organization: string | null;
  /** Whether the app looks for a newer version a few seconds after it starts. */
  check_updates: boolean;
  /** Whether the font folders are checked against the ONLYOFFICE font list (PDF-16). */
  watch_fonts: boolean;
  /** The font folders watched besides the default ones of the OS. */
  font_folders: string[];
}

/** The settings and what loading them found (`settings::LoadedSettings`). */
export interface LoadedSettings {
  settings: Settings;
  /** The settings file. */
  file: string;
  /** The file could not be read: the defaults are in effect until the next change. */
  unreadable: boolean;
  /** The default profile the file names, which is not installed any more. */
  missing_profile: string | null;
  /** The folders the settings name that do not exist on this computer; they stay in the settings. */
  missing_folders: string[];
}

/** A PDF engine found on this computer (`commands::FoundEngine`). */
export interface FoundEngine {
  engine: PdfEngine;
  /** e.g. `16.89`, when the engine's files tell it. */
  version: string | null;
  /** What is wrong with the engine, in the UI language: ONLYOFFICE with a stale font list (PDF-16). */
  warning: string | null;
}

/** The PDF engines found on this computer (`commands::PdfEngines`). */
export interface PdfEngines {
  /** In the order `auto` tries them. */
  found: FoundEngine[];
  /** With no engine found, how to install LibreOffice, in the UI language. */
  install_help: string | null;
}

/** The profile folder, as Settings shows it (`commands::ProfilesFolder`). */
export interface ProfilesFolder {
  /** The folder in use, or the one `config.json` names when it cannot be reached. */
  dir: string;
  /** `FORMWORK_HOME` is set: the folder is shown, not changed. */
  fixed: boolean;
  /** Why the folder cannot be used, in the UI language. */
  problem: string | null;
}

/** What happens to the current profiles when the profile folder changes (`formwork_ops::FolderMode`). */
export type FolderMode = "use_as_is" | "copy" | "move";

/** For a profile id in both folders: mine replaces the other one, or the new folder keeps its own. */
export type FolderChoice = "replace" | "keep";

/** The outcome of a profile folder change (`formwork_ops::FolderChange`). */
export type FolderChange =
  | { status: "changed"; dir: string; copied: string[] }
  /** Both folders hold these ids: nothing changed until each has a choice. */
  | { status: "conflicts"; ids: string[] };

/** What failed: the window asks before retrying an existing output or profile (`ErrorKind`); a `cancelled` request was superseded by a newer one. */
export type ErrorKind = "output_exists" | "profile_exists" | "cancelled" | "other";

/** A failed command (`CommandError`). */
export interface CommandError {
  /** The engine message, in the UI language, with any technical detail last, under its label. */
  message: string;
  /** The message without its technical detail; only with a detail. */
  summary?: string;
  /** What a library, the OS or an engine reported, kept as it is; only with a detail. */
  detail?: string;
  kind: ErrorKind;
  /** The existing output file (`output_exists`) or profile id (`profile_exists`). */
  subject: string | null;
}

/** The OS language tag, e.g. `fr-FR`; empty when unknown. */
export const locale = () => invoke<string>("locale");

/** The screens a measuring tour visits (`FORMWORK_TOUR`); `null` in a normal run. */
export const tour = () => invoke<string | null>("tour");

/** Sets the language of the warnings and errors the commands return. */
export const setLanguage = (language: Language) => invoke<void>("set_language", { language });

/** The installed profiles and the built-in `default`, sorted by id, with PRF-01 for unreadable files. */
export const listProfiles = () => invoke<Output<ProfileFamily[]>>("list_profiles");

/** Whether a profile file is installed; the built-in `default` alone is not. */
export const isInstalled = (id: string) => invoke<boolean>("is_installed", { id });

/** A readable id or field key for a label (SPEC §10), e.g. `Rapport d'activité` → `rapport-activite`. */
export const slug = (text: string) => invoke<string>("slug", { text });

/** Detects the fields of a template; the proposed profile has an empty id, name and template. */
export const inspectTemplate = (file: string) =>
  invoke<Output<Profile>>("inspect_template", { file });

/** The language a variant made from a template file gets, e.g. `fr`; `und` when it states none. */
export const templateLanguage = (file: string) => invoke<string>("template_language", { file });

/** The places of a template file, each with the keys of `fields` that write there. */
export const templatePlaces = (file: string, fields: Record<string, ProfileField>) =>
  invoke<ProfilePlace[]>("template_places", { file, fields });

/** The places of an installed variant's template, each with the keys of `fields` that write there. */
export const profilePlaces = (id: string, lang: string, fields: Record<string, ProfileField>) =>
  invoke<ProfilePlace[]>("profile_places", { id, lang, fields });

/** What a style of a template formats (`formwork_ops::StyleKind`). */
export type StyleKind = "paragraph" | "character" | "table";

/** A style of a variant's Word template (`formwork_ops::TemplateStyle`). */
export interface TemplateStyle {
  id: string;
  /** The name Word shows, the one the profile's `styles` mapping holds. */
  name: string;
  kind: StyleKind;
  /** A style Word ships, not one the template's author made. */
  built_in: boolean;
}

/** The styles of an installed variant's Word template, in template order (TPL-15). */
export const templateStyles = (id: string, lang: string) =>
  invoke<TemplateStyle[]>("template_styles", { id, lang });

/** The fields and links being edited, and the properties to ask about (`formwork_ops::LinkQuery`). */
export interface LinkQuery {
  fields: Record<string, ProfileField>;
  linked: string[];
  names: string[];
}

/** Why a document property cannot be linked (TPL-40, `formwork_docx::LinkBlock`). */
export type LinkBlock =
  | { reason: "custom" | "no_field" }
  | { reason: "no_control"; key: string }
  | { reason: "control"; control: string };

/** Whether a document property can be linked to the places that show it (`formwork_docx::PropertyLink`). */
export interface PropertyLink {
  property: string;
  /** The variant links it, under this name or another of its names. */
  linked: boolean;
  /** Why it cannot be linked; `null` when it can. */
  blocked: LinkBlock | null;
}

/** Whether each property of `query` can be linked in a template file, for a profile not installed yet. */
export const templateLinks = (file: string, query: LinkQuery) =>
  invoke<PropertyLink[]>("template_links", { file, query });

/** Whether each property of `query` can be linked in the template of an installed variant. */
export const profileLinks = (id: string, lang: string, query: LinkQuery) =>
  invoke<PropertyLink[]>("profile_links", { id, lang, query });

/** What the template of an installed variant already does for each layout rule. */
export const templateLayout = (id: string, lang: string) =>
  invoke<LayoutReport>("template_layout", { id, lang });

/** The fields each variant's template suggests that no field uses yet: by language, then by key. */
export const profileSuggestions = (id: string) =>
  invoke<Record<string, Record<string, ProfileField>>>("profile_suggestions", { id });

/**
 * Installs a new profile started from the blank template, as edited, in one write: nothing
 * is installed when it fails. An empty name takes the id.
 */
export const saveBlankProfile = (family: ProfileFamily, force = false) =>
  invoke<ProfileFamily>("save_blank_profile", { family, force });

/** Installs a new profile: the variant edited after `inspectTemplate`, with its template file. */
export const saveNewProfile = (profile: Profile, file: string, info: FamilyInfo, force = false) =>
  invoke<Output<ProfileFamily>>("save_new_profile", { profile, file, info, force });

/** Saves an edited installed family; its variants keep their templates. */
export const saveProfile = (family: ProfileFamily) =>
  invoke<Output<ProfileFamily>>("save_profile", { family });

/** What adding a language did (`formwork_ops::AddedVariant`). */
export interface AddedVariant {
  family: ProfileFamily;
  /** With a template of its own: what became of the fields copied (TPL-22, TPL-20). */
  report?: TemplateReport;
}

/** Adds a language: a copy of the variant `copyFrom`, with the template `template` when given. */
export const addVariant = (id: string, lang: string, copyFrom: string, template?: string) =>
  invoke<Output<AddedVariant>>("add_variant", { id, lang, copyFrom, template });

/** Removes a language; the last one cannot be removed (PRF-04 when the default goes). */
export const removeVariant = (id: string, lang: string) =>
  invoke<Output<ProfileFamily>>("remove_variant", { id, lang });

/**
 * Gives a variant another template, reports the fields found, lost and new, and checks
 * the new template; the previous one is kept until accepted or restored. `dryRun` only
 * reports and checks.
 */
export const replaceTemplate = (id: string, lang: string, file: string, dryRun = false) =>
  invoke<Output<Replaced>>("replace_template", { id, lang, file, dryRun });

/**
 * Gives the variant `lang` the Word template of the language `from` (TPL-36), reported
 * and checked as a replace; the previous one is kept until accepted or restored. `dryRun`
 * only reports.
 */
export const copyTemplate = (id: string, lang: string, from: string, dryRun: boolean) =>
  invoke<Output<Replaced>>("copy_template", { id, lang, from, dryRun });

/** What a fixed text of a Word template belongs to (`formwork_core::template_text::TextPart`). */
export type TextPart = "cover" | "toc" | "version_table" | "header" | "footer";

/**
 * One fixed text of a variant's Word template (`formwork_core::template_text::TemplateText`):
 * a paragraph, each item that is not plain text a `{…}` token, a brace doubled.
 */
export interface TemplateText {
  /** Its part and rank, e.g. `document:12`, `footer1:0`; it stays across edits. */
  id: string;
  part: TextPart;
  text: string;
  /** The same paragraph in the variant's original; `null` when the original has none. */
  original: string | null;
  /** The paragraph style as the template stores its name. */
  style: string;
  /** What editing it also renames in the profile (TPL-35): `version_table.header` or `choice:<field key>`; absent when nothing. */
  renames?: string;
}

/** A new text for one fixed text, by id (`formwork_core::template_text::TextEdit`). */
export interface TextEdit {
  id: string;
  text: string;
}

/** What editing fixed texts did (`formwork_ops::EditedTexts`). */
export interface EditedTexts {
  /** The ids of the texts written. */
  changed: string[];
  /** Every fixed text, after the edit. */
  texts: TemplateText[];
  /** The saved family: a version table header or a checkbox label changes it (TPL-35). */
  profile: ProfileFamily;
}

/** The fixed texts of a variant's Word template: cover, TOC title, version table header, headers, footers. */
export const templateTexts = (id: string, lang: string) => invoke<TemplateText[]>("template_texts", { id, lang });

/** Writes new fixed texts into a variant's Word template and saves the profile at once (TPL-31 to TPL-35). */
export const editTemplateTexts = (id: string, lang: string, edits: TextEdit[]) =>
  invoke<Output<EditedTexts>>("edit_template_texts", { id, lang, edits });

/** Checks the Word template of a variant (TPL-23). */
export const checkTemplate = (id: string, lang: string) => invoke<TemplateCheck>("check_template", { id, lang });

/** Repairs the broken SharePoint properties part in a variant's stored template (TPL-39); whether it changed. */
export const repairTemplate = (id: string, lang: string) => invoke<boolean>("repair_template", { id, lang });

/** The languages of a profile whose new template is not accepted yet. */
export const pendingTemplates = (id: string) => invoke<string[]>("pending_templates", { id });

/** Keeps the new template of a variant: its previous one is deleted. */
export const acceptTemplate = (id: string, lang: string) => invoke<void>("accept_template", { id, lang });

/** Goes back to the template, fields and settings a variant had before its last replace. */
export const restoreTemplate = (id: string, lang: string) =>
  invoke<Output<ProfileFamily>>("restore_template", { id, lang });

/**
 * Bakes the layout rules of a variant into its template (L5): with `dryRun`, only
 * reports; with `out`, a file chosen in the save dialog, writes the fixed template there
 * and installs nothing; otherwise installs it, and the baked rules leave the variant.
 */
export const bakeTemplate = (
  id: string,
  lang: string,
  request: BakeRequest,
  target: { dryRun: true } | { out: string } | { install: true },
) =>
  invoke<Output<BakeOutcome>>("bake_template", {
    id,
    lang,
    layout: request.layout,
    pageNumbers: request.pageNumbers,
    align: request.align,
    dryRun: "dryRun" in target,
    out: "out" in target ? target.out : null,
  });

/**
 * Writes a variant's template to a file chosen in the save dialog, which already asked:
 * the file as the user gave it (`original`), else the marked copy the profile works with.
 */
export const exportTemplate = (id: string, lang: string, out: string, original = false) =>
  invoke<Output<null>>("export_template", { id, lang, original, out });

/** What happened to a variant's previews when its template was marked. */
export type PreviewsAfterMark = "none" | "kept" | "stale";

/** What marking the fields of a variant did (`formwork_ops::MarkReport`). */
export interface MarkReport {
  lang: string;
  /** The keys of the fields now marked in the template, in mapping order. */
  marked: string[];
  /** The template changed; false when it was marked already. */
  changed: boolean;
  /** The template as it was became the variant's original. */
  original_stored: boolean;
  previews: PreviewsAfterMark;
}

/** Marks the fields of a variant in its template (`dryRun`: only tells what would be). */
export const markTemplate = (id: string, lang: string, dryRun: boolean) =>
  invoke<Output<MarkReport>>("mark_template", { id, lang, dryRun });

/**
 * Writes a profile to a `.formwork-profile` file chosen in the save dialog. An existing
 * file is replaced: the native save dialog already asked.
 */
export const exportProfile = (id: string, out: string) =>
  invoke<Output<null>>("export_profile", { id, out, force: true });

/** Writes a copy of a variant's template to the Formwork cache, to open in Word; returns its path. */
export const templateCopy = (id: string, lang: string) =>
  invoke<string>("template_copy", { id, lang });

/** Deletes an installed profile; removing `default` brings the built-in one back. */
export const removeProfile = (id: string) => invoke<void>("remove_profile", { id });

/** The profiles of a `.formwork-profiles` bundle or a `.formwork-profile` file, new or installed. */
export const readBundle = (file: string) => invoke<Output<BundleEntry[]>>("read_bundle", { file });

/** Installs the profiles of a bundle; an installed id follows its choice, else is left out. */
export const importProfiles = (file: string, choices: Record<string, ImportChoice>) =>
  invoke<Output<ImportedProfile[]>>("import_profiles", { file, choices });

/** The preview images of a variant, and whether they are stale; `null` when it has none. */
export const profilePreviews = (id: string, lang: string) =>
  invoke<Output<Preview | null>>("profile_previews", { id, lang });

/** Renders the preview images of a variant through Word or LibreOffice; takes seconds. */
export const renderPreview = (id: string, lang: string, engine: PdfEngine | null) =>
  invoke<Output<Preview>>("render_preview", { id, lang, engine });

/** The output name, without extension, that the variant `lang` of `family` gives these values; `null` without one. */
export const outputNamePreview = (family: ProfileFamily, lang: string, values: Record<string, string>) =>
  invoke<string | null>("output_name_preview", { family, lang, values });

/** An ISO date written with a date format in the language `lang`. */
export const dateExample = (date: string, format: string, lang: string) =>
  invoke<Output<string>>("date_example", { date, format, lang });

/** `text` as the typography record of a variant in the language `lang` writes it. */
export const typesetSample = (typography: Typography, lang: string, text: string) =>
  invoke<Output<string>>("typeset_sample", { typography, lang, text });

/** The typography record with every rule at the default of the language `lang`. */
export const typographyDefaults = (lang: string) =>
  invoke<Required<Omit<Typography, "enabled">>>("typography_defaults", { lang });

// The theme part of a profile (themes.rs).

/** A built-in theme as the gallery shows it, with the look its unset settings take (`themes::CatalogTheme`). */
export interface CatalogTheme {
  id: string;
  /** In the UI language. */
  name: string;
  purpose: string;
  accent: string;
  text_font: string;
  headings_font: string;
  code_font: string;
  cover: boolean;
  numbering: boolean;
  toc: TocShow;
  toc_depth: number;
}

/** The built-in themes, the default first, and the shipped font families (`themes::ThemeCatalog`). */
export interface ThemeCatalog {
  themes: CatalogTheme[];
  fonts: string[];
}

/** A file of the theme part that `setThemeFile` sets (`formwork_ops::ThemeSlot`). */
export type ThemeSlot = "logo" | "typst" | "css";

/** The built-in themes and the shipped font families. */
export const themeCatalog = () => invoke<ThemeCatalog>("theme_catalog");

/** The font families installed on this computer, sorted; read on each call. */
export const systemFonts = (refresh = false) => invoke<string[]>("system_fonts", { refresh });

/**
 * The thumbnails of the preview pages `files` (pages 2 and later, which a preview made
 * with only the first page's thumbnail), made on the host when a preview opens.
 */
export const pageThumbnails = (files: string[]) => invoke<string[]>("page_thumbnails", { files });

/** The family a new profile started from the built-in theme `base` would have, not installed. */
export const themeProfileDraft = (base: string, langs: string[]) =>
  invoke<ProfileFamily>("theme_profile_draft", { base, langs });

/** Installs a new profile started from a theme, as edited. An installed id is replaced only with `force`. */
export const saveThemeProfile = (family: ProfileFamily, force = false) =>
  invoke<Output<ProfileFamily>>("save_theme_profile", { family, force });

/** Adds a theme part started from the built-in theme `base`, or gives the theme part that base; saved at once. */
export const setTheme = (id: string, base: string) =>
  invoke<Output<ProfileFamily>>("set_theme", { id, base });

/** Removes the theme part; refused while a language has no Word template. Saved at once. */
export const removeTheme = (id: string) => invoke<Output<ProfileFamily>>("remove_theme", { id });

/** Puts a file into the theme part as its logo, custom Typst or CSS; `null` removes it. Saved at once. */
export const setThemeFile = (id: string, slot: ThemeSlot, file: string | null) =>
  invoke<Output<ProfileFamily>>("set_theme_file", { id, slot, file });

/** Writes the theme record, its files and starter custom files into `folder`; returns the paths written. */
export const exportTheme = (id: string, folder: string) => invoke<string[]>("export_theme", { id, folder });

/** A theme word with its text and where the text comes from (`formwork_docx::theme::words::WordRow`). */
export interface WordRow {
  /** The word key, e.g. `contents`. */
  key: string;
  text: string;
  /** `built-in`, or `english` for a language without built-in words (SMP-19). */
  source: "profile" | "built-in" | "english";
}

/** The built-in theme words of the language `lang`, in the order of the 26 keys. */
export const builtInWords = (lang: string) => invoke<WordRow[]>("built_in_words", { lang });

/** Adds a language without a Word template, a copy of the variant `copyFrom`; saved at once. */
export const addThemeVariant = (id: string, lang: string, copyFrom: string) =>
  invoke<Output<ProfileFamily>>("add_theme_variant", { id, lang, copyFrom });

/** The theme pages of the variant `lang` of the profile as edited, as PNG files; from the cache when unchanged. */
export const themePreview = (family: ProfileFamily, lang: string) =>
  invoke<Output<Preview>>("theme_preview", { family, lang });

/** The first theme page of each built-in theme in the language `lang`, by theme id. */
export const themeGallery = (lang: string) => invoke<[string, string][]>("theme_gallery", { lang });

/** The sample web page of the variant `lang` of the profile as edited: a file for the sandboxed frame. */
export const themePage = (family: ProfileFamily, lang: string) =>
  invoke<Output<string>>("theme_page", { family, lang });

/** The logo of an installed profile's theme as a file the window can show; `null` without one. */
export const themeLogo = (id: string) => invoke<string | null>("theme_logo", { id });

/** The metadata form of a Markdown file, for `profile` or the document's profile, in the variant `lang` or the document's. */
export const form = (input: string, profile?: string, lang?: string) =>
  invoke<Form>("form", { input, profile, lang });

/** The warnings `formwork check` gives a Markdown file, each with its line when it has one. */
export const checkFile = (input: string) => invoke<Warning[]>("check_file", { input });

/** Gives a Markdown file its next version with a history entry (`formwork version bump`): the new version. */
export const bumpVersion = (input: string, request: BumpRequest) =>
  invoke<Output<string>>("bump_version", { input, request });

/** Sets the history, the authors or `toc` of a Markdown file, keeping the rest as written (FMT-09). */
export const editDocument = (input: string, edit: DocumentEdit) =>
  invoke<Output<null>>("edit_document", { input, edit });

/** What a document asks of its conversion (`formwork_ops::DocumentChoice`). */
export interface DocumentChoice {
  /** The profile it names, installed or not. */
  profile: string | null;
  /** The built-in theme its front matter names (`formwork: theme`); Markdown only. */
  theme: string | null;
  /** Where its front matter asks the PDF to come from (`formwork: pdf`, `pdf_engine`); Markdown only. */
  pdf: "word" | "theme" | null;
  /** The Word engine its front matter names (`formwork: pdf_engine`); Markdown only. */
  pdf_engine: WordEngine | null;
  /** Formulas on or off (`formwork: math`); Markdown only. */
  math: boolean | null;
  /** Mermaid diagrams on or off (`formwork: mermaid`); Markdown only. */
  mermaid: boolean | null;
}

/** The profile, built-in theme and PDF source a document asks for. */
export const documentChoice = (input: string) => invoke<DocumentChoice>("document_choice", { input });

/** Where the language of a document comes from (`formwork_ops::LanguageSource`), most reliable first. */
export type LanguageSource = "front_matter" | "variant" | "proofing" | "guess";

/** The language of a document (`formwork_ops::DetectedLanguage`). */
export interface DetectedLanguage {
  /** e.g. `fr-FR` as a front matter writes it, or `fr`. */
  lang: string;
  /** `guess` comes from the text and may be wrong. */
  source: LanguageSource;
}

/** The language of a `.md` or `.docx` file; `null` when nothing tells. */
export const detectLanguage = (input: string) =>
  invoke<DetectedLanguage | null>("detect_language", { input });

/** An output file a conversion would write over (`commands::ExistingOutput`). */
export interface ExistingOutput {
  path: string;
  /** Last modified, in milliseconds since 1970, when the OS tells. */
  modified: number | null;
}

/** The files `convert` would write for `request` that exist already, the document first. */
export const existingOutputs = (request: ConvertRequest) =>
  invoke<ExistingOutput[]>("existing_outputs", { request });

/**
 * Exports the PDF of a DOCX of the last conversion (D18): next to it, or in `outputDir`
 * under the same name.
 */
export const exportPdf = (docx: string, engine?: WordEngine, onExisting?: OnExisting, outputDir?: string) =>
  invoke<Output<Converted>>("export_pdf", { docx, engine, onExisting, outputDir });

/** The files `convert` would write for `request`: the document, then the PDF, then the web page. */
export const outputPaths = (request: ConvertRequest) =>
  invoke<string[]>("output_paths", { request });

/** Converts a file and writes the result. */
export const convert = (request: ConvertRequest) =>
  invoke<Output<Converted>>("convert", { request });

/**
 * Makes the theme PDF of a Markdown file of a conversion apart (D18): `request` as the
 * conversion asked it, with `output` naming the PDF.
 */
export const exportThemePdf = (request: ConvertRequest) =>
  invoke<Output<Converted>>("export_theme_pdf", { request });

/** A built-in theme (`commands::BuiltInThemeInfo`): a look to convert with instead of a profile. */
export interface BuiltInTheme {
  id: string;
  /** In the language asked for. */
  name: string;
  /** What it is for, in the language asked for. */
  purpose: string;
}

/** The built-in themes, the default first, named in `language`. */
export const builtInThemes = (language: Language) => invoke<BuiltInTheme[]>("built_in_themes", { language });

/** Opens a file of the last conversion, or the last template written, with its default app. */
export const openPath = (path: string) => invoke<void>("open_path", { path });

/** Shows a file in the OS file manager. */
export const revealPath = (path: string) => invoke<void>("reveal_path", { path });

/** Writes the Markdown starter of a profile variant to `out`, replacing a file there; returns its path. */
export const newDocument = (id: string, lang: string, out: string) =>
  invoke<Output<string>>("new_document", { id, lang, out });

/** The app settings from `settings.json` in the Formwork folder. */
export const settings = () => invoke<LoadedSettings>("settings");

/** Saves the app settings, replacing the file. */
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });

/** The font folders of this OS that the font watch always includes. */
export const defaultFontFolders = () => invoke<string[]>("default_font_folders");

/** The PDF engines found on this computer with their versions, looked up again on each call. */
export const detectPdfEngines = () => invoke<PdfEngines>("detect_pdf_engines");

/** The version of the app, e.g. `3.0.0`. */
export const appVersion = () => invoke<string>("app_version");

/** A newer version of Formwork (`updates::UpdateOffer`). */
export interface UpdateOffer {
  /** The new version, e.g. `4.6.1`. */
  version: string;
  /** Its release page, which says what is new. */
  notes_url: string;
  /** Whether the app installs it; else (Linux) the banner links to the release page. */
  installs: boolean;
}

/** Why an update failed (`updates::UpdateFailure`): `permission` when the app could not replace itself. */
export interface UpdateFailure {
  kind: "permission" | "other";
  /** What the updater reported, in English. */
  message: string;
}

/** Asks GitHub for the latest release: the newer version, or `null` when this one is the latest. */
export const checkUpdate = () => invoke<UpdateOffer | null>("check_update");

/**
 * A step of "Install and restart" (`updates::InstallStep`): the download, with its bytes
 * out of `total` when the server gives the size, then the install.
 */
export type InstallStep = { step: "download"; received: number; total: number | null } | { step: "install" };

/** Installs the version the last check found and restarts the app; `onStep` follows it. */
export function installUpdate(onStep: (step: InstallStep) => void): Promise<void> {
  const channel = new Channel<InstallStep>();
  channel.onmessage = onStep;
  return invoke<void>("install_update", { onStep: channel });
}

/** This start follows an update (`update_note::UpdateNote`). */
export interface UpdateNote {
  /** The version now running. */
  version: string;
  /** The version that ran before; `null` after 4.7.0, which did not record it. */
  previous: string | null;
}

/**
 * The note of an update, once per start, or `null`: with a note, the window comes to the
 * front. Never during a tour.
 */
export const updateNote = () => invoke<UpdateNote | null>("update_note");

/** Opens the release page of `version` in the browser. */
export const openReleasePage = (version: string) => invoke<void>("open_release_page", { version });

/**
 * Writes the settings in effect to a file chosen in the save dialog. An existing file is
 * replaced: the native save dialog already asked.
 */
export const exportSettings = (out: string) => invoke<void>("export_settings", { out, force: true });

/** Replaces the settings with those of an exported file. */
export const importSettings = (from: string) => invoke<LoadedSettings>("import_settings", { from });

/** Puts every setting back to its default; profiles, profile folder and history stay. */
export const resetSettings = () => invoke<LoadedSettings>("reset_settings");

/** The profile folder in use. */
export const profilesFolder = () => invoke<ProfilesFolder>("profiles_folder");

/** The ids of the profiles installed in `dir`, or in the profile folder in use. */
export const installedProfiles = (dir?: string) => invoke<string[]>("installed_profiles", { dir });

/**
 * Changes the profile folder (`null`: the default one), with the current profiles used as
 * they are, copied or moved. Ids in both folders need a choice each, else nothing changes.
 */
export const changeProfilesDir = (
  dir: string | null,
  mode: FolderMode,
  choices: Record<string, FolderChoice> = {},
) => invoke<Output<FolderChange>>("change_profiles_dir", { dir, mode, choices });

/** Shows the profile folder in the OS file manager. */
export const openProfilesDir = () => invoke<void>("open_profiles_dir");

/**
 * Writes every installed profile to a `.formwork-profiles` bundle chosen in the save
 * dialog. An existing file is replaced: the native save dialog already asked.
 */
export const exportAllProfiles = (out: string) =>
  invoke<Output<string[]>>("export_all_profiles", { out, force: true });

/** Deletes every installed profile; the built-in `default` stays. Returns the ids deleted. */
export const removeAllProfiles = () => invoke<string[]>("remove_all_profiles");

// The home page: the conversion history and the pinned folders (history.rs, pinned.rs).

/** Where a converted file stands against its last conversion (`history::Status`). */
export type FileStatus = "up_to_date" | "modified" | "missing";

/** The last conversion of a file (`history::Recent`). */
export interface Conversion {
  input: string;
  /** When, in milliseconds since the Unix epoch. */
  time: number;
  profile: string;
  /** Language of the profile variant used, e.g. `fr`. */
  lang: string;
  /** The formats asked for: the document format first, then PDF, then the web page. */
  formats: Format[];
  /** The document written, else the PDF, else the web page. */
  output: string;
  pdf: string | null;
  review: string | null;
  /** The web page, when one was written. */
  html?: string;
  /** What made the PDF, or was to make the PDF that failed. */
  pdf_engine?: PdfMaker | "auto";
  /** The built-in theme used instead of a profile; `profile` is then empty. */
  theme?: string;
  /** The field values the conversion was given, for a theme PDF made again. */
  values?: Record<string, string>;
  /** The conversion ran with required fields left empty. */
  allow_missing?: boolean;
  /** The catalog key of the error of a PDF asked for that failed (D18), until a PDF is made. */
  pdf_error?: string;
  status: FileStatus;
  /** The files written that still exist. */
  existing: string[];
}

/** How many conversions used a profile (`history::ProfileUse`). */
export interface ProfileUse {
  profile: string;
  count: number;
}

/** The profile of a pinned folder and the language of its variant (`pinned::FolderProfile`). */
export interface FolderProfile {
  /** The profile id, or with `theme` a built-in theme id. */
  id: string;
  /** `null`: the document's language, else the profile's default. */
  lang: string | null;
  /** `id` names a built-in theme, which converts instead of a profile. */
  theme?: boolean;
}

/** Where the files converted from a pinned folder go (`pinned::FolderOutput`). */
export type FolderOutput = { kind: "beside" } | { kind: "general" } | { kind: "folder"; path: string };

/** A folder pinned to the home page (`pinned::PinnedFolder`). */
export interface PinnedFolder {
  path: string;
  /** `null`: the default profile. */
  profile: FolderProfile | null;
  output: FolderOutput;
}

/** Whether a folder can be read (`pinned::Access`). */
export type FolderAccess = "available" | "unreachable" | "denied";

/** A pinned folder as the folder column shows it (`pinned::FolderState`). */
export interface FolderState {
  path: string;
  access: FolderAccess;
  /** The `.md` and `.docx` files at its top level. */
  files: number;
  /** The files under it modified since their last conversion. */
  modified: number;
}

/** A subfolder or a Markdown or Word file of a pinned folder (`pinned::Item`). */
export interface FolderItem {
  name: string;
  path: string;
  folder: boolean;
  /** Last modified, in milliseconds since the Unix epoch. */
  modified: number | null;
  /** The last conversion in the history; `null` if never converted in the app. */
  conversion: Conversion | null;
  /** The file whose last conversion wrote this one, e.g. the Markdown of a DOCX. */
  source: string | null;
}

/** One level of a pinned folder (`pinned::Listing`). */
export interface Listing {
  access: FolderAccess;
  items: FolderItem[];
}

/** What a file says about itself (`formwork_ops::DocumentSummary`). */
export interface DocumentSummary {
  title: string | null;
  author: string[];
  date: string | null;
  version: string | null;
  profile: string | null;
  lang: { lang: string; source: LanguageSource } | null;
  /** Every front matter key that holds a text, with its text, lists joined with `, `. */
  fields: Record<string, string>;
}

/** The last conversion of the `limit` files converted last, newest first. */
export const recentFiles = (limit: number) => invoke<Conversion[]>("recent_files", { limit });

/** How many conversions used each profile, most used first. */
export const mostUsedProfiles = () => invoke<ProfileUse[]>("most_used_profiles");

/** Removes every conversion of `input` from the history. */
export const forgetFile = (input: string) => invoke<void>("forget_file", { input });

/** Moves the conversions of `from` to the file now at `to`. */
export const relocateFile = (from: string, to: string) => invoke<void>("relocate_file", { from, to });

/** Empties the history; the files stay on disk. */
export const clearHistory = () => invoke<void>("clear_history");

/** The pinned folders, in the order of the column. */
export const pinnedFolders = () => invoke<PinnedFolder[]>("pinned_folders");

/** Replaces the pinned folders. */
export const savePinnedFolders = (folders: PinnedFolder[]) =>
  invoke<void>("save_pinned_folders", { folders });

/** The state of each pinned folder, for the column badges. */
export const pinnedStates = () => invoke<FolderState[]>("pinned_states");

/** What the home page shows, read at once: the four lists of the window focus. */
export interface HomeSnapshot {
  recents: Conversion[];
  uses: ProfileUse[];
  folders: PinnedFolder[];
  states: FolderState[];
}

/** The recent files, the most used profiles, the pinned folders and their states, from one read. */
export const homeSnapshot = (limit: number) => invoke<HomeSnapshot>("home_snapshot", { limit });

/** One level of a pinned folder or of a folder inside one. */
export const listFolder = (dir: string) => invoke<Listing>("list_folder", { dir });

/** The title, author, date, profile and language a Markdown or Word file gives. */
export const documentSummary = (path: string) => invoke<DocumentSummary>("document_summary", { path });

/** Whether `path` is a folder. */
export const isFolder = (path: string) => invoke<boolean>("is_folder", { path });

// Live changes (src-tauri/src/watch.rs): what the CLI, the MCP server or another window
// wrote while the app runs.

/** The profiles whose package changed (`watch:profiles`); empty for all of them. */
export interface ProfilesChanged {
  ids: string[];
}

/** A variant whose cached preview images changed; `lang` is `null` for every language. */
export interface PreviewChange {
  id: string;
  lang: string | null;
}

/** The variants whose cached preview images changed (`watch:previews`); empty for all of them. */
export interface PreviewsChanged {
  previews: PreviewChange[];
}

/** Calls `handler` on each change of the profile folder made outside the app. */
export const onProfilesChanged = (handler: (change: ProfilesChanged) => void): Promise<UnlistenFn> =>
  listen<ProfilesChanged>("watch:profiles", (event) => handler(event.payload));

/** Calls `handler` on each change of the preview cache made outside the app. */
export const onPreviewsChanged = (handler: (change: PreviewsChanged) => void): Promise<UnlistenFn> =>
  listen<PreviewsChanged>("watch:previews", (event) => handler(event.payload));

/** The open file changed on disk (`watch:file`). */
export interface FileChanged {
  path: string;
  /** It is still there: written or replaced, not removed. */
  exists: boolean;
}

/** Calls `handler` on each change of the pinned folders made outside the app. */
export const onPinnedChanged = (handler: () => void): Promise<UnlistenFn> =>
  listen("watch:pinned", () => handler());

/** Calls `handler` on each change of the file watched with `watchOpenFile`. */
export const onFileChanged = (handler: (change: FileChanged) => void): Promise<UnlistenFn> =>
  listen<FileChanged>("watch:file", (event) => handler(event.payload));

/** Watches the file open on the work screen, `null` when none is open. */
export const watchOpenFile = (path: string | null) => invoke<void>("watch_open_file", { path });

/** The handlers of `onFocusBack`, all served by one pair of listeners. */
const focusHandlers = new Set<() => void>();
/** The listeners behind `focusHandlers`, while any handler is registered. */
let focusListeners: Promise<UnlistenFn> | null = null;

/** Starts the one pair of listeners that calls every focus-back handler. */
async function listenForFocusBack(): Promise<UnlistenFn> {
  let blurred = false;
  const back = () => {
    if (!blurred) return;
    blurred = false;
    for (const handler of [...focusHandlers]) handler();
  };
  const stopFocus = await getCurrentWindow().onFocusChanged(({ payload: focus }) => {
    if (!focus) blurred = true;
    else back();
  });
  const stopResumed = await listen("watch:resumed", back);
  return () => {
    stopFocus();
    stopResumed();
  };
}

/**
 * Calls `handler` each time the window gets the focus back after losing it, or shows again
 * after the watch stopped (`watch:resumed`, Windows): once when both happen. Every handler
 * shares one pair of listeners, which stop with the last handler.
 */
export async function onFocusBack(handler: () => void): Promise<UnlistenFn> {
  focusHandlers.add(handler);
  focusListeners ??= listenForFocusBack();
  const listeners = focusListeners;
  try {
    await listeners;
  } catch (error) {
    focusHandlers.delete(handler);
    if (focusHandlers.size === 0 && focusListeners === listeners) focusListeners = null;
    throw error;
  }
  return () => {
    focusHandlers.delete(handler);
    if (focusHandlers.size > 0 || focusListeners !== listeners) return;
    focusListeners = null;
    void listeners.then((stop) => stop());
  };
}

/** A rejected command as a `CommandError`; any other error is of kind `other`. */
export function commandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as CommandError;
  }
  const message =
    typeof error === "object" && error !== null && "message" in error
      ? String((error as { message: unknown }).message)
      : String(error);
  return { message, kind: "other", subject: null };
}
