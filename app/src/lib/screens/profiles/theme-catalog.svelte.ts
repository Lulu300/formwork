// What the theme views read from the engine and keep for the session: the built-in themes
// and the shipped fonts (once per UI language), the first page of each built-in theme for
// the gallery, the built-in theme words of each language, the fonts of this computer, and the covers of the profiles without a Word
// template. Theme pages come from the `formwork` CLI, which caches them in the Formwork
// folder, so a page asked for again comes back at once.

import { untrack } from "svelte";
import { SvelteMap } from "svelte/reactivity";

import type { ProfileFamily } from "#lib/api/profile.ts";
import type { ThemeCatalog, WordRow } from "#lib/api/themes.ts";
import * as themesApi from "#lib/api/themes.ts";
import type { Language } from "#lib/i18n/index.ts";

/** The theme data read so far. Each read replaces a field whole: no deep proxy over the lists. */
export const themes = new (class {
  /** The built-in themes and the shipped fonts, in `language`. */
  catalog = $state.raw<ThemeCatalog | null>(null);
  language = $state<Language | null>(null);
  /** The language of `thumbs`, read when a gallery is shown. */
  galleryLanguage = $state<Language | null>(null);
  /** The first page of each built-in theme, by id, in `galleryLanguage`. */
  thumbs = $state.raw<Record<string, string>>({});
  /** The font families of this computer; `null` until read. */
  system = $state.raw<string[] | null>(null);
})();

/** Drops the theme catalog, the gallery pages and the built-in words: the editor that needed them is closed, and the next one reads them again. */
export function releaseThemeData(): void {
  themes.catalog = null;
  themes.language = null;
  themes.galleryLanguage = null;
  themes.thumbs = {};
  builtInWords.clear();
}

/** Reads the built-in themes in `language`, unless read already. */
export function loadCatalog(language: Language): void {
  if (themes.language === language) return;
  themes.language = language;
  themesApi
    .themeCatalog()
    .then((catalog) => themes.language === language && (themes.catalog = catalog))
    .catch(() => {});
}

/** Reads the gallery pages of the built-in themes in `language`, unless read already: only a shown gallery needs them. */
export function loadGallery(language: Language): void {
  if (themes.galleryLanguage === language) return;
  themes.galleryLanguage = language;
  themes.thumbs = {};
  themesApi
    .themeGallery(language)
    .then((pages) => themes.galleryLanguage === language && (themes.thumbs = Object.fromEntries(pages)))
    .catch(() => {});
}

/** Generation counter so a `loadSystemFonts()` answer arriving after `releaseSystemFonts()` is ignored. */
let systemFontsToken = 0;

/** The window got the focus back since the fonts were read: the next read asks the host to scan again. */
let systemFontsStale = false;

/** Says that fonts may have been installed while the window was away (it got the focus back). */
export function staleSystemFonts(): void {
  systemFontsStale = true;
}

/**
 * Reads the font families of this computer when a font menu opens, unless read or being
 * read already. After the window was away, they are scanned again; the old list shows
 * until the new one comes.
 */
function loadSystemFonts(): void {
  if (themes.system !== null && !systemFontsStale) return;
  const refresh = systemFontsStale;
  systemFontsStale = false;
  const token = ++systemFontsToken;
  themes.system ??= [];
  themesApi
    .systemFonts(refresh)
    .then((families) => {
      if (token === systemFontsToken) themes.system = families;
    })
    .catch(() => {
      if (token === systemFontsToken) themes.system = null;
    });
}

/** Releases the OS font family list when no font menu is mounted. */
function releaseSystemFonts(): void {
  systemFontsToken += 1;
  systemFontsStale = false;
  themes.system = null;
}

/**
 * Holds the font families of this computer while the calling component is mounted; call it
 * during its setup. Returns what to call when a font menu opens: the list is read then,
 * not at mount.
 */
export function useSystemFonts(): () => void {
  $effect(() => releaseSystemFonts);
  // Loading reads and writes `themes.system`: untracked, a calling effect would restart itself without end.
  return () => untrack(loadSystemFonts);
}

/** The built-in theme words of each language read so far; `undefined` until read. Reactive. */
export const builtInWords = new SvelteMap<string, WordRow[]>();

/** Reads the built-in theme words of `lang` once per session. */
export function loadBuiltInWords(lang: string): void {
  if (builtInWords.has(lang)) return;
  builtInWords.set(lang, []);
  themesApi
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

const coverKey = (profile: ProfileFamily, lang: string) => `${profile.id}/${lang}/${profile.modified ?? ""}`;

/**
 * The first theme page of the variant `lang` of an installed profile: `undefined` until
 * `loadThemeCover` read it, `null` when it cannot be made. Reactive.
 */
export function themeCover(profile: ProfileFamily, lang: string): string | null | undefined {
  return covers.get(coverKey(profile, lang));
}

/** How many covers are made at once: each is a render by the `formwork` CLI. */
export const MAX_COVERS = 3;

/** The covers being made, by key, so that each is made once at a time. */
// eslint-disable-next-line svelte/prefer-svelte-reactivity -- never shown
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
export function loadThemeCover(profile: ProfileFamily, lang: string): void {
  const key = coverKey(profile, lang);
  if (covers.has(key) || making.has(key) || waiting.some((cover) => cover.key === key)) return;
  waiting.push({
    key,
    make: () =>
      themesApi
        .themePreview(profile, lang)
        .then((preview) => void covers.set(key, preview.value.thumbs?.[0] ?? preview.value.files[0] ?? null))
        .catch(() => void covers.set(key, null)),
  });
  startCovers();
}

/** Forgets the covers of profile variants that are no longer in `profiles` or were saved since: their keys would stay for the session. */
export function forgetStaleCovers(profiles: ProfileFamily[]): void {
  const live = profiles.flatMap((profile) => Object.keys(profile.variants).map((lang) => coverKey(profile, lang)));
  for (const key of [...covers.keys()]) if (!live.includes(key)) covers.delete(key);
}

/** Forgets every cover and cancels those not started: the profile list was read again, and each cover is asked for again. */
export function clearCovers(): void {
  covers.clear();
  waiting.length = 0;
}
