// Profile picker logic that does not touch the UI (D19): the profile shown first and
// preselected, the variant a click picks, and the groups of cards.

import type * as api from "$lib/api";
import { filterProfiles, type GroupBy, groupProfiles } from "$lib/profiles";

/** Why a profile is preselected: the file names it, the pinned folder sets it, or the Settings default. */
export type PreselectReason = "file" | "folder" | "default";

/** The profile shown first and preselected, in the variant to use. */
export interface Preselection {
  id: string;
  /** The variant language, when the file or the folder says it. */
  lang?: string;
  reason: PreselectReason;
}

/** What the preselection is chosen from. */
export interface PreselectSources {
  /** The profile the file names, installed or not. */
  named: string | null;
  /** The language the file states, used with the profile it names. */
  namedLang?: string;
  /** The profile of the pinned folder the file comes from (WP-38). */
  folder?: { id: string; lang?: string };
  /** The Settings default profile; `null` for the built-in `default`. */
  defaultProfile: string | null;
  /** The ids that can be picked. */
  available: string[];
}

/**
 * The profile to preselect (D19): the one the file names, else the folder's, else the
 * Settings default, else the built-in `default`; each only when it can be picked. `null`
 * when none can: the user picks.
 */
export function preselect(sources: PreselectSources): Preselection | null {
  const { named, folder, defaultProfile, available } = sources;
  if (named !== null && available.includes(named)) {
    return { id: named, lang: sources.namedLang, reason: "file" };
  }
  if (folder && available.includes(folder.id)) return { id: folder.id, lang: folder.lang, reason: "folder" };
  for (const id of [defaultProfile, "default"]) {
    if (id !== null && available.includes(id)) return { id, reason: "default" };
  }
  return null;
}

/** The primary language subtag of a tag: `fr-FR` → `fr`. */
const primary = (tag: string) => tag.toLowerCase().split(/[-_]/)[0];

/**
 * The variant of `profile` to use: `wanted` when the profile has it, else the variant of
 * the detected language (exact tag, then its primary subtag), else the default one.
 */
export function variantFor(profile: api.ProfileFamily, detected?: string | null, wanted?: string): string {
  const languages = Object.keys(profile.variants);
  if (wanted && languages.includes(wanted)) return wanted;
  if (detected) {
    const exact = languages.find((lang) => lang.toLowerCase() === detected.toLowerCase());
    const close = languages.find((lang) => primary(lang) === primary(detected));
    if (exact ?? close) return (exact ?? close) as string;
  }
  return profile.default_lang;
}

/** A group of cards of the picker. */
export interface PickerGroup {
  /** Identifies the group, also when it is folded. */
  key: string;
  /** `most-used` first, then the organizations or kinds. */
  kind: "most-used" | "group";
  /** The organization or kind; `null` for the profiles without one and for "most used". */
  name: string | null;
  profiles: api.ProfileFamily[];
}

/** How many profiles "Most used" shows at most. */
export const MOST_USED_MAX = 8;

/**
 * The groups of the picker for the profiles shown: "Most used" first when the history
 * gives counts (most used first, at most `MOST_USED_MAX`), then the profiles grouped by
 * organization or kind. The search narrows both.
 */
export function pickerGroups(
  profiles: api.ProfileFamily[],
  options: { by: GroupBy; search: string; mostUsed?: { id: string; count: number }[] },
): PickerGroup[] {
  const shown = filterProfiles(profiles, { search: options.search, lang: "" });
  const groups: PickerGroup[] = [];
  const used = (options.mostUsed ?? [])
    .filter((entry) => entry.count > 0)
    .toSorted((a, b) => b.count - a.count)
    .flatMap((entry) => shown.find((profile) => profile.id === entry.id) ?? [])
    .slice(0, MOST_USED_MAX);
  if (used.length > 0) groups.push({ key: "most-used", kind: "most-used", name: null, profiles: used });
  for (const group of groupProfiles(shown, options.by)) {
    groups.push({ key: `group:${group.name ?? ""}`, kind: "group", name: group.name, profiles: group.profiles });
  }
  return groups;
}
