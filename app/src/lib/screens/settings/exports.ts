// The exports of Settings › Advanced, each asked from a button and from the window that
// offers a copy first: every profile before deleting them, the settings before a reset.
// The save dialog asks before replacing an existing file, so the exports do not ask again.

import { save as saveDialog } from "@tauri-apps/plugin-dialog";

import * as api from "#lib/api/settings.ts";
import { t } from "#lib/i18n/current.svelte.ts";
import { showToast } from "#lib/ui/toasts.svelte.ts";
import { bundleName } from "./sections";

/**
 * Asks where to write every installed profile and writes them as one bundle. `true` once
 * written; `false` when the user cancels. A failure rejects with the command error.
 */
export async function exportEveryProfile(): Promise<boolean> {
  const out = await saveDialog({
    defaultPath: bundleName(t("settings.bundleBase"), new Date()),
    filters: [{ name: t("settings.bundleFilter"), extensions: ["formwork-profiles"] }],
  });
  if (!out) return false;
  const { value: ids, warnings } = await api.exportAllProfiles(out);
  showToast({
    message: [
      t("settings.profilesExported", { count: ids.length }),
      ...warnings.map((warning) => `${warning.id}: ${warning.message}`),
    ].join("\n"),
  });
  return true;
}

/** Asks where to write the settings and writes them. `true` once written; `false` when the user cancels. */
export async function exportSettingsFile(): Promise<boolean> {
  const out = await saveDialog({
    defaultPath: "formwork-settings.json",
    filters: [{ name: t("settings.settingsFilter"), extensions: ["json"] }],
  });
  if (!out) return false;
  await api.exportSettings(out);
  showToast({ message: t("settings.settingsExported") });
  return true;
}
