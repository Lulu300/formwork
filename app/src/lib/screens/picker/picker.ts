// Profile picker logic that does not touch the UI (D19): the profile shown first and
// preselected, the variant a click picks, and the groups of cards.

import type { BuiltInTheme } from "$lib/api/convert";
import type { ProfileFamily } from "$lib/api/profile";
import { type PartsFilter, filterByParts } from "$lib/parts";
import { filterProfiles, folded, type GroupBy, groupProfiles } from "$lib/profiles/list";

/** Why a profile is preselected: the file names it, the pinned folder sets it, or the Settings default. */
export type PreselectReason = "file" | "folder" | "default";

/** The profile shown first and preselected, in the variant to use; or a built-in theme. */
export interface Preselection {
  id: string;
  /** The variant language, when the file or the folder says it. */
  lang?: string;
  reason: PreselectReason;
  /** `id` names a built-in theme (a pinned folder's). */
  theme?: boolean;
}

/** What the preselection is chosen from. */
export interface PreselectSources {
  /** The profile the file names, installed or not. */
  named: string | null;
  /** The language the file states, used with the profile it names. */
  namedLang?: string;
  /** The built-in theme the file names (`formwork: theme`), which wins over its profile. */
  namedTheme?: string | null;
  /** The file is Markdown: only Markdown converts with a built-in theme. */
  markdown?: boolean;
  /** The profile of the pinned folder the file comes from (WP-38); with `theme`, a built-in theme. */
  folder?: { id: string; lang?: string; theme?: boolean };
  /** The Settings default profile; `null` for the built-in `default`. */
  defaultProfile: string | null;
  /** The ids that can be picked. */
  available: string[];
  /** The ids of the built-in themes that can be picked. */
  themes?: string[];
}

/**
 * The profile to preselect (D19): the built-in theme a Markdown file names, else the
 * profile it names, else the folder's (its built-in theme for Markdown only), else the
 * Settings default, else the built-in `default`; each only when it can be picked. `null`
 * when none can: the user picks.
 */
export function preselect(sources: PreselectSources): Preselection | null {
  const { named, folder, defaultProfile, available } = sources;
  const theme = (id: string | null | undefined) => sources.markdown && !!id && !!sources.themes?.includes(id);
  if (theme(sources.namedTheme)) return { id: sources.namedTheme as string, reason: "file", theme: true };
  if (named !== null && available.includes(named)) {
    return { id: named, lang: sources.namedLang, reason: "file" };
  }
  if (folder?.theme) {
    if (theme(folder.id)) return { id: folder.id, reason: "folder", theme: true };
  } else if (folder && available.includes(folder.id)) {
    return { id: folder.id, lang: folder.lang, reason: "folder" };
  }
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
export function variantFor(profile: ProfileFamily, detected?: string | null, wanted?: string): string {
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
  profiles: ProfileFamily[];
}

/** How many profiles "Most used" shows at most. */
export const MOST_USED_MAX = 8;

/**
 * The groups of the picker for the profiles shown: "Most used" first when the history
 * gives counts (most used first, at most `MOST_USED_MAX`), then the profiles grouped by
 * organization or kind. The search and the "Outputs" filter narrow both; the filter keeps
 * the built-in `default` and the profiles `keep` names.
 */
export function pickerGroups(
  profiles: ProfileFamily[],
  options: {
    by: GroupBy;
    search: string;
    parts?: PartsFilter;
    keep?: string[];
    mostUsed?: { id: string; count: number }[];
  },
): PickerGroup[] {
  const filtered = filterByParts(profiles, options.parts ?? "all", options.keep);
  const shown = filterProfiles(filtered, { search: options.search, lang: "" });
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

/**
 * The built-in themes the picker shows under "Built-in themes" (V4-D12): none with the
 * "Word" filter, else those whose name or purpose the search matches, in their order.
 */
export function pickerThemes(themes: BuiltInTheme[], search: string, parts: PartsFilter): BuiltInTheme[] {
  if (parts === "word") return [];
  const words = folded(search).split(/\s+/).filter(Boolean);
  return themes.filter((theme) => {
    const text = folded(`${theme.name} ${theme.purpose} ${theme.id}`);
    return words.every((word) => text.includes(word));
  });
}
