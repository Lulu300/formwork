// The conversion history of the app (D20), shared by the home page, the pinned folders
// and the profile picker: the recent files with their status, the "most used" profiles,
// and a conversion run again in one click.

import * as api from "./api";
import { fileName } from "./convert";
import { writeOrAsk } from "./dialogs";
import { t } from "./i18n/current.svelte";
import { appSettings } from "./settings.svelte";
import { showToast } from "./ui/toasts.svelte";

/** The most recent files a list may show (Settings › Home). */
const MOST_RECENTS = 20;

/** The recent files, newest first, with their status. Read again with `reloadHistory`. */
export const history = $state<{ recents: api.Conversion[] }>({ recents: [] });

/** Reads the recent files and their status again. */
export async function reloadHistory(): Promise<void> {
  history.recents = await api.recentFiles(MOST_RECENTS);
}

/**
 * The profiles the history used, most used first, with how many conversions used each:
 * the "Les plus utilisés" group of the profile picker. Empty before the first conversion.
 */
export function mostUsedProfiles(): Promise<api.ProfileUse[]> {
  return api.mostUsedProfiles();
}

/** Removes a file from the recent files ("Remove from list"). */
export async function forgetFile(input: string): Promise<void> {
  await api.forgetFile(input);
  await reloadHistory();
}

/** Says where a missing file went ("Locate…"): its conversions follow it. */
export async function relocateFile(from: string, to: string): Promise<void> {
  await api.relocateFile(from, to);
  await reloadHistory();
}

/** Empties the history; the files stay on disk. */
export async function clearHistory(): Promise<void> {
  await api.clearHistory();
  history.recents = [];
}

/**
 * What converting `conversion` again asks: the same file, profile, variant, formats and
 * output, with the PDF engine and the existing-file rule of the settings (`fail` asks).
 */
export function reconvertRequest(conversion: api.Conversion, settings: api.Settings): api.ConvertRequest {
  return {
    input: conversion.input,
    profile: conversion.profile,
    lang: conversion.lang,
    to: conversion.formats,
    output: conversion.output,
    pdf_engine: settings.pdf_engine ?? undefined,
    on_existing: settings.on_existing === "fail" ? undefined : settings.on_existing,
  };
}

/**
 * Converts a file again as it was last converted. An existing output is replaced only
 * after the user confirms, when the settings ask. Says the outcome in a message, and reads
 * the history again. Resolves with what was written; `null` when the user declined.
 */
export async function reconvert(conversion: api.Conversion): Promise<api.Converted | null> {
  const request = reconvertRequest(conversion, appSettings.settings);
  try {
    const written = await writeOrAsk((force) => api.convert(force ? { ...request, force } : request));
    if (!written) return null;
    const output = written.value.value.output;
    showToast({
      message: t("home.converted", { name: fileName(conversion.input) }),
      action: { label: t("home.open"), run: () => void api.openPath(output).catch(() => undefined) },
    });
    return written.value.value;
  } catch (failure) {
    showToast({ message: t("error.prefix", { message: api.commandError(failure).message }), tone: "error" });
    return null;
  } finally {
    await reloadHistory().catch(() => undefined);
  }
}
