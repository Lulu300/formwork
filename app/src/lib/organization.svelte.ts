// The organization chosen in the top bar (D23), kept in the settings: the profile lists
// of every screen read their profiles through `shownProfiles`.

import type * as api from "./api/profile";
import { filterByOrganization } from "./organization";
import { profileList } from "./profiles.svelte";
import { appSettings, changeSettings } from "./settings.svelte";

/** The organization the lists show: `null` for all, `""` for the profiles without one. */
export function chosenOrganization(): string | null {
  return appSettings.settings.organization ?? null;
}

/** Chooses the organization the lists show, and saves it. */
export function chooseOrganization(organization: string | null): Promise<void> {
  return changeSettings({ organization });
}

/**
 * The listed profiles the chosen organization keeps, with `default` and the profiles
 * `keep` names, such as the one a file names. Reactive.
 */
export function shownProfiles(keep: string[] = []): api.ProfileFamily[] {
  return filterByOrganization(profileList.profiles, chosenOrganization(), keep);
}
