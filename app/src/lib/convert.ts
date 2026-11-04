// Convert screen logic that does not touch the UI: input and output types, required fields.

import type { FormField } from "./api";

/** A document format the app converts between. */
export type Format = "md" | "docx";

/** The format of a file from its extension, as `formwork-ops` reads it; `null` for other files. */
export function inputFormat(path: string): Format | null {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  // A leading dot starts a hidden file name, not an extension.
  const extension = dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
  if (extension === "md" || extension === "markdown") return "md";
  if (extension === "docx" || extension === "docm") return "docx";
  return null;
}

/** The format a file converts to: Markdown gives a Word document, and the other way round. */
export function outputFormat(input: Format): Format {
  return input === "md" ? "docx" : "md";
}

/** The extensions the file dialogs offer for `format`. */
export function extensions(format: Format): string[] {
  return format === "md" ? ["md", "markdown"] : ["docx"];
}

/** Every extension the app accepts as input. */
export const INPUT_EXTENSIONS = ["md", "markdown", "docx", "docm"];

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
