// The exports of Settings › Advanced, each asked from a button and from the window that
// offers a copy first: every profile before deleting them, the settings before a reset.

import { save as saveDialog } from "@tauri-apps/plugin-dialog";

import * as api from "$lib/api";
import { writeOrAsk } from "$lib/dialogs";
import { t } from "$lib/i18n/current.svelte";
import { showToast } from "$lib/ui/toasts.svelte";
import { bundleName } from "./sections";

/**
 * Asks where to write every installed profile and writes them as one bundle, after the user
 * confirms replacing an existing file. `true` once written; `false` when the user cancels.
 * A failure rejects with the command error.
 */
export async function exportEveryProfile(): Promise<boolean> {
  const out = await saveDialog({
    defaultPath: bundleName(t("settings.bundleBase"), new Date()),
    filters: [{ name: t("settings.bundleFilter"), extensions: ["formwork-profiles"] }],
  });
  if (!out) return false;
  const written = await writeOrAsk((force) => api.exportAllProfiles(out, force));
  if (!written) return false;
  const { value: ids, warnings } = written.value;
  showToast({
    message: [
      t("settings.profilesExported", { count: ids.length }),
      ...warnings.map((warning) => `${warning.id}: ${warning.message}`),
    ].join("\n"),
  });
  return true;
}

/**
 * Asks where to write the settings and writes them, after the user confirms replacing an
 * existing file. `true` once written; `false` when the user cancels.
 */
export async function exportSettingsFile(): Promise<boolean> {
  const out = await saveDialog({
    defaultPath: "formwork-settings.json",
    filters: [{ name: t("settings.settingsFilter"), extensions: ["json"] }],
  });
  if (!out) return false;
  const written = await writeOrAsk((force) => api.exportSettings(out, force));
  if (!written) return false;
  showToast({ message: t("settings.settingsExported") });
  return true;
}
