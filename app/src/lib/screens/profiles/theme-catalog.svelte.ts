// What the theme views read from the engine: the built-in themes and the shipped fonts
// (once per UI language), the first page of each built-in theme for the gallery, the
// built-in theme words of each language and the covers of the profiles without a Word
// template, kept for the session; and the fonts of this computer, kept while a view shows
// them. Theme pages come from the `formwork` CLI, which caches them in the Formwork
// folder, so a page asked for again comes back at once.

import { SvelteMap } from "svelte/reactivity";

import * as api from "$lib/api";
import type { Language } from "$lib/i18n";

/** The theme data read so far. */
export const themes = $state<{
  /** The built-in themes and the shipped fonts, in `language`. */
  catalog: api.ThemeCatalog | null;
  language: Language | null;
  /** The language of `thumbs`, read when a gallery is shown. */
  galleryLanguage: Language | null;
  /** The first page of each built-in theme, by id, in `galleryLanguage`. */
  thumbs: Record<string, string>;
  /** The font families of this computer; `null` while no view uses them. */
  system: string[] | null;
}>({ catalog: null, language: null, galleryLanguage: null, thumbs: {}, system: null });

/** Reads the built-in themes in `language`, unless read already. */
export function loadCatalog(language: Language): void {
  if (themes.language === language) return;
  themes.language = language;
  api
    .themeCatalog()
    .then((catalog) => themes.language === language && (themes.catalog = catalog))
    .catch(() => {});
}

/** Reads the gallery pages of the built-in themes in `language`, unless read already: only a shown gallery needs them. */
export function loadGallery(language: Language): void {
  if (themes.galleryLanguage === language) return;
  themes.galleryLanguage = language;
  themes.thumbs = {};
  api
    .themeGallery(language)
    .then((pages) => themes.galleryLanguage === language && (themes.thumbs = Object.fromEntries(pages)))
    .catch(() => {});
}

/**
 * Reads the font families of this computer for a view that shows them, unless read
 * already, and returns what the view calls when it goes: the list is dropped then, and
 * read again when a view comes back.
 */
export function useSystemFonts(): () => void {
  if (themes.system === null) {
    themes.system = [];
    api
      .systemFonts()
      // A list that arrives after the view went stays dropped.
      .then((families) => themes.system !== null && (themes.system = families))
      .catch(() => {});
  }
  return () => {
    themes.system = null;
  };
}

/** The built-in theme words of each language read so far; `undefined` until read. Reactive. */
export const builtInWords = new SvelteMap<string, api.WordRow[]>();

/** Reads the built-in theme words of `lang` once per session. */
export function loadBuiltInWords(lang: string): void {
  if (builtInWords.has(lang)) return;
  builtInWords.set(lang, []);
  api
    .builtInWords(lang)
    .then((words) => builtInWords.set(lang, words))
    .catch(() => builtInWords.delete(lang));
}

/** Whether `lang` has built-in theme words; `true` until they are read, so nothing flashes a warning. */
export const hasBuiltInWords = (lang: string) => {
  const words = builtInWords.get(lang);
  return !words?.length || words[0].source === "built-in";
};

/** The built-in word of each key of `lang`, empty for a language without built-in words (SMP-19). */
export function builtInTexts(lang: string): Record<string, string> {
  const words = builtInWords.get(lang) ?? [];
  return hasBuiltInWords(lang) ? Object.fromEntries(words.map((word) => [word.key, word.text])) : {};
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

/** How many covers are made at once: each is a render by the `formwork` CLI. */
export const MAX_COVERS = 3;

/** The covers being made, by key, so that each is made once at a time. */
const making = new Set<string>();

/** The covers waiting for a free slot, in the order asked. */
const waiting: { key: string; make: () => Promise<void> }[] = [];

/** Starts the waiting covers while fewer than `MAX_COVERS` are being made. */
function startCovers(): void {
  while (making.size < MAX_COVERS && waiting.length > 0) {
    const next = waiting.shift()!;
    making.add(next.key);
    void next.make().finally(() => {
      making.delete(next.key);
      startCovers();
    });
  }
}

/** Makes the first theme page of the variant `lang` of `profile`, unless made since its last save; at most `MAX_COVERS` at a time. */
export function loadThemeCover(profile: api.ProfileFamily, lang: string): void {
  const key = coverKey(profile, lang);
  if (covers.has(key) || making.has(key) || waiting.some((cover) => cover.key === key)) return;
  waiting.push({
    key,
    make: () =>
      api
        .themePreview(profile, lang)
        .then((preview) => void covers.set(key, preview.value.files[0] ?? null))
        .catch(() => void covers.set(key, null)),
  });
  startCovers();
}

/** Forgets every cover and cancels those not started: the profile list was read again, and each cover is asked for again. */
export function clearCovers(): void {
  covers.clear();
  waiting.length = 0;
}
