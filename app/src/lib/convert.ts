// Convert screen logic that does not touch the UI: input and output types, required fields,
// profile preselection, output folder and the result list.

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

/** The profile chosen for a new input, and the profile the document names that is not installed. */
export interface Preselection {
  profile: string;
  missing: string | null;
}

/**
 * The profile to preselect: the one the document names, else the Settings default profile,
 * else `default`. A named profile that is not in `installed` is skipped and reported.
 */
export function preselectProfile(
  named: string | null,
  defaultProfile: string | null,
  installed: string[],
): Preselection {
  const usable = (id: string | null): id is string => id !== null && installed.includes(id);
  const fallback = usable(defaultProfile) ? defaultProfile : "default";
  return {
    profile: usable(named) ? named : fallback,
    missing: named !== null && !usable(named) ? named : null,
  };
}

/** The `paths` ops computes next to the input, moved into `folder` with the same names; unchanged without a folder. */
export function inFolder(paths: string[], folder: string | null): string[] {
  return folder ? paths.map((path) => joinPath(folder, fileName(path))) : paths;
}

/** `name` inside `folder`, with the separator the folder uses. */
export function joinPath(folder: string, name: string): string {
  const separator = folder.includes("\\") && !folder.includes("/") ? "\\" : "/";
  return folder.endsWith(separator) ? folder + name : folder + separator + name;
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
