// The app settings (SPEC §14), shared by the screens: the Settings screen changes them,
// the Convert screen reads them.

import * as api from "./api";
import { pickLanguage } from "./i18n";
import { setLanguage } from "./i18n/current.svelte";
import { reloadProfiles } from "./profiles.svelte";

/** The settings in effect, and what loading them found. Change them with `changeSettings`. */
export const appSettings = $state<api.LoadedSettings>({
  settings: { default_profile: null, pdf_engine: null, output_folder: null, language: null },
  file: "",
  unreadable: false,
  missing_profile: null,
});

/** Reads the settings file again. */
export async function loadSettings(): Promise<void> {
  Object.assign(appSettings, await api.settings());
}

/**
 * Changes some settings and saves them at once. Saving replaces the file, so an unreadable
 * file or a default profile that is gone is no longer reported. A new language applies at
 * once, to the profile notes too.
 */
export async function changeSettings(change: Partial<api.Settings>): Promise<void> {
  const next = { ...appSettings.settings, ...change };
  await api.saveSettings(next);
  appSettings.settings = next;
  appSettings.unreadable = false;
  appSettings.missing_profile = null;
  if ("language" in change) {
    await applyLanguage();
    await reloadProfiles();
  }
}

/** Applies the UI language of the settings, else the OS one, to the window and the engine messages. */
export async function applyLanguage(): Promise<void> {
  const language =
    appSettings.settings.language ?? pickLanguage(await api.locale().catch(() => ""));
  setLanguage(language);
  await api.setLanguage(language);
}
