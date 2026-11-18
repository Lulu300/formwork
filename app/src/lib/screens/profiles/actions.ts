// Profile actions shared by the list, the preview window and the editor: export to a file
// and tell profile files apart.

import { save } from "@tauri-apps/plugin-dialog";

import * as api from "$lib/api";
import { t } from "$lib/i18n/current.svelte";
import { PROFILE_EXTENSIONS } from "$lib/profiles";
import { noteWarnings } from "$lib/profiles.svelte";
import { showToast } from "$lib/ui/toasts.svelte";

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
  const written = await api.exportProfile(profile.id, out, true);
  noteWarnings(written.warnings);
  showToast({ message: t("profiles.exported", { name: profile.name }) });
}

/** Whether a dropped file is a profile file to import. */
export function isProfileFile(path: string): boolean {
  return PROFILE_EXTENSIONS.some((extension) => path.toLowerCase().endsWith(`.${extension}`));
}
