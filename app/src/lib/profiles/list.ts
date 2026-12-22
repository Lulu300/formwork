// The profile list: its grouping and filters, the names of profiles and their languages.

import type { ProfileFamily } from "../api/profile";

/** What the profile list is grouped by. */
export type GroupBy = "organization" | "kind";

/** A group of the profile list; `name` is `null` for the profiles without one. */
export interface ProfileGroup {
  name: string | null;
  profiles: ProfileFamily[];
}

/** What narrows the profile list. */
export interface ProfileFilter {
  /** Matched against the name, organization and kind, ignoring case and accents. */
  search: string;
  /** A language the profile must have; empty for any. */
  lang: string;
}

/** What names a profile in a list: its name, organization and kind. */
type ProfileLabels = Pick<ProfileFamily, "name" | "organization" | "kind">;

/** A profile's full name: `Acme — Rapport technique`, or the name alone without an organization. */
export function profileTitle(profile: ProfileLabels): string {
  return profile.organization ? `${profile.organization} — ${profile.name}` : profile.name;
}

/**
 * The line under a profile's name: its organization, its kind and the `extra` texts that
 * are not empty, separated by ` · `; empty when there is none.
 */
export function profileDetails(profile: Omit<ProfileLabels, "name">, ...extra: (string | null | undefined)[]): string {
  return [profile.organization, profile.kind, ...extra].filter(Boolean).join(" · ");
}

/** `text` in lower case without accents, to compare what users type. */
export function folded(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .trim();
}

/** The profiles that `filter` keeps, in their order. */
export function filterProfiles(
  profiles: ProfileFamily[],
  filter: ProfileFilter,
): ProfileFamily[] {
  const words = folded(filter.search).split(/\s+/).filter(Boolean);
  return profiles.filter((profile) => {
    if (filter.lang && !(filter.lang in profile.variants)) return false;
    const text = folded([profile.name, profile.organization, profile.kind].join(" "));
    return words.every((word) => text.includes(word));
  });
}

/** The value `by` of a profile, `null` when it has none. */
function groupValue(profile: ProfileFamily, by: GroupBy): string | null {
  const value = profile[by]?.trim();
  return value ? value : null;
}

/**
 * The profiles grouped by organization or kind, groups in alphabetical order with the
 * profiles without one last, and each group's profiles by name. Values that differ only
 * by case or accents form one group, named as its first profile writes it.
 */
export function groupProfiles(profiles: ProfileFamily[], by: GroupBy): ProfileGroup[] {
  const groups = new Map<string, ProfileGroup>();
  for (const profile of profiles) {
    const name = groupValue(profile, by);
    const key = name === null ? "" : folded(name);
    const group = groups.get(key) ?? { name, profiles: [] };
    group.profiles.push(profile);
    groups.set(key, group);
  }
  const byName = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: "base" });
  return [...groups.values()]
    .map((group) => ({ ...group, profiles: group.profiles.toSorted((a, b) => byName(a.name, b.name)) }))
    .toSorted((a, b) => (a.name === null ? 1 : b.name === null ? -1 : byName(a.name, b.name)));
}

/** Each language of the profiles with how many profiles have it, most used first. */
export function languageCounts(profiles: ProfileFamily[]): { lang: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const profile of profiles) {
    for (const lang of Object.keys(profile.variants)) counts.set(lang, (counts.get(lang) ?? 0) + 1);
  }
  return [...counts]
    .map(([lang, count]) => ({ lang, count }))
    .toSorted((a, b) => b.count - a.count || a.lang.localeCompare(b.lang));
}

/** The organizations or kinds already used, once each, in alphabetical order: what input suggests (D4). */
export function usedValues(profiles: ProfileFamily[], by: GroupBy): string[] {
  return groupProfiles(profiles, by)
    .map((group) => group.name)
    .filter((name): name is string => name !== null);
}

/** The languages a profile can be added, with month and day names in Formwork (D9). */
export const LANGUAGES = ["fr", "en", "de", "es", "it", "nl", "pt"];

/** `lang`, or empty for `und`, the code of a document whose language is not known. */
export function knownLanguage(lang: string): string {
  return lang === "und" ? "" : lang;
}

/**
 * The name of a language, e.g. `Deutsch` for `de`: in itself and capitalized for a list of
 * languages, or as a sentence of the language `within` writes it (`allemand` in French).
 * The code when unknown.
 */
export function languageName(lang: string, within?: string): string {
  // `und`, a template that states no language, has no name: Intl calls it "Root".
  if (lang === "und") return lang.toUpperCase();
  try {
    const name = new Intl.DisplayNames([within ?? lang], { type: "language" }).of(lang);
    if (name && name !== lang) {
      return within ? name : name.charAt(0).toLocaleUpperCase(lang) + name.slice(1);
    }
  } catch {
    // Not a language tag: shown as it is.
  }
  return lang.toUpperCase();
}
