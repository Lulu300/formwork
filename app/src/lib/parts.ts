// What a profile can produce (V4-D12): from its Word templates, its theme, or both. The
// chips of the profile lists, the "Outputs" filter and the work screen's formats read it.

import type * as api from "./api/profile";

/** What a profile, or one of its languages, can produce (`formwork_core::theme::Parts`). */
export type Parts = "word" | "theme" | "word+theme";

/** The "Outputs" filter of the profile lists: every profile, or those holding that part. */
export type PartsFilter = "all" | "word" | "theme";

/** The built-in theme a theme part starts from when its `base` is unset. */
export const DEFAULT_THEME = "paper";

/** The id of the built-in profile, which stays listed whatever the filter. */
const BUILT_IN = "default";

/** The parts of something with a Word template (`word`), a theme (`theme`), or both. */
function partsOf(word: boolean, theme: boolean): Parts {
  if (word && theme) return "word+theme";
  return theme ? "theme" : "word";
}

/** The languages of a profile that have a Word template, in profile order. */
export function wordLanguages(family: api.ProfileFamily): string[] {
  return Object.entries(family.variants)
    .filter(([, variant]) => variant.template !== undefined)
    .map(([lang]) => lang);
}

/** What a profile can produce: Word when one of its languages has a Word template, a theme when it has one. */
export function familyParts(family: api.ProfileFamily): Parts {
  return partsOf(wordLanguages(family).length > 0, family.theme !== undefined);
}

/** What the language `lang` of a profile can produce: its Word template, the profile's theme, or both. */
export function variantParts(family: api.ProfileFamily, lang: string): Parts {
  return partsOf(family.variants[lang]?.template !== undefined, family.theme !== undefined);
}

/**
 * What a conversion with the language `lang` of a profile can produce, the one rule of the
 * work screen and the pinned folders: that language's parts; for a language the profile
 * lacks, those of its default language, which the conversion takes instead (PRF-03);
 * with no language (a pinned folder that takes the document's), what any language makes.
 */
export function languageParts(family: api.ProfileFamily, lang: string | null | undefined): Parts {
  if (!lang) return familyParts(family);
  return variantParts(family, lang in family.variants ? lang : family.default_lang);
}

/** A language card of the editor's Général: the parts its WORD and THÈME lines show. */
export interface LanguageCard {
  lang: string;
  parts: Parts;
}

/**
 * The language cards of the editor's Général, in profile order; none for a profile
 * without a language, which shows the start area instead. `newWord`: a new profile
 * started from a Word template, whose variant has no template path until it is saved.
 */
export function languageCards(family: api.ProfileFamily, newWord = false): LanguageCard[] {
  return Object.keys(family.variants).map((lang) => ({
    lang,
    parts: newWord ? partsOf(true, family.theme !== undefined) : variantParts(family, lang),
  }));
}

/** Whether `parts` include a Word template. */
export const hasWord = (parts: Parts) => parts !== "theme";

/** Whether `parts` include a theme. */
export const hasTheme = (parts: Parts) => parts !== "word";

/** Whether a profile with `parts` shows under `filter`. */
export function partsMatch(parts: Parts, filter: PartsFilter): boolean {
  if (filter === "word") return hasWord(parts);
  if (filter === "theme") return hasTheme(parts);
  return true;
}

/**
 * The profiles the "Outputs" filter keeps, in their order, with the built-in `default` and
 * the profiles `keep` names, such as the one a file names, whatever the filter.
 */
export function filterByParts(
  profiles: api.ProfileFamily[],
  filter: PartsFilter,
  keep: string[] = [],
): api.ProfileFamily[] {
  return profiles.filter(
    (profile) => profile.id === BUILT_IN || keep.includes(profile.id) || partsMatch(familyParts(profile), filter),
  );
}

/** The built-in theme a profile's theme part starts from. */
export function themeBase(family: api.ProfileFamily): string {
  return family.theme?.base ?? DEFAULT_THEME;
}
