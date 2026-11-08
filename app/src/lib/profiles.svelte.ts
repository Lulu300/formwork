// The profile list shared by the screens: the Convert screen picks from it, the Profiles
// screen shows and changes it.

import * as api from "./api";

/** What the profile list holds. */
export interface ProfileList {
  /** The installed profiles and the built-in `default`, sorted by id. */
  profiles: api.Profile[];
  /** One `PRF-01: message` line per profile file that could not be read, in the UI language. */
  notes: string[];
}

/** The profile list. Read it anywhere; refresh it with `reloadProfiles` after a change. */
export const profileList = $state<ProfileList>({ profiles: [], notes: [] });

/**
 * Reads the profile list again: after an import or a removal, or when the UI language
 * changes (the notes are in it). On failure the list keeps its last value and the
 * promise rejects with the command error.
 */
export async function reloadProfiles(): Promise<void> {
  const listed = await api.listProfiles();
  profileList.profiles = listed.value;
  profileList.notes = listed.warnings.map((warning) => `${warning.id}: ${warning.message}`);
}
