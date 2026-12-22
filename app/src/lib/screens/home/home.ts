// The pure rules of the home page: the recent files shown, the status of a file, the dates
// of the lists, the files a conversion lets the user open, the pinned folder holding a
// file and its profile, and the choices of the pin dialog.

import type { ConvertRequest, Converted, ExistingOutput, OnExisting, PdfMaker } from "$lib/api/convert";
import type { Conversion, FolderOutput, FolderProfile, PinnedFolder } from "$lib/api/home";
import type { ProfileFamily } from "$lib/api/profile";
import type { Output } from "$lib/api/results";
import { clockTime, dayMonthShort, dayMonthYearShort, listFormat, numericDate, numericDayMonth, relativeTime } from "$lib/intl";
import { type ExistingAnswer, type ExistingChoice, existingByKind } from "$lib/conversion-result";
import {
  type Format,
  type OpenOptions,
  allowedOnly,
  allowedOutputs,
  fileName,
  folderOf,
  inputFormat,
  outputFormats,
  wantedOutputs,
  withExtension,
} from "$lib/convert";
import { type Language, type MessageKey, pickLanguage } from "$lib/i18n/format";
import { type Parts, languageParts } from "$lib/parts";
import { knownLanguage, profileTitle } from "$lib/profiles/list";

/** A UI string by key, with its values, so it follows the UI language. */
export interface Text {
  key: MessageKey;
  params?: Record<string, string | number>;
}

/**
 * `read` run one at a time, so the lists stay cheap to read again (window focus, tab
 * switch): a call while a read runs gets one more read after it, which sees what changed
 * meanwhile; further calls join that one. Each call's promise settles with the read it
 * waits for, its failure included, so the caller reports it.
 */
export function oneAtATime(read: () => Promise<void>): () => Promise<void> {
  let running: Promise<void> | null = null;
  let next: Promise<void> | null = null;
  const call = (): Promise<void> => {
    if (!running) {
      running = read().finally(() => {
        running = null;
      });
      return running;
    }
    next ??= running
      .catch(() => undefined)
      .then(() => {
        next = null;
        return call();
      });
    return next;
  };
  return call;
}

/** The recent files the home page lists: the `count` converted last. */
export function shownRecents(recents: Conversion[], count: number): Conversion[] {
  return recents.slice(0, Math.max(0, count));
}

/** Format words needed synchronously without pulling both full locale JSONs into the home bundle. */
const FORMAT_WORDS: Record<Language, { html: string; theme: string; word: string }> = {
  en: { html: "Web page", theme: "theme", word: "Word" },
  fr: { html: "Page web", theme: "thème", word: "Word" },
};

/**
 * The name of an output format in `language`, as the buttons and status texts write it:
 * Word, Markdown, PDF, or "Page web". A PDF made by `maker` says where it comes from when
 * a theme was in play, "PDF (thème)" or "PDF (Word)" (V4-D12); `tagWord` asks for the
 * Word tag, e.g. when the conversion also wrote a web page.
 */
export function formatName(format: Format, language: string, maker?: PdfMaker | "auto", tagWord = false): string {
  const words = FORMAT_WORDS[pickLanguage(language)];
  if (format === "html") return words.html;
  if (format === "pdf" && maker === "theme") return `PDF (${words.theme})`;
  if (format === "pdf" && maker && tagWord) return `PDF (${words.word})`;
  return { docx: "Word", md: "Markdown", pdf: "PDF" }[format];
}

/** The name of each format a conversion wrote, in `language`, its PDF tagged by its source. */
export function conversionFormatName(
  format: Format,
  conversion: Pick<Conversion, "pdf_engine" | "html">,
  language: string,
): string {
  return formatName(format, language, conversion.pdf_engine, conversion.html !== undefined);
}

/** The formats of a conversion as one phrase of `language`, e.g. "Word et PDF". */
export function formatList(formats: Format[], language: string, name = (format: Format) => formatName(format, language)): string {
  return listFormat(language).format(formats.map(name));
}

/**
 * How a file stands, as the lists show it: "Word and PDF up to date", "Word up to date ·
 * PDF not created" after a failed PDF (never up to date for it), "Modified…", "Not found",
 * "Written from …" for a file a conversion wrote (`source`), or "Never converted".
 */
export function statusText(
  conversion: Pick<Conversion, "status" | "output" | "pdf" | "pdf_error" | "html" | "pdf_engine"> | null,
  language: string,
  source: string | null = null,
): Text {
  if (!conversion && source) return { key: "home.writtenFrom", params: { name: fileName(source) } };
  if (!conversion) return { key: "home.never" };
  if (conversion.status === "modified") return { key: "home.modified" };
  if (conversion.status === "missing") return { key: "home.missing" };
  const formats = formatList(writtenFormats(conversion), language, (format) =>
    conversionFormatName(format, conversion, language),
  );
  if (conversion.pdf_error) return { key: "home.upToDatePdfFailed", params: { formats } };
  return { key: "home.upToDate", params: { formats } };
}

/**
 * Where "Retry the PDF" exports a PDF from: a DOCX, and for a Word input the folder of its
 * outputs, or for a theme PDF the Markdown input again; with the input and the document
 * written, which a failure names.
 */
export interface PdfRetry {
  /** The file the PDF comes from: a DOCX, or the Markdown input of a theme PDF. */
  docx: string;
  outputDir?: string;
  input: string;
  /** The document the conversion wrote: the DOCX, the Markdown of a Word input, or the web page. */
  document: string;
  /** For a theme PDF, the conversion that makes it again, beside the document. */
  theme?: ConvertRequest;
  /** For a theme PDF, the Markdown changed since the conversion: the PDF follows the new text. */
  changed?: boolean;
  /** For a PDF from Word, the engine the conversion used or was asked of. */
  engine?: PdfMaker | "auto";
}

/** What "Retry the PDF" from the home page needs from the app, so its steps can be tested. */
export interface PdfRetrySteps {
  /** The outputs the PDF export would write over. */
  existing: () => Promise<ExistingOutput[]>;
  /** The name the PDF gets when both are kept. */
  keptName: () => Promise<string | undefined>;
  /** Shows the existing-file window (08-01) and resolves with the answer, `null` when cancelled. */
  ask: (existing: { pdf?: ExistingOutput }, kept: { pdf?: string }) => Promise<ExistingAnswer | null>;
  /** Saves "Don't ask again" as the Settings rule. */
  remember: (choice: ExistingChoice) => Promise<void>;
  /** Exports the PDF with a rule for an existing file. */
  exportPdf: (onExisting: OnExisting) => Promise<Output<Converted>>;
}

/**
 * "Retry the PDF" from the home page with the Settings rule `rule` (D17), like the work
 * screen: with "Ask", an existing PDF is asked about first (keep both or replace); with
 * another rule it applies. `null` when the user cancels.
 */
export async function retryPdfWith(
  rule: OnExisting,
  steps: PdfRetrySteps,
): Promise<Output<Converted> | null> {
  let onExisting = rule;
  if (rule === "fail") {
    const { pdf } = existingByKind(await steps.existing());
    if (pdf) {
      const answer = await steps.ask({ pdf }, { pdf: await steps.keptName() });
      if (!answer?.pdf) return null;
      if (answer.remember) await steps.remember(answer.remember);
      onExisting = answer.pdf;
    }
  }
  return steps.exportPdf(onExisting);
}

/**
 * What "Retry the PDF" exports for a conversion whose PDF failed (D18), from the history,
 * after a restart too: its DOCX while it exists; `null` when no PDF failed or the DOCX is
 * gone.
 */
export function pdfRetry(conversion: Conversion | null): PdfRetry | null {
  if (!conversion?.pdf_error) return null;
  const { input, output: document } = conversion;
  if (conversion.pdf_engine === "theme") {
    if (conversion.status === "missing") return null;
    const chosen = conversion.theme
      ? { theme: conversion.theme }
      : { profile: conversion.profile, lang: conversion.lang };
    // The values and `allow_missing` of the conversion, so the PDF shows the same fields.
    const fields = { values: conversion.values ?? {}, allow_missing: conversion.allow_missing ?? false };
    const theme = { input, output: withExtension(document, "pdf"), ...chosen, ...fields };
    return { docx: input, input, document, theme, changed: conversion.status === "modified" };
  }
  if (inputFormat(input) === "docx") {
    const engine = conversion.pdf_engine;
    return conversion.status === "missing" ? null : { docx: input, outputDir: folderOf(document), input, document, engine };
  }
  return conversion.existing.includes(document) ? { docx: document, input, document, engine: conversion.pdf_engine } : null;
}

/**
 * The formats a conversion wrote: its document, unless it wrote a PDF or a web page alone,
 * then its PDF, then its web page.
 */
export function writtenFormats(conversion: Pick<Conversion, "output" | "pdf" | "html">): Format[] {
  const formats: Format[] = [];
  const document = conversion.output !== conversion.pdf ? inputFormat(conversion.output) : null;
  if (document) formats.push(document);
  if (conversion.pdf) formats.push("pdf");
  if (conversion.html) formats.push("html");
  return formats;
}

/**
 * The colour of a status dot: jade when up to date, the warning colour when it changed, is
 * gone or its PDF failed.
 */
export function statusTone(conversion: Pick<Conversion, "status" | "pdf_error"> | null): "ok" | "changed" | "none" {
  if (!conversion) return "none";
  return conversion.status === "up_to_date" && !conversion.pdf_error ? "ok" : "changed";
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/**
 * When something happened, as the lists of the home page write it in `language`: "now",
 * "5 min ago" and "2 h ago" today, "yesterday", then the day and month, with the year when
 * it is not this year.
 */
export function shortWhen(time: number, now: number, language: string): string {
  const relative = relativeTime(language);
  const elapsed = now - time;
  const then = new Date(time);
  const today = new Date(now);
  const sameDay = then.toDateString() === today.toDateString();
  if (elapsed < MINUTE && elapsed >= 0) return relative.format(0, "second");
  if (sameDay && elapsed >= 0) {
    return elapsed < HOUR
      ? relative.format(-Math.floor(elapsed / MINUTE), "minute")
      : relative.format(-Math.floor(elapsed / HOUR), "hour");
  }
  const yesterday = new Date(now);
  yesterday.setDate(yesterday.getDate() - 1);
  if (then.toDateString() === yesterday.toDateString()) return relative.format(-1, "day");
  return (then.getFullYear() === today.getFullYear() ? dayMonthShort : dayMonthYearShort)(language).format(then);
}

/**
 * A document date as `language` writes it, e.g. `12/11/2026` in French for `2026-11-12`;
 * any text that is not an ISO date stays as written.
 */
export function documentDate(text: string, language: string): string {
  const iso = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text.trim());
  if (!iso) return text;
  const [year, month, day] = iso.slice(1).map(Number);
  const date = new Date(year, month - 1, day);
  if (date.getMonth() !== month - 1 || date.getDate() !== day) return text;
  return numericDate(language).format(date);
}

/** The day (`12/11`) and time (`14:32`) of a conversion in `language`. */
export function dayAndTime(time: number, language: string): { date: string; time: string } {
  const when = new Date(time);
  return {
    date: numericDayMonth(language).format(when),
    time: clockTime(language).format(when),
  };
}

/**
 * What a pinned folder's files can be converted to: a built-in theme's outputs, else those
 * of `family`, the folder's profile (or the default one), in its language when the pin
 * names one; Word when the profile is not installed.
 */
export function folderParts(profile: FolderProfile | null, family: ProfileFamily | undefined): Parts {
  if (profile?.theme) return "theme";
  if (!family) return "word";
  return languageParts(family, profile?.lang);
}

/**
 * The formats a pinned folder's header names: the Settings `formats` that its profile or
 * theme can make (`parts`), as the work screen keeps them.
 */
export function folderFormats(formats: Format[], parts: Parts): Format[] {
  return outputFormats("md", allowedOnly(wantedOutputs(formats), allowedOutputs("md", parts)));
}

/** The language of a conversion as the recent list tags it, e.g. `FR`; `null` when it is not known. */
export function languageTag(lang: string): string | null {
  const known = knownLanguage(lang);
  return known ? known.toUpperCase() : null;
}

/**
 * How the home page names a profile: the `name` it shows, so that a long organization never
 * hides it, and the full `title` (`profileTitle`) for tooltips; its id when it is not installed.
 */
export function profileLabel(profile: ProfileFamily | undefined, id: string): { name: string; title: string } {
  return profile ? { name: profile.name, title: profileTitle(profile) } : { name: id, title: id };
}

/** A file the user may open from the home page, by format; a web page opens in the browser. */
export interface OpenTarget {
  format: Format;
  path: string;
}

/**
 * The Markdown, Word, PDF and web page files of a file and its last conversion that exist,
 * at most one of each: the file itself, then what the conversion wrote.
 */
export function openTargets(path: string, conversion: Conversion | null): OpenTarget[] {
  const targets: OpenTarget[] = [];
  const add = (format: OpenTarget["format"], file: string | null | undefined) => {
    if (file && !targets.some((target) => target.format === format)) targets.push({ format, path: file });
  };
  const own = inputFormat(path);
  if (own) add(own, path);
  for (const file of conversion?.existing ?? []) {
    if (file === conversion?.pdf) add("pdf", file);
    else if (file === conversion?.html) add("html", file);
    else if (file !== conversion?.review) add(inputFormat(file) ?? "pdf", file);
  }
  const order = ["md", "docx", "pdf", "html"];
  return targets.sort((a, b) => order.indexOf(a.format) - order.indexOf(b.format));
}

/** Whether `path` is `folder` or lies inside it, with `/` or `\` separators. */
function isInside(path: string, folder: string): boolean {
  if (path === folder) return true;
  const base = folder.replace(/[\\/]+$/, "");
  return path.startsWith(`${base}/`) || path.startsWith(`${base}\\`);
}

/** The pinned folder holding `path`, the innermost when pinned folders nest. */
export function folderHolding(folders: PinnedFolder[], path: string): PinnedFolder | undefined {
  return folders
    .filter((folder) => isInside(path, folder.path))
    .sort((a, b) => b.path.length - a.path.length)[0];
}

/**
 * The profile a pinned folder gives its files: its own while it is installed (`installed`
 * holds the listed ids), else `null`, the default profile, e.g. after the profile was
 * deleted. A built-in theme stays: the picker checks it against the themes Formwork ships
 * once they are read, and uses it for Markdown files only.
 */
export function folderProfile(folder: PinnedFolder, installed: string[]): FolderProfile | null {
  const profile = folder.profile;
  if (!profile) return null;
  return profile.theme || installed.includes(profile.id) ? profile : null;
}

/**
 * How a file of the pinned folder `folder` opens (D19, D20): with the folder's profile while
 * it is installed (`installed` holds the listed ids), or its built-in theme, and with the
 * folder's output.
 */
export function openOptions(folder: PinnedFolder | undefined, installed: string[]): OpenOptions {
  if (!folder) return {};
  const profile = folderProfile(folder, installed);
  return {
    folderProfile: profile ? { id: profile.id, lang: profile.lang ?? undefined, theme: profile.theme } : undefined,
    folderOutput: folder.output,
  };
}

/** The choices of the pin dialog (08-05) and of the folder dialog of Settings (06-06). */
export interface PinChoices {
  profile: "default" | "folder";
  /** The folder's profile, when `profile` is `folder`. */
  profileId: string | null;
  /** `profileId` names a built-in theme. */
  theme: boolean;
  /** The language of its variant; `null` for the document's. */
  lang: string | null;
  output: FolderOutput["kind"];
  /** The other folder, when `output` is `folder`. */
  outputPath: string | null;
}

/** The choices a dialog starts from: those of `folder`, else the default profile next to the original. */
export function pinChoices(folder?: PinnedFolder): PinChoices {
  return {
    profile: folder?.profile ? "folder" : "default",
    profileId: folder?.profile?.id ?? null,
    theme: folder?.profile?.theme ?? false,
    lang: folder?.profile?.lang ?? null,
    output: folder?.output.kind ?? "beside",
    outputPath: folder?.output.kind === "folder" ? folder.output.path : null,
  };
}

/** The pinned folder `path` with `choices`; `null` while a profile or a folder is still to choose. */
export function pinnedFrom(path: string, choices: PinChoices): PinnedFolder | null {
  let profile: FolderProfile | null = null;
  if (choices.profile === "folder") {
    if (!choices.profileId) return null;
    profile = choices.theme ? { id: choices.profileId, lang: null, theme: true } : { id: choices.profileId, lang: choices.lang };
  }
  let output: FolderOutput;
  if (choices.output === "folder") {
    if (!choices.outputPath) return null;
    output = { kind: "folder", path: choices.outputPath };
  } else {
    output = { kind: choices.output };
  }
  return { path, profile, output };
}

/** `folders` with `folder` added at the end, or in place of the pinned folder with its path. */
export function withPinned(folders: PinnedFolder[], folder: PinnedFolder): PinnedFolder[] {
  const index = folders.findIndex((pinned) => pinned.path === folder.path);
  if (index < 0) return [...folders, folder];
  return folders.map((pinned, at) => (at === index ? folder : pinned));
}
