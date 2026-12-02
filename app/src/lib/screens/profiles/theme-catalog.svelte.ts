// What the theme views read from the engine and keep for the session: the built-in themes
// and the shipped fonts (once per UI language), the first page of each built-in theme for
// the gallery, the fonts of this computer, and the covers of the profiles without a Word
// template. Theme pages come from the `formwork` CLI, which caches them in the Formwork
// folder, so a page asked for again comes back at once.

import { SvelteMap } from "svelte/reactivity";

import * as api from "$lib/api";
import type { Language } from "$lib/i18n";

/** The theme data read so far. */
export const themes = $state<{
  /** The built-in themes and the shipped fonts, in `language`. */
  catalog: api.ThemeCatalog | null;
  language: Language | null;
  /** The first page of each built-in theme, by id, in `language`. */
  thumbs: Record<string, string>;
  /** The font families of this computer; `null` until read. */
  system: string[] | null;
}>({ catalog: null, language: null, thumbs: {}, system: null });

/** Reads the built-in themes and their gallery pages in `language`, unless read already. */
export function loadCatalog(language: Language): void {
  if (themes.language === language) return;
  themes.language = language;
  themes.thumbs = {};
  api
    .themeCatalog()
    .then((catalog) => themes.language === language && (themes.catalog = catalog))
    .catch(() => {});
  api
    .themeGallery(language)
    .then((pages) => themes.language === language && (themes.thumbs = Object.fromEntries(pages)))
    .catch(() => {});
}

/** Reads the font families of this computer once per session. */
export function loadSystemFonts(): void {
  if (themes.system !== null) return;
  themes.system = [];
  api
    .systemFonts()
    .then((families) => (themes.system = families))
    .catch(() => {});
}

/** The first theme page of a profile variant, by `id/lang/modified`; `null` when it cannot be made. */
const covers = new SvelteMap<string, string | null>();

const coverKey = (profile: api.ProfileFamily, lang: string) => `${profile.id}/${lang}/${profile.modified ?? ""}`;

/**
 * The first theme page of the variant `lang` of an installed profile: `undefined` until
 * `loadThemeCover` read it, `null` when it cannot be made. Reactive.
 */
export function themeCover(profile: api.ProfileFamily, lang: string): string | null | undefined {
  return covers.get(coverKey(profile, lang));
}

/** Makes the first theme page of the variant `lang` of `profile`, unless made since its last save. */
export function loadThemeCover(profile: api.ProfileFamily, lang: string): void {
  const key = coverKey(profile, lang);
  if (covers.has(key) || making.has(key)) return;
  making.add(key);
  api
    .themePreview(profile, lang)
    .then((preview) => covers.set(key, preview.value.files[0] ?? null))
    .catch(() => covers.set(key, null))
    .finally(() => making.delete(key));
}

/** The covers being made, by key, so that each is made once at a time. */
const making = new Set<string>();
