// The app settings (SPEC §14), shared by the screens: the Settings screen changes them,
// the other screens and the appearance read them.

import type { LoadedSettings, Settings } from "./api/settings";
import * as appApi from "./api/app";
import * as settingsApi from "./api/settings";
import { pickLanguage } from "./i18n/format";
import { loadLanguage } from "./i18n/current.svelte";
import { reloadProfiles } from "./profiles.svelte";

/** The settings of a missing file, as the backend gives them (`settings::Settings::default`). */
export const DEFAULT_SETTINGS: Settings = {
  default_profile: null,
  pdf_engine: null,
  output_folder: null,
  chosen_folder: null,
  language: null,
  theme: "auto",
  dark_variant: "dark",
  ui_scale: 100,
  start_view: "advanced",
  folder_column: "left",
  recent_count: 5,
  default_formats: ["docx"],
  on_existing: "fail",
  after_conversion: "show_result",
  organization: null,
  check_updates: true,
  watch_fonts: true,
  font_folders: [],
};

/** The settings in effect, and what loading them found. Change them with `changeSettings`. */
export const appSettings = $state<LoadedSettings>({
  settings: { ...DEFAULT_SETTINGS },
  file: "",
  unreadable: false,
  missing_profile: null,
  missing_folders: [],
});

/** Reads the settings file again. */
export async function loadSettings(): Promise<void> {
  Object.assign(appSettings, await settingsApi.settings());
}

/**
 * Reads again which default profile the settings file names, and whether it is still
 * installed, as at load: after a profile was added or removed outside the app.
 */
export async function reloadDefaultProfile(): Promise<void> {
  const loaded = await settingsApi.settings();
  appSettings.settings.default_profile = loaded.settings.default_profile;
  appSettings.missing_profile = loaded.missing_profile;
}

/**
 * Changes some settings and saves them at once. Saving replaces the file, so an unreadable
 * file or a default profile that is gone is no longer reported. A new language applies at
 * once, to the profile notes too.
 */
export async function changeSettings(change: Partial<Settings>): Promise<void> {
  const next = { ...appSettings.settings, ...change };
  await settingsApi.saveSettings(next);
  appSettings.settings = next;
  appSettings.unreadable = false;
  appSettings.missing_profile = null;
  appSettings.missing_folders = appSettings.missing_folders.filter(
    (folder) => folder === next.output_folder || folder === next.chosen_folder,
  );
  if ("language" in change) await languageChanged();
}

/**
 * Puts settings the backend wrote in effect, e.g. after an import or a reset: the
 * language and the profile notes follow them.
 */
export async function useSettings(loaded: LoadedSettings): Promise<void> {
  Object.assign(appSettings, loaded);
  await languageChanged();
}

/** Applies the UI language of the settings, else the OS one, to the window and the engine messages. */
export async function applyLanguage(): Promise<void> {
  const language =
    appSettings.settings.language ?? pickLanguage(await appApi.locale().catch(() => ""));
  await Promise.all([loadLanguage(language), appApi.setLanguage(language)]);
}

async function languageChanged(): Promise<void> {
  await applyLanguage();
  await reloadProfiles();
}
