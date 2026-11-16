// Profile actions shared by the list, the preview window and the editor: export to a file
// and choose files to import.

import { open, save } from "@tauri-apps/plugin-dialog";

import * as api from "$lib/api";
import { writeOrAsk } from "$lib/dialogs";
import { t } from "$lib/i18n/current.svelte";
import { PROFILE_EXTENSIONS } from "$lib/profiles";
import { noteWarnings } from "$lib/profiles.svelte";
import { showToast } from "$lib/ui/toasts.svelte";

/**
 * Asks where to write the profile and exports it, after the user confirms replacing an
 * existing file. A message says where it went; its warnings join the list notes. A failure
 * rejects with the command error.
 */
export async function exportProfileFile(profile: api.ProfileFamily): Promise<void> {
  const out = await save({
    defaultPath: `${profile.id}.formwork-profile`,
    filters: [{ name: t("profile.exportFilter"), extensions: ["formwork-profile"] }],
  });
  if (!out) return;
  const written = await writeOrAsk((force) => api.exportProfile(profile.id, out, force));
  if (!written) return;
  noteWarnings(written.value.warnings);
  showToast({ message: t("profiles.exported", { name: profile.name }) });
}

/** Asks for a profile file to import, one profile or a bundle; `null` when the user cancels. */
export async function chooseProfileFile(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [{ name: t("profile.filter"), extensions: PROFILE_EXTENSIONS }],
  });
}

/** Whether a dropped file is a profile file to import. */
export function isProfileFile(path: string): boolean {
  return PROFILE_EXTENSIONS.some((extension) => path.toLowerCase().endsWith(`.${extension}`));
}
