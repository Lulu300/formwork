// Work screen logic that does not touch the UI: input and output types, form values,
// output folder, existing outputs, stale answers and the result of a conversion. The
// entry point `openFile` opens a file in the Convert tab.

import type {
  ConvertRequest,
  Converted,
  ExistingOutput,
  OnExisting,
  PdfChoice,
  PdfEngine,
  PdfError,
  PdfMaker,
  WordEngine,
} from "./api/convert";
import type { FormField } from "./api/documents";
import type { FolderOutput } from "./api/home";
import type { ProfileFamily, ProfileField, Variant } from "./api/profile";
import type { CommandError, Output } from "./api/results";
import { type Parts, hasTheme, hasWord } from "./parts";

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
 * The outputs a conversion can write (V4-D12): from Markdown, the Word document when the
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
 * The form fields a conversion uses (WP-56 §1): every field when it makes a theme output,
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

/** Where the PDF of a Markdown conversion comes from: the Word template, or the theme (V4-D12). */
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
 * What the options area of the work screen sets for one conversion (WP-187a). Nothing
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

/**
 * The extensions the output name may have with these outputs, as the conversion checks
 * them (`ensure_extension`): only with a PDF or a web page the name is checked, against
 * the first output it names (the document, else the PDF, else the page). `null`: any.
 */
function outputExtensions(format: DocumentFormat, outputs: Outputs): string[] | null {
  if (!outputs.pdf && !outputs.html) return null;
  if (outputs.document) return format === "md" ? ["docx"] : ["md", "markdown"];
  return outputs.pdf ? ["pdf"] : ["html", "htm"];
}

/** The extensions that fit when the output name has another one, else `null`. */
export function wrongExtension(name: string, format: DocumentFormat, outputs: Outputs): string[] | null {
  const accepted = outputExtensions(format, outputs);
  const trimmed = name.trim();
  if (!accepted || !trimmed) return null;
  return accepted.includes(extensionOf(trimmed).toLowerCase()) ? null : accepted;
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

// Form values

/**
 * The fields that only copy another one (WP-184, TPL-40): several fields reading one
 * Markdown key (`source`, else their own key) have one that is typed, and the others show
 * its value. The typed one is the field named like the key, else the first that is not a
 * document property, else the first. Returns each copy's key mapped to the key of the field
 * it copies.
 */
export function copiesOf(
  fields: FormField[],
  profileFields: Record<string, ProfileField> | undefined,
): Record<string, string> {
  const isProperty = (field: FormField) => profileFields?.[field.key]?.target?.startsWith("prop:") ?? false;
  const reads = (field: FormField) => profileFields?.[field.key]?.source ?? field.key;
  const groups = new Map<string, FormField[]>();
  for (const field of fields) groups.set(reads(field), [...(groups.get(reads(field)) ?? []), field]);
  const copies: Record<string, string> = {};
  for (const [read, group] of groups) {
    const typed =
      group.find((field) => field.key === read) ?? group.find((field) => !isProperty(field)) ?? group[0];
    for (const field of group) if (field !== typed) copies[field.key] = typed.key;
  }
  return copies;
}

/**
 * The fields the form shows in its main part and in its "Document properties" group (4.10).
 * The group takes the fields whose place is a document property, the ones that copy another
 * field included (they show its value, read-only); the title and subtitle stay in the main part.
 */
export function splitProperties(
  fields: FormField[],
  profileFields: Record<string, ProfileField> | undefined,
  main: string[] = ["title", "subtitle"],
): { main: FormField[]; properties: FormField[] } {
  const isProperty = (field: FormField) => profileFields?.[field.key]?.target?.startsWith("prop:") ?? false;
  return {
    main: fields.filter((field) => main.includes(field.key) || !isProperty(field)),
    properties: fields.filter((field) => !main.includes(field.key) && isProperty(field)),
  };
}

/** The keys of the required fields that have neither a value nor a profile default. */
export function missingFields(fields: FormField[], values: Record<string, string>): string[] {
  return fields
    .filter((field) => field.required && !field.default && !values[field.key]?.trim())
    .map((field) => field.key);
}

/** The lines of a value of several values, one per line; empty lines are left out. */
export function valueLines(value: string): string[] {
  return value.split(/\r?\n/).filter((line) => line.trim() !== "");
}

/**
 * What the form shows for a field the user did not touch: the document value, else the
 * profile default. A date default is its ISO day.
 */
export function shownValue(field: FormField): string {
  return field.value?.trim() ? field.value : (field.default ?? "");
}

/** Whether `value` is the profile default standing in for a value the document lacks. */
export function isDefaultShown(field: FormField, value: string | undefined): boolean {
  return !!field.default && !field.value?.trim() && value === field.default;
}

/**
 * The form values to show for `fields`: what the user typed for the same key, else the
 * document value, else the profile default. A choice keeps only its own options: an option
 * of another variant gives way to the document value, which ops gives in this variant's options.
 */
export function prefill(
  fields: FormField[],
  typed: Record<string, string> = {},
): Record<string, string> {
  const kept = (field: FormField, value: string | undefined): value is string =>
    !!value?.trim() &&
    (field.options.length === 0 || valueLines(value).every((line) => field.options.includes(line)));
  return Object.fromEntries(
    fields.map((field) => [field.key, kept(field, typed[field.key]) ? typed[field.key] : shownValue(field)]),
  );
}

/**
 * The values once the form changed, e.g. to another variant: the new fields are
 * prefilled, and the values of the fields it lacks stay for a switch back. A value that is
 * the default of the `before` form, unedited, gives way to the new form's default.
 */
export function switchValues(
  fields: FormField[],
  values: Record<string, string>,
  before: FormField[] = [],
): Record<string, string> {
  const defaults = new Map(before.map((field) => [field.key, field]));
  const typed = Object.fromEntries(
    Object.entries(values).filter(([key, value]) => {
      const old = defaults.get(key);
      return !old || !isDefaultShown(old, value);
    }),
  );
  return { ...values, ...prefill(fields, typed) };
}

/**
 * The values once the document changed on disk: a field the user typed in keeps its value,
 * one left as the document showed it takes the document's new value, and the values of
 * fields the form lacks stay for a switch back.
 */
export function reloadValues(
  before: FormField[],
  after: FormField[],
  values: Record<string, string>,
): Record<string, string> {
  const shown = new Map(before.map((field) => [field.key, shownValue(field)]));
  const typed = Object.fromEntries(
    Object.entries(values).filter(([key, value]) => !shown.has(key) || shown.get(key) !== value),
  );
  return { ...values, ...prefill(after, typed) };
}

/**
 * The values once a form is loaded: with the `previous` fields, the document changed on
 * disk (`reloadValues`); without, the profile or variant changed (`switchValues`, given the
 * fields `shown` before).
 */
export function loadedValues(
  previous: FormField[] | null,
  loaded: FormField[],
  values: Record<string, string>,
  shown: FormField[] = [],
): Record<string, string> {
  return previous ? reloadValues(previous, loaded, values) : switchValues(loaded, values, shown);
}

/**
 * The values a conversion sends: those of the form's fields that differ from what the form
 * showed for the document. Left as shown, the title the heading gives, the version the cover
 * shows, a choice shown in this variant's language and a profile default are not sent, so the
 * write-back leaves the front matter as written (HDG-05, FMT-10, TPL-22). A default the user
 * emptied is not sent either: the engine falls back to it.
 */
export function formValues(fields: FormField[], values: Record<string, string>): Record<string, string> {
  return Object.fromEntries(
    fields
      .filter((field) => {
        const value = values[field.key] ?? "";
        return value !== shownValue(field) && !(value === "" && !field.value);
      })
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

/** The extension of a path, in lower case; empty without one. */
const extensionOf = (path: string) => {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
};

/** Whether `path` names a web page, which a theme partial result writes beside its failed PDF. */
export const isWebPage = (path: string) => ["html", "htm"].includes(extensionOf(path));

/**
 * The names the existing outputs get when both are kept: among `names`, the outputs
 * `output_paths` gives with "keep both", the one with the same extension as each.
 */
export function keptNames(
  existing: { document?: ExistingOutput; pdf?: ExistingOutput },
  names: string[],
): { document?: string; pdf?: string } {
  const kept = (output?: ExistingOutput) => {
    const name = output && names.find((path) => extensionOf(path) === extensionOf(output.path));
    return name ? fileName(name) : undefined;
  };
  return { document: kept(existing.document), pdf: kept(existing.pdf) };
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
    // The engine the document's PDF was asked of stays, so a retry keeps its source.
    return { value: { ...document.value, pdf: undefined, pdf_error: pdf }, warnings: document.warnings };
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

/** `path` with the extension `extension` instead of its own. */
export function withExtension(path: string, extension: string): string {
  const current = extensionOf(path);
  return `${current ? path.slice(0, path.length - current.length - 1) : path}.${extension}`;
}
