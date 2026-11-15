// The app settings (SPEC §14), shared by the screens: the Settings screen changes them,
// the Convert screen and the appearance read them.

import * as api from "./api";
import { type Appearance, DEFAULT_APPEARANCE } from "./appearance";
import { pickLanguage } from "./i18n";
import { setLanguage } from "./i18n/current.svelte";
import { reloadProfiles } from "./profiles.svelte";

/** Every setting the window receives and saves: those of `api.Settings` and the appearance. */
export type AppSettings = api.Settings & Appearance;

/** The settings and what loading them found, with the appearance settings. */
export interface LoadedAppSettings extends Omit<api.LoadedSettings, "settings"> {
  settings: AppSettings;
}

/** The settings in effect, and what loading them found. Change them with `changeSettings`. */
export const appSettings = $state<LoadedAppSettings>({
  settings: {
    default_profile: null,
    pdf_engine: null,
    output_folder: null,
    language: null,
    ...DEFAULT_APPEARANCE,
  },
  file: "",
  unreadable: false,
  missing_profile: null,
});

/** Reads the settings file again. */
export async function loadSettings(): Promise<void> {
  // The backend sends the appearance settings too (`settings.rs`), with their defaults.
  Object.assign(appSettings, (await api.settings()) as LoadedAppSettings);
}

/**
 * Changes some settings and saves them at once. Saving replaces the file, so an unreadable
 * file or a default profile that is gone is no longer reported. A new language applies at
 * once, to the profile notes too.
 */
export async function changeSettings(change: Partial<AppSettings>): Promise<void> {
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
