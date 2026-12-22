// The flow of the Convert tab (D19): a file opened goes through the profile picker to the
// work screen, and back to the home page. The home page, drops and "Choose a file…" all
// call `openFile`; "Convert again" calls `reconvertFile`.

import type { Converted, PdfMaker, WordEngine } from "./api/convert";
import type { DetectedLanguage } from "./api/documents";
import type { Conversion, FolderOutput } from "./api/home";
import * as convertApi from "./api/convert";
import * as documentsApi from "./api/documents";
import {
  ENGINE_NAMES,
  type Format,
  type PdfSource,
  fileName,
  folderOf,
  inputFormat,
  resultFiles,
  sourceOf,
} from "./convert";
import { t } from "./i18n/current.svelte";
import { nav } from "./nav.svelte";
import { fileStem } from "./profiles/files";
import { knownLanguage } from "./profiles/list";
import type { PreselectReason } from "./screens/picker/picker";
import { showFailure } from "./screens/settings/save.svelte";
import { showToast } from "./ui/toasts.svelte";

/** How a file is opened. */
export interface OpenOptions {
  /**
   * The profile of the pinned folder the file comes from, preselected after the file's
   * own; with `theme`, a built-in theme.
   */
  folderProfile?: { id: string; lang?: string; theme?: boolean };
  /** Where the pinned folder the file comes from puts its outputs (D20); absent: the settings. */
  folderOutput?: FolderOutput;
}

/** A file on its way to the work screen: what the picker shows and preselects from. */
export interface OpenedFile {
  path: string;
  /** The profile the file names, installed or not. */
  named: string | null;
  /** The built-in theme the file's front matter names (`formwork: theme`). */
  namedTheme: string | null;
  /** Where the file's front matter asks its PDF to come from (`formwork: pdf`). */
  pdfAsked: PdfSource | null;
  /** The Word engine the file's front matter names (`formwork: pdf_engine`). */
  pdfEngine: WordEngine | null;
  /** Formulas on or off as the file's front matter says (`formwork: math`). */
  math: boolean | null;
  /** Mermaid diagrams on or off as the file's front matter says (`formwork: mermaid`). */
  mermaid: boolean | null;
  /** The language the file states or seems to be in. */
  detected: DetectedLanguage | null;
  folderProfile?: OpenOptions["folderProfile"];
  folderOutput?: OpenOptions["folderOutput"];
}

/** The profile variant of the work screen, and why it is the one used. */
export interface WorkProfile {
  /** The profile id, or with `theme` the id of a built-in theme. */
  id: string;
  /** The variant language; with a built-in theme, the document's as found, empty when unknown. */
  lang: string;
  /** `picked` once the user chose it in the picker. */
  reason: PreselectReason | "picked";
  /** `id` names a built-in theme, which converts instead of a profile (V4-D12). */
  theme?: boolean;
}

/** What the work screen converts: a file with a profile variant. */
export interface WorkSession {
  /** Changes with each new file, so the screen starts afresh. */
  id: number;
  file: OpenedFile;
  profile: WorkProfile;
  /** A conversion to run again as soon as the screen is ready, with its formats, PDF source and output. */
  rerun?: { formats: Format[]; output: string; pdfSource?: PdfSource };
}

/** What the Convert tab shows. */
export const work = $state<{
  /** `home` before any file, `picker` while a profile is chosen, `work` with a file open. */
  stage: "home" | "picker" | "work";
  /** The file the picker shows. */
  picking: OpenedFile | null;
  /** The picker changes the profile of the work screen's file, rather than opening a file. */
  changing: boolean;
  /** The file of the work screen, if any; it stays while the picker changes its profile. */
  session: WorkSession | null;
}>({ stage: "home", picking: null, changing: false, session: null });

/**
 * What the profile picker reads from other screens: how often each profile was used, for
 * "Most used". The history of the home page (WP-38) sets it; until then the group is hidden.
 */
export const pickerHooks: { mostUsed: () => { id: string; count: number }[] | undefined } = {
  mostUsed: () => undefined,
};

let opening = 0;
let sessions = 0;

/**
 * Opens a file in the Convert tab: the profile picker first, then the work screen. A file
 * that Formwork does not convert gives a message instead.
 */
export async function openFile(path: string, options: OpenOptions = {}): Promise<void> {
  nav.showTab("convert");
  opening += 1;
  const mine = opening;
  if (!inputFormat(path)) {
    showToast({
      tone: "error",
      message: t("work.unsupported", { name: fileName(path) }),
      detail: t("work.unsupportedHint"),
    });
    return;
  }
  const [choice, detected] = await Promise.all([
    documentsApi.documentChoice(path).catch(() => null),
    documentsApi.detectLanguage(path).catch(() => null),
  ]);
  if (mine !== opening) return;
  work.picking = {
    path,
    named: choice?.profile ?? null,
    namedTheme: choice?.theme ?? null,
    pdfAsked: choice?.pdf ?? null,
    pdfEngine: choice?.pdf_engine ?? null,
    math: choice?.math ?? null,
    mermaid: choice?.mermaid ?? null,
    detected,
    folderProfile: options.folderProfile,
    folderOutput: options.folderOutput,
  };
  work.changing = false;
  work.stage = "picker";
}

/**
 * The profile variant "Convert again" uses: the one of the last conversion. A built-in
 * theme whose language was not known (`und`) takes the language the file states or seems
 * to be in now, as the picker gives it to a file opened afresh.
 */
export function rerunProfile(conversion: Conversion, detected: DetectedLanguage | null): WorkProfile {
  if (!conversion.theme) return { id: conversion.profile, lang: conversion.lang, reason: "picked" };
  const lang = knownLanguage(conversion.lang) || (detected?.lang ?? "");
  return { id: conversion.theme, lang, reason: "picked", theme: true };
}

/**
 * Converts a file again as it was last converted (the home page's "Convert again"): the
 * work screen opens with its profile, variant (`rerunProfile`), formats, PDF source and
 * output, and converts at once through the same steps as the Convert button,
 * existing-file question included. The document's PDF choices and language are read
 * again, so that a PDF from Word stays from Word against its `formwork: pdf: theme`. The
 * options give the pinned folder's output, the default one of the work screen.
 */
export async function reconvertFile(conversion: Conversion, options: OpenOptions = {}): Promise<void> {
  nav.showTab("convert");
  opening += 1;
  const mine = opening;
  const [choice, detected] = await Promise.all([
    documentsApi.documentChoice(conversion.input).catch(() => null),
    documentsApi.detectLanguage(conversion.input).catch(() => null),
  ]);
  if (mine !== opening) return;
  sessions += 1;
  work.session = {
    id: sessions,
    file: {
      path: conversion.input,
      named: null,
      namedTheme: null,
      pdfAsked: choice?.pdf ?? null,
      pdfEngine: choice?.pdf_engine ?? null,
      math: choice?.math ?? null,
      mermaid: choice?.mermaid ?? null,
      detected,
      folderOutput: options.folderOutput,
    },
    profile: rerunProfile(conversion, detected),
    rerun: { formats: conversion.formats, output: conversion.output, pdfSource: sourceOf(conversion.pdf_engine) },
  };
  work.picking = null;
  work.changing = false;
  work.stage = "work";
}

/** Closes the file of the work screen and goes back to the home page. */
export function closeFile(): void {
  opening += 1;
  work.session = null;
  work.picking = null;
  work.changing = false;
  work.stage = "home";
}

/** Opens the picker on the file of the work screen, to change its profile. */
export function changeProfile(): void {
  if (!work.session) return;
  work.picking = work.session.file;
  work.changing = true;
  work.stage = "picker";
}

/**
 * Uses a profile variant for the file of the picker and shows the work screen. A change of
 * profile keeps the session, so what the user typed stays; an opened file starts a new one.
 */
export function useProfile(profile: WorkProfile): void {
  const file = work.picking;
  if (!file) return;
  if (work.changing && work.session) {
    work.session = { ...work.session, profile };
  } else {
    sessions += 1;
    work.session = { id: sessions, file, profile };
  }
  work.picking = null;
  work.stage = "work";
}

/** Uses another variant of the profile of the work screen; the form keeps its values. */
export function useVariant(lang: string): void {
  if (work.session) work.session = { ...work.session, profile: { ...work.session.profile, lang } };
}

/** Closes the picker: back to the work screen when a file is open, else home. */
export function closePicker(): void {
  opening += 1;
  work.picking = null;
  work.stage = work.session ? "work" : "home";
}

/** What made a PDF, as the result and the messages say it: "PDF exported with Word", or from the theme. */
export function pdfMadeBy(maker: PdfMaker): string {
  return maker === "theme" ? t("work.pdfFromTheme") : t("work.pdfWith", { engine: ENGINE_NAMES[maker] });
}

/** Where a PDF comes from, as a short tag after its name in the lists: "Word" or "thème". */
export function pdfSourceTag(maker: PdfMaker): string {
  return maker === "theme" ? t("output.tagTheme") : t("output.tagWord");
}

/** "Show in folder", named after the file manager of the OS: Finder, Explorer or the folder. */
export function revealLabel(): string {
  const agent = navigator.userAgent;
  if (/Mac OS X|Macintosh/.test(agent)) return t("work.revealFinder");
  if (/Windows/.test(agent)) return t("work.revealExplorer");
  return t("work.revealFolder");
}

/** The message of a conversion of `input` done, with Open and Show in folder (08-03). */
export function toastConverted(input: string, converted: Converted): void {
  const formats = resultFiles(converted)
    .filter((file) => file.kind === "document" || file.kind === "pdf" || file.kind === "html")
    .map((file) => {
      if (file.kind === "pdf") return file.engine ? `PDF (${pdfSourceTag(file.engine)})` : "PDF";
      if (file.kind === "html") return t("work.webPage");
      return t(inputFormat(input) === "md" ? "work.word" : "work.markdown");
    });
  const main = converted.output;
  showToast({
    message: t("work.converted", { name: fileStem(input) }),
    detail: `${formats.join(" · ")} · ${fileName(folderOf(main))}`,
    actions: [
      { label: t("convert.open"), run: () => void convertApi.openPath(main).catch(showFailure) },
      { label: revealLabel(), run: () => void convertApi.revealPath(main).catch(showFailure) },
    ],
  });
}
