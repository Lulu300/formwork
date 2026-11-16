// Convert screen logic that does not touch the UI: input and output types, required fields,
// profile preselection, output folder, stale answers and the result list.

import type { Converted, FormField, PdfEngine } from "./api";

/** A document format the app converts between. */
export type DocumentFormat = "md" | "docx";

/** A format the app writes (`formwork_ops::Format`): a document format, or PDF. */
export type Format = DocumentFormat | "pdf";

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

/** The extensions the file dialogs offer for `format`. */
export function extensions(format: Format): string[] {
  if (format === "md") return ["md", "markdown"];
  return [format];
}

/** Every extension the app accepts as input. */
export const INPUT_EXTENSIONS = ["md", "markdown", "docx", "docm"];

/** The output check boxes: the other document format, and PDF. */
export interface Outputs {
  document: boolean;
  pdf: boolean;
}

/** The check boxes of a new window: only the document. */
export const DEFAULT_OUTPUTS: Outputs = { document: true, pdf: false };

/** `outputs` with one box changed; unchecking the last checked box changes nothing. */
export function toggleOutput(outputs: Outputs, box: keyof Outputs, checked: boolean): Outputs {
  const next = { ...outputs, [box]: checked };
  return next.document || next.pdf ? next : outputs;
}

/** The formats the conversion writes for `outputs`: the document first, then the PDF. */
export function outputFormats(input: DocumentFormat, outputs: Outputs): Format[] {
  const formats: Format[] = [];
  if (outputs.document) formats.push(outputFormat(input));
  if (outputs.pdf) formats.push("pdf");
  return formats;
}

/**
 * The profile to preselect: `""` when the document names one, so that the conversion
 * picks it as the CLI does (with its warnings when it is not installed); else the Settings
 * default profile when it is in `installed`; else `default`.
 */
export function preselectProfile(
  named: string | null,
  defaultProfile: string | null,
  installed: string[],
): string {
  if (named !== null) return "";
  return defaultProfile !== null && installed.includes(defaultProfile) ? defaultProfile : "default";
}

/**
 * Where the outputs go: the path picked with the save dialog, else the Settings folder
 * (ops names the files there, with its warnings), else next to the input (neither set).
 */
export function outputTarget(
  picked: string | null,
  folder: string | null,
): { output?: string; output_dir?: string } {
  if (picked) return { output: picked };
  return folder ? { output_dir: folder } : {};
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
export const ENGINE_NAMES: Record<PdfEngine, string> = { word: "Word", libreoffice: "LibreOffice" };

/** One file a conversion wrote. */
export interface ResultFile {
  kind: "document" | "pdf" | "review" | "image";
  path: string;
  /** The engine that wrote the PDF. */
  engine?: PdfEngine;
}

/** Every file a conversion wrote: the document, the PDF, the review file, then the images. */
export function resultFiles(converted: Converted): ResultFile[] {
  const files: ResultFile[] = [];
  if (converted.output !== converted.pdf) files.push({ kind: "document", path: converted.output });
  if (converted.pdf) files.push({ kind: "pdf", path: converted.pdf, engine: converted.pdf_engine });
  if (converted.review) files.push({ kind: "review", path: converted.review });
  for (const image of converted.images) files.push({ kind: "image", path: image });
  return files;
}

/** The keys of the required fields that have neither a value nor a profile default. */
export function missingFields(fields: FormField[], values: Record<string, string>): string[] {
  return fields
    .filter((field) => field.required && !field.default && !values[field.key]?.trim())
    .map((field) => field.key);
}

/** The form values to show for `fields`: what the user typed for the same key, else the document value. */
export function prefill(
  fields: FormField[],
  typed: Record<string, string> = {},
): Record<string, string> {
  return Object.fromEntries(
    fields.map((field) => [field.key, typed[field.key]?.trim() ? typed[field.key] : (field.value ?? "")]),
  );
}

/** The last component of a path, with `/` or `\` separators. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** The folder part of a path, without the trailing separator. */
export function folderOf(path: string): string {
  const end = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return end > 0 ? path.slice(0, end) : path.slice(0, end + 1);
}

/** What `openFile` knows about where a file comes from. */
export interface OpenOptions {
  /** The profile of the pinned folder holding the file, preselected when the file names none (D19). */
  folderProfile?: { id: string; lang?: string };
}

/** The work screen, which takes the files `openFile` opens. */
let opener: ((path: string, options?: OpenOptions) => void) | null = null;

/** Lets the work screen take the files `openFile` opens; the returned function stops it. */
export function onOpenFile(handler: (path: string, options?: OpenOptions) => void): () => void {
  opener = handler;
  return () => {
    if (opener === handler) opener = null;
  };
}

/** Opens a file on the Convert tab, e.g. from the home page: the work screen takes it. */
export function openFile(path: string, options?: { folderProfile?: { id: string; lang?: string } }): void {
  opener?.(path, options);
}
