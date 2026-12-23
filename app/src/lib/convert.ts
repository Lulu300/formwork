// Work screen logic that does not touch the UI: input and output types, PDF sources, the
// output folder, stale answers, result files and paths. The entry point `openFile` opens a
// file in the Convert tab.

import type { Converted, ConvertRequest, PdfChoice, PdfEngine, PdfMaker, WordEngine } from "./api/convert";
import type { FormField } from "./api/documents";
import type { FolderOutput } from "./api/home";
import type { ProfileFamily, Variant } from "./api/profile";
import { hasTheme, hasWord, type Parts } from "./parts";

export { type OpenOptions, openFile, reconvertFile } from "./work.svelte";

/** A document format the app converts between. */
export type DocumentFormat = "md" | "docx";

/** A format the app writes (`formwork_ops::Format`): a document format, PDF, or the web page. */
export type Format = DocumentFormat | "pdf" | "html";

/** The format of a file from its extension, as `formwork-ops` reads it; `null` for other files. */
export function inputFormat(path: string): DocumentFormat | null {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  // A leading dot starts a hidden file name, not an extension.
  const extension = dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
  if (extension === "md" || extension === "markdown") return "md";
  if (extension === "docx" || extension === "docm") return "docx";
  return null;
}

/** The document format a file converts to: Markdown gives a Word document, and the other way round. */
export function outputFormat(input: DocumentFormat): DocumentFormat {
  return input === "md" ? "docx" : "md";
}

/** Every extension the app accepts as input. */
export const INPUT_EXTENSIONS = ["md", "markdown", "docx", "docm"];

/** The output check boxes: the other document format, PDF, and the web page. */
export interface Outputs {
  document: boolean;
  pdf: boolean;
  html: boolean;
}

/** Whether any box of `outputs` is checked. */
const anyChecked = (outputs: Outputs) => outputs.document || outputs.pdf || outputs.html;

/**
 * The outputs a conversion can write: from Markdown, the Word document when the
 * variant has a Word template, a PDF (from the template or the theme), and the web page
 * when it has a theme; from a Word input, Markdown and PDF.
 */
export function allowedOutputs(input: DocumentFormat, parts: Parts): Outputs {
  if (input === "docx") return { document: true, pdf: true, html: false };
  return { document: hasWord(parts), pdf: true, html: hasTheme(parts) };
}

/**
 * The boxes the formats `formats` ask for: Settings `default_formats`, where `docx` stands
 * for the document, or those of "Convert again". The variant may not allow them all
 * (`allowedOnly`).
 */
export function wantedOutputs(formats: Format[]): Outputs {
  return {
    document: formats.includes("docx") || formats.includes("md"),
    pdf: formats.includes("pdf"),
    html: formats.includes("html"),
  };
}

/**
 * The `wanted` boxes the variant allows, e.g. after a change to a language without a Word
 * template; PDF when none is left, since every variant gives one.
 */
export function allowedOnly(wanted: Outputs, allowed: Outputs): Outputs {
  const shown = {
    document: wanted.document && allowed.document,
    pdf: wanted.pdf && allowed.pdf,
    html: wanted.html && allowed.html,
  };
  return anyChecked(shown) ? shown : { document: false, pdf: true, html: false };
}

/** `outputs` with one box changed; unchecking the last checked box changes nothing. */
export function toggleOutput(outputs: Outputs, box: keyof Outputs, checked: boolean): Outputs {
  const next = { ...outputs, [box]: checked };
  return anyChecked(next) ? next : outputs;
}

/**
 * The boxes the user wants once one shown box changed: the shown ones for the boxes the
 * variant allows, and the earlier wish for the others, so that Word comes back with a
 * language that has a Word template (SPEC §14).
 */
export function toggleWanted(wanted: Outputs, allowed: Outputs, box: keyof Outputs, checked: boolean): Outputs {
  const shown = allowedOnly(wanted, allowed);
  const next = toggleOutput(shown, box, checked);
  if (next === shown) return wanted;
  const pick = (key: keyof Outputs) => (allowed[key] ? next[key] : wanted[key]);
  return { document: pick("document"), pdf: pick("pdf"), html: pick("html") };
}

/** Whether the conversion of `outputs` makes a theme output: the web page, or a PDF from the theme. */
export function makesThemeOutput(outputs: Outputs, source: PdfSource): boolean {
  return outputs.html || (outputs.pdf && source === "theme");
}

/**
 * The form fields a conversion uses: every field when it makes a theme output,
 * else only those that fill the Word document.
 */
export function usedFields(fields: FormField[], theme: boolean): FormField[] {
  return theme ? fields : fields.filter((field) => field.word);
}

/**
 * What the PDF source of the work screen was set for: the profile or built-in theme, the
 * language and what that language can produce. When it changes, the source goes back to
 * its default; `known` is false until the profile list is read.
 */
export function pdfSourceKey(profile: { id: string; lang: string; theme?: boolean }, parts: Parts, known: boolean): string {
  return `${profile.theme ? "theme:" : ""}${profile.id}/${profile.lang}/${parts}${known ? "" : "?"}`;
}

/** The formats the conversion writes for `outputs`: the document first, then the PDF, then the web page. */
export function outputFormats(input: DocumentFormat, outputs: Outputs): Format[] {
  const formats: Format[] = [];
  if (outputs.document) formats.push(outputFormat(input));
  if (outputs.pdf) formats.push("pdf");
  if (outputs.html) formats.push("html");
  return formats;
}

/** Where the PDF of a Markdown conversion comes from: the Word template, or the theme. */
export type PdfSource = "word" | "theme";

/**
 * The PDF source a variant starts with: the theme when it has no Word template; with both
 * parts, the one the document asks for (`formwork: pdf`), else the theme when the
 * variant's `theme: { pdf: default }` says so, else the Word template.
 */
export function defaultPdfSource(parts: Parts, variant?: Variant, asked?: PdfSource | null): PdfSource {
  if (!hasWord(parts)) return "theme";
  if (!hasTheme(parts)) return "word";
  return asked ?? (variant?.theme?.pdf === "default" ? "theme" : "word");
}

/**
 * Whether a key of the document or the variant would make the PDF from the theme when the
 * conversion names no engine: the document's `formwork: pdf: theme`, or the variant's
 * `theme: { pdf: default }` unless the document's `formwork: pdf: word` sets it aside. No
 * other key can (PRF-09, FMT-12).
 */
export function themeKey(variant: Variant | undefined, asked: PdfSource | null): boolean {
  return asked === "theme" || (asked !== "word" && variant?.theme?.pdf === "default");
}

/**
 * The `pdf_engine` a conversion asks for, with the CLI's precedence, so that what the
 * screen shows is what runs: `theme` for a PDF from the theme. For a PDF from Word, the
 * Settings engine when the user chose one; else nothing, so that the document's and the
 * profile's `pdf_engine` apply as in 4.0, unless a theme key (`themeKey`) would then win:
 * against it, the document's Word engine, else the variant's, else `auto` (Word, else
 * LibreOffice), never the theme.
 */
export function pdfChoice(
  source: PdfSource,
  settingsEngine: PdfEngine | null,
  theme: boolean,
  variant?: Variant,
  documentEngine?: WordEngine | null,
): PdfChoice | undefined {
  if (source === "theme") return "theme";
  if (settingsEngine) return settingsEngine;
  if (!theme) return undefined;
  const own = variant?.options.pdf_engine;
  return documentEngine ?? (own === "word" || own === "libreoffice" || own === "auto" ? own : "auto");
}

/**
 * The `pdf_engine` a request carries: `engine` when it writes a PDF, else none, so that a
 * PDF source left from unticked boxes never reaches a request without a PDF (PDF-10).
 */
export function requestEngine(outputs: Outputs, engine: PdfChoice | null | undefined): PdfChoice | undefined {
  return outputs.pdf ? (engine ?? undefined) : undefined;
}

/** A switch of one conversion: the profile's value (`default`), or on or off for this file. */
export type Switch = "default" | "on" | "off";

/**
 * What the options area of the work screen sets for one conversion. Nothing
 * set means the conversion as the profile and the document say it.
 */
export interface ConversionChoices {
  /** The PDF engine, `null` for the Settings, document and profile one. */
  engine: PdfChoice | null;
  /** Skip every layout rule (SPEC §6.1). */
  layoutOff: boolean;
  /** Skip every typography rule (SPEC §7.1). */
  typographyOff: boolean;
  math: Switch;
  mermaid: Switch;
  /** The output name or path; empty for the default names. */
  output: string;
}

const NO_CHOICES: ConversionChoices = {
  engine: null,
  layoutOff: false,
  typographyOff: false,
  math: "default",
  mermaid: "default",
  output: "",
};

/** The options of a newly chosen file: none set. */
export const freshChoices = (): ConversionChoices => ({ ...NO_CHOICES });

/**
 * What a switch does when the options leave it alone: the document's `formwork:` value
 * when its front matter sets one, else the profile's.
 */
export function switchDefault(document: boolean | null | undefined, profile: boolean): { on: boolean; fromDocument: boolean } {
  return document === null || document === undefined ? { on: profile, fromDocument: false } : { on: document, fromDocument: true };
}

/** How many options are set, for the closed area to say so. */
export function choicesSet(choices: ConversionChoices): number {
  return [
    choices.engine !== null,
    choices.layoutOff,
    choices.typographyOff,
    choices.math !== "default",
    choices.mermaid !== "default",
    choices.output.trim() !== "",
  ].filter(Boolean).length;
}

/** The extensions that name a format: a document may not take another format's. */
const FORMAT_EXTENSIONS = ["docx", "docm", "md", "markdown", "pdf", "html", "htm"];

/**
 * The extensions that fit the first output the name names (the document, else the PDF,
 * else the page), as the conversion checks them (`Plan::paths`).
 */
function outputExtensions(format: DocumentFormat, outputs: Outputs): string[] {
  if (outputs.document) return format === "md" ? ["docx"] : ["md", "markdown"];
  return outputs.pdf ? ["pdf"] : ["html", "htm"];
}

/**
 * The extensions that fit when the output name has another one, else `null`. With only a
 * document asked for, no extension or one that names no format fits too.
 */
export function wrongExtension(name: string, format: DocumentFormat, outputs: Outputs): string[] | null {
  const accepted = outputExtensions(format, outputs);
  const trimmed = name.trim();
  const extension = extensionOf(trimmed);
  const free = !outputs.pdf && !outputs.html && !FORMAT_EXTENSIONS.includes(extension);
  return !trimmed || free || accepted.includes(extension) ? null : accepted;
}

/** A name with no folder part is written in the output folder, not where the app runs. */
export function placedOutput(name: string, folder: string): string {
  if (/[\\/]/.test(name) || !folder) return name;
  return `${folder}${folder.includes("\\") && !folder.includes("/") ? "\\" : "/"}${name}`;
}

/**
 * The request fields the options set. The Markdown options go with a Markdown input
 * only, so that a Word input never gets the `PDF-10.options-unused` warning; the output
 * name goes with both, a bare name placed in `folder`. A value left at the default is not sent.
 */
export function choiceFields(
  choices: ConversionChoices,
  format: DocumentFormat,
  folder: string,
): Pick<ConvertRequest, "output" | "skip_layout" | "skip_typography" | "math" | "mermaid"> {
  const output = choices.output.trim();
  const fields: ReturnType<typeof choiceFields> = output ? { output: placedOutput(output, folder) } : {};
  if (format !== "md") return fields;
  if (choices.layoutOff) fields.skip_layout = true;
  if (choices.typographyOff) fields.skip_typography = true;
  if (choices.math !== "default") fields.math = choices.math === "on";
  if (choices.mermaid !== "default") fields.mermaid = choices.mermaid === "on";
  return fields;
}

/**
 * The PDF engines the options area offers, `auto` first: those found on this computer
 * (all of them while the look-up has no answer), and `theme` when the screen can make the
 * PDF from the theme, i.e. for a Markdown input with a theme and a Word template.
 */
export function engineChoices(found: PdfEngine[] | null, themeOffered: boolean): PdfChoice[] {
  const word = (Object.keys(ENGINE_NAMES) as PdfEngine[]).filter((engine) => found === null || found.includes(engine));
  return ["auto", ...word, ...(themeOffered ? (["theme"] as const) : [])];
}

/** The PDF source an engine chosen in the options area stands for; `null` for no choice. */
export function sourceOfChoice(engine: PdfChoice | null): PdfSource | null {
  if (engine === null) return null;
  return engine === "theme" ? "theme" : "word";
}

/**
 * The engine a PDF from Word is made with again ("Retry the PDF"): the Settings engine,
 * else the first Word engine `known` (the one the conversion used or was asked of), never
 * the theme; `undefined` lets the DOCX and its profile decide, as in 4.0.
 */
export function retryEngine(
  settingsEngine: PdfEngine | null,
  ...known: (PdfChoice | PdfMaker | undefined | null)[]
): WordEngine | undefined {
  if (settingsEngine) return settingsEngine;
  return known.find((engine): engine is WordEngine => !!engine && engine !== "theme");
}

/** The PDF source of a conversion from the engine that made its PDF, or was to; `undefined` when unknown. */
export function sourceOf(maker: PdfMaker | "auto" | undefined): PdfSource | undefined {
  if (!maker) return undefined;
  return maker === "theme" ? "theme" : "word";
}

/**
 * Where the outputs go: the folder chosen on the work screen, else the Settings folder
 * (ops names the files there, with its warnings), else next to the input (neither set).
 */
export function outputTarget(chosen: string | null, folder: string | null): { output_dir?: string } {
  const into = chosen ?? folder;
  return into ? { output_dir: into } : {};
}

/**
 * The folder the outputs go to when none is chosen on the work screen: the one the pinned
 * folder of the file sets, else the Settings folder; `null` for next to the input.
 */
export function folderOutputDir(
  folderOutput: FolderOutput | undefined,
  general: string | null,
): string | null {
  if (folderOutput?.kind === "beside") return null;
  if (folderOutput?.kind === "folder") return folderOutput.path;
  return general;
}

/**
 * The folder "Convert again" chooses on the work screen: the folder of the last output, or
 * `null` when the outputs go there anyway (`usual`), so the screen does not offer to go
 * back to the default choice.
 */
export function rerunFolder(output: string, usual: string): string | null {
  const trimmed = (path: string) => (path.length > 1 ? path.replace(/[\\/]+$/, "") : path);
  const folder = folderOf(output);
  return trimmed(folder) === trimmed(usual) ? null : folder;
}

/**
 * What the form and the output names of the work screen read from the variant `lang` of a
 * profile: when it changes, e.g. once the profile is saved in the Profiles tab, they are
 * read again. Empty while the profile is not listed.
 */
export function profileStamp(profile: ProfileFamily | undefined, lang: string): string {
  return profile ? JSON.stringify([profile.modified, profile.output_name, profile.variants[lang]]) : "";
}

/**
 * A guard against stale answers: each call to `start` begins a new request and returns a
 * check that stays true only until the next `start`.
 */
export function newestOnly(): { start: () => () => boolean } {
  let latest = 0;
  return {
    start() {
      const mine = ++latest;
      return () => mine === latest;
    },
  };
}

/** The name of each PDF engine, as the UI shows it. */
export const ENGINE_NAMES: Record<PdfEngine, string> = {
  word: "Word",
  libreoffice: "LibreOffice",
  onlyoffice: "ONLYOFFICE",
};

/** One file a conversion wrote. */
export interface ResultFile {
  kind: "document" | "pdf" | "html" | "review" | "image";
  path: string;
  /** What made the PDF. */
  engine?: PdfMaker;
}

/** Every file a conversion wrote: the document, the PDF, the web page, the review file, then the images. */
export function resultFiles(converted: Converted): ResultFile[] {
  const files: ResultFile[] = [];
  if (converted.output !== converted.pdf && converted.output !== converted.html) {
    files.push({ kind: "document", path: converted.output });
  }
  if (converted.pdf) files.push({ kind: "pdf", path: converted.pdf, engine: converted.pdf_engine as PdfMaker | undefined });
  if (converted.html) files.push({ kind: "html", path: converted.html });
  if (converted.review) files.push({ kind: "review", path: converted.review });
  for (const image of converted.images) files.push({ kind: "image", path: image });
  return files;
}

/** The extension of a path, in lower case; empty without one. */
export const extensionOf = (path: string) => {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
};

/** The last component of a path, with `/` or `\` separators. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** The folder part of a path, without the trailing separator. */
export function folderOf(path: string): string {
  const end = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return end > 0 ? path.slice(0, end) : path.slice(0, end + 1);
}

/** `path` with the extension `extension` instead of its own. */
export function withExtension(path: string, extension: string): string {
  const current = extensionOf(path);
  return `${current ? path.slice(0, path.length - current.length - 1) : path}.${extension}`;
}
