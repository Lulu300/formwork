// Profile actions shared by the list, the preview window, the editor and the Convert
// screen: export to a file, start a Markdown document, and tell profile files apart.

import { save } from "@tauri-apps/plugin-dialog";

import * as api from "$lib/api";
import { fileName } from "$lib/convert";
import { t } from "$lib/i18n/current.svelte";
import { PROFILE_EXTENSIONS } from "$lib/profiles";
import { noteWarnings, reloadProfiles } from "$lib/profiles.svelte";
import { showToast } from "$lib/ui/toasts.svelte";
import { revealLabel } from "$lib/work.svelte";

/** Deletes the installed profile, refreshes the list and says so. A failure rejects with the command error. */
export async function deleteProfile(profile: api.ProfileFamily): Promise<void> {
  await api.removeProfile(profile.id);
  await reloadProfiles();
  showToast({ message: t("delete.done", { name: profile.name }) });
}

/**
 * Asks where to write the profile and exports it. The save dialog already asks before
 * replacing an existing file, so the export replaces it without asking again. A message
 * says where it went; its warnings join the list notes. A failure rejects with the
 * command error.
 */
export async function exportProfileFile(profile: api.ProfileFamily): Promise<void> {
  const out = await save({
    defaultPath: `${profile.id}.formwork-profile`,
    filters: [{ name: t("profile.exportFilter"), extensions: ["formwork-profile"] }],
  });
  if (!out) return;
  const written = await api.exportProfile(profile.id, out);
  noteWarnings(written.warnings);
  showToast({ message: t("profiles.exported", { name: profile.name }) });
}

/**
 * Asks where to save a Markdown starter for the profile `id` in the language `lang` and
 * writes it (SPEC §6.2). The save dialog opens in `folder` when given, e.g. the folder of
 * the open file, and already asks before replacing a file. A message names the file, with
 * its warnings, and offers to show it in its folder. A failure rejects with the command
 * error.
 */
export async function newMarkdownDocument(id: string, lang: string, folder?: string): Promise<void> {
  const name = `${id}-${lang}.md`;
  const out = await save({
    defaultPath: folder ? `${folder}${folder.includes("\\") ? "\\" : "/"}${name}` : name,
    filters: [{ name: t("starter.filter"), extensions: ["md"] }],
  });
  if (!out) return;
  const { value: path, warnings } = await api.newDocument(id, lang, out);
  const reveal = () =>
    api.revealPath(path).catch((e) => showToast({ tone: "error", message: api.commandError(e).message }));
  showToast({
    message: t("starter.written", { name: fileName(path) }),
    detail: warnings.map((warning) => `${warning.id}: ${warning.message}`).join("\n") || undefined,
    actions: [{ label: revealLabel(), run: () => void reveal() }],
  });
}

/** Whether a dropped file is a profile file to import. */
export function isProfileFile(path: string): boolean {
  return PROFILE_EXTENSIONS.some((extension) => path.toLowerCase().endsWith(`.${extension}`));
}
