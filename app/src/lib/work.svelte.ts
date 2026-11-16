// The flow of the Convert tab (D19): a file opened goes through the profile picker to the
// work screen. The home page (WP-38), drops and "Choose a file…" all call `openFile`.

import * as api from "./api";
import { fileName, inputFormat } from "./convert";
import { t } from "./i18n/current.svelte";
import { nav } from "./nav.svelte";
import type { PreselectReason } from "./screens/picker/picker";
import { showToast } from "./ui/toasts.svelte";

/** How a file is opened. */
export interface OpenOptions {
  /** The profile of the pinned folder the file comes from, preselected after the file's own. */
  folderProfile?: { id: string; lang?: string };
}

/** A file on its way to the work screen: what the picker shows and preselects from. */
export interface OpenedFile {
  path: string;
  /** The profile the file names, installed or not. */
  named: string | null;
  /** The language the file states or seems to be in. */
  detected: api.DetectedLanguage | null;
  folderProfile?: OpenOptions["folderProfile"];
}

/** The profile variant of the work screen, and why it is the one used. */
export interface WorkProfile {
  id: string;
  lang: string;
  /** `picked` once the user chose it in the picker. */
  reason: PreselectReason | "picked";
}

/** What the work screen converts: a file with a profile variant. */
export interface WorkSession {
  /** Changes with each new file, so the screen starts afresh. */
  id: number;
  file: OpenedFile;
  profile: WorkProfile;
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
  const [named, detected] = await Promise.all([
    api.documentProfile(path).catch(() => null),
    api.detectLanguage(path).catch(() => null),
  ]);
  if (mine !== opening) return;
  work.picking = { path, named, detected, folderProfile: options.folderProfile };
  work.changing = false;
  work.stage = "picker";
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

/** "Show in folder", named after the file manager of the OS: Finder, Explorer or the folder. */
export function revealLabel(): string {
  const agent = navigator.userAgent;
  if (/Mac OS X|Macintosh/.test(agent)) return t("work.revealFinder");
  if (/Windows/.test(agent)) return t("work.revealExplorer");
  return t("work.revealFolder");
}
