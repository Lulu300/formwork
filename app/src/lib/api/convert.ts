// Commands that convert a document and open what was written.

import { invoke } from "@tauri-apps/api/core";

import type { Format } from "../convert";
import type { Language } from "../i18n";
import type { Output } from "./results";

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
