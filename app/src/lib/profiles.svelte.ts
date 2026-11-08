// The profile list shared by the screens: the Convert screen picks from it, the Profiles
// screen shows and changes it.

import { open } from "@tauri-apps/plugin-dialog";

import * as api from "./api";
import { installOrAsk } from "./dialogs";
import { t } from "./i18n/current.svelte";

/** What the profile list holds. */
export interface ProfileList {
  /** The installed profiles and the built-in `default`, sorted by id. */
  profiles: api.Profile[];
  /** `default` is the built-in profile, not an installed one. */
  builtInDefault: boolean;
  /** One `PRF-01: message` line per profile file that could not be read, in the UI language. */
  notes: string[];
}

/** The profile list. Read it anywhere; refresh it with `reloadProfiles` after a change. */
export const profileList = $state<ProfileList>({ profiles: [], builtInDefault: true, notes: [] });

/**
 * Reads the profile list again: after an import, an edit or a removal, or when the UI
 * language changes (the notes are in it). On failure the list keeps its last value and the
 * promise rejects with the command error.
 */
export async function reloadProfiles(): Promise<void> {
  const [listed, installed] = await Promise.all([api.listProfiles(), api.isInstalled("default")]);
  profileList.profiles = listed.value;
  profileList.builtInDefault = !installed;
  profileList.notes = listed.warnings.map((warning) => `${warning.id}: ${warning.message}`);
}

/**
 * Asks for a `.formwork-profile` file and installs it, after the user confirms replacing an
 * installed profile with the same id. Reloads the list. `undefined` when the user cancels;
 * a failure rejects with the command error.
 */
export async function importProfileFile(): Promise<api.Profile | undefined> {
  const file = await open({
    multiple: false,
    directory: false,
    filters: [{ name: t("profile.filter"), extensions: ["formwork-profile"] }],
  });
  if (!file) return undefined;
  const imported = await installOrAsk((force) => api.importProfile(file, force));
  if (imported) await reloadProfiles();
  return imported;
}
