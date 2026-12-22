// The data of a profile: its fields, typography, variants and theme record.

import type { Layout, PageNumbers } from "./layout";

/**
 * The default value of a field (D8), used only when the document has no value: a fixed
 * text, or for a date field the day of the conversion or the day the input file was last
 * modified.
 */
type FieldDefault = string | { date: "conversion" | "file" };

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
type PageSize = "a4" | "letter";

/** The colours of a theme web page; `auto` follows the reader's system. */
type ColorScheme = "auto" | "light" | "dark";

/** Where the fonts of a theme web page come from: inside the file, or the reader's own. */
type HtmlFonts = "embed" | "system";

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
