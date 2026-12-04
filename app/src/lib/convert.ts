// Work screen logic that does not touch the UI: input and output types, form values,
// output folder, existing outputs, stale answers and the result of a conversion. The
// entry point `openFile` opens a file in the Convert tab.

import type {
  CommandError,
  Converted,
  ExistingOutput,
  FolderOutput,
  FormField,
  OnExisting,
  Output,
  PdfEngine,
  PdfError,
  ProfileFamily,
} from "./api";

export { type OpenOptions, openFile, reconvertFile } from "./work.svelte";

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

/** Every extension the app accepts as input. */
export const INPUT_EXTENSIONS = ["md", "markdown", "docx", "docm"];

/** The output check boxes: the other document format, and PDF. */
export interface Outputs {
  document: boolean;
  pdf: boolean;
}

/** The check boxes for the Settings `default_formats`, where `docx` stands for the document; never none. */
export function outputsFrom(formats: Format[]): Outputs {
  const outputs = { document: formats.some((format) => format !== "pdf"), pdf: formats.includes("pdf") };
  return outputs.document || outputs.pdf ? outputs : { document: true, pdf: false };
}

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
 * Where the outputs go: the folder chosen on the work screen, else the Settings folder
 * (ops names the files there, with its warnings), else next to the input (neither set).
 */
export function outputTarget(chosen: string | null, folder: string | null): { output_dir?: string } {
  const into = chosen ?? folder;
  return into ? { output_dir: into } : {};
}

/**
 * The folder the outputs go to when none is chosen on the work screen: the one the pinned
 * folder of the file sets (D20), else the Settings folder; `null` for next to the input.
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

// Form values

/** The keys of the required fields that have neither a value nor a profile default. */
export function missingFields(fields: FormField[], values: Record<string, string>): string[] {
  return fields
    .filter((field) => field.required && !field.default && !values[field.key]?.trim())
    .map((field) => field.key);
}

/**
 * The form values to show for `fields`: what the user typed for the same key, else the
 * document value. A choice keeps only one of its own options: an option of another
 * variant gives way to the document value, which ops gives in this variant's options.
 */
export function prefill(
  fields: FormField[],
  typed: Record<string, string> = {},
): Record<string, string> {
  const kept = (field: FormField, value: string | undefined): value is string =>
    !!value?.trim() && (field.options.length === 0 || field.options.includes(value));
  return Object.fromEntries(
    fields.map((field) => [field.key, kept(field, typed[field.key]) ? typed[field.key] : (field.value ?? "")]),
  );
}

/**
 * The values once the form changed, e.g. to another variant: the new fields are
 * prefilled, and the values of the fields it lacks stay for a switch back.
 */
export function switchValues(fields: FormField[], values: Record<string, string>): Record<string, string> {
  return { ...values, ...prefill(fields, values) };
}

/**
 * The values a conversion sends: those of the form's fields that differ from what the form
 * showed for the document. Left as shown, the title the heading gives, the version the cover
 * shows and a choice shown in this variant's language are not sent, so the write-back leaves
 * the front matter as written (HDG-05, FMT-10, TPL-22).
 */
export function formValues(fields: FormField[], values: Record<string, string>): Record<string, string> {
  return Object.fromEntries(
    fields
      .filter((field) => (values[field.key] ?? "") !== (field.value ?? ""))
      .map((field) => [field.key, values[field.key] ?? ""]),
  );
}

/** How many fields are filled: with a value, typed or from the document, or with a profile default. */
export function filledCount(fields: FormField[], values: Record<string, string>): number {
  return fields.filter((field) => values[field.key]?.trim() || field.default).length;
}

// Existing outputs (D17, 08-01)

/** What to do with an existing output once the user answered. */
export type ExistingChoice = "keep_both" | "replace";

/** The answer of the existing-file window: a choice for each of the document and the PDF that exist. */
export interface ExistingAnswer {
  document?: ExistingChoice;
  pdf?: ExistingChoice;
  /** "Don't ask again": the choice that becomes the Settings rule; absent to ask again next time. */
  remember?: ExistingChoice;
}

/** What the existing-file window holds when the user continues. */
export interface ExistingState {
  /** The choice of each step: the document, then the PDF. */
  choices: Record<"document" | "pdf", ExistingChoice>;
  /** "Do the same for the PDF": the PDF takes the document's choice. */
  samePdf: boolean;
  /** The step "Don't ask again" was ticked on; `null` when it is not ticked. */
  rememberedOn: "document" | "pdf" | null;
}

/**
 * The answer of the existing-file window for the outputs that exist: the choice of each,
 * and the choice of the step "Don't ask again" was ticked on, which becomes the rule.
 */
export function existingAnswer(
  existing: { document?: ExistingOutput; pdf?: ExistingOutput },
  state: ExistingState,
): ExistingAnswer {
  const document = existing.document ? state.choices.document : undefined;
  const pdf = existing.pdf ? (document && state.samePdf ? document : state.choices.pdf) : undefined;
  const remember = state.rememberedOn === "pdf" ? pdf : state.rememberedOn === "document" ? document : undefined;
  return { document, pdf, remember };
}

/** The existing outputs of a conversion as the window asks about them: the document, and the PDF. */
export function existingByKind(existing: ExistingOutput[]): { document?: ExistingOutput; pdf?: ExistingOutput } {
  const isPdf = (output: ExistingOutput) => output.path.toLowerCase().endsWith(".pdf");
  return { document: existing.find((output) => !isPdf(output)), pdf: existing.find(isPdf) };
}

/** One conversion run: its formats and its rule for existing files. */
export interface ConversionStep {
  to: Format[];
  on_existing: OnExisting;
}

/**
 * The conversions that apply an answer to the formats `to`: one with the answer's choice,
 * or, when the document and the PDF got different choices, the document, then the PDF alone.
 */
export function conversionSteps(to: Format[], answer: ExistingAnswer): ConversionStep[] {
  const { document, pdf } = answer;
  if (!document || !pdf || document === pdf || !to.includes("pdf")) {
    return [{ to, on_existing: document ?? pdf ?? "fail" }];
  }
  return [
    { to: to.filter((format) => format !== "pdf"), on_existing: document },
    { to: ["pdf"], on_existing: pdf },
  ];
}

// The result (D18)

/** What a conversion gave: done, its document without its PDF (partial), or nothing (failed). */
export type Outcome =
  | { status: "done" | "partial"; input: string; result: Output<Converted>; at: Date }
  | { status: "failed"; message: string };

/** The outcome of a conversion that wrote its document: partial when its PDF failed. */
export function outcomeOf(input: string, result: Output<Converted>, at = new Date()): Outcome {
  return { status: result.value.pdf_error ? "partial" : "done", input, result, at };
}

/** A failed PDF command as the PDF failure of a partial result, its technical detail apart. */
export function pdfFailure(error: CommandError): PdfError {
  const message = error.summary ?? error.message;
  return { key: "", message, detail: error.detail ?? message };
}

/**
 * A document's result once its PDF was made apart, e.g. retried: with the PDF and the
 * warnings of both, or with the PDF failure.
 */
export function withPdf(document: Output<Converted>, pdf: Output<Converted> | PdfError): Output<Converted> {
  if ("detail" in pdf) {
    return { value: { ...document.value, pdf: undefined, pdf_engine: undefined, pdf_error: pdf }, warnings: document.warnings };
  }
  return {
    value: { ...document.value, pdf: pdf.value.pdf, pdf_engine: pdf.value.pdf_engine, pdf_error: undefined },
    warnings: [...document.warnings, ...pdf.warnings],
  };
}

// Paths

/** The last component of a path, with `/` or `\` separators. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** The folder part of a path, without the trailing separator. */
export function folderOf(path: string): string {
  const end = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return end > 0 ? path.slice(0, end) : path.slice(0, end + 1);
}
