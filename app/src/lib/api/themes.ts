// Commands on the theme part of a profile (src-tauri/src/themes/).

import { invoke } from "@tauri-apps/api/core";

import type { ProfileFamily, TocShow } from "./profile";
import type { Preview } from "./profiles";
import type { Output } from "./results";

/** A built-in theme as the gallery shows it, with the look its unset settings take (`themes::CatalogTheme`). */
export interface CatalogTheme {
  id: string;
  /** In the UI language. */
  name: string;
  purpose: string;
  accent: string;
  text_font: string;
  headings_font: string;
  code_font: string;
  cover: boolean;
  numbering: boolean;
  toc: TocShow;
  toc_depth: number;
}

/** The built-in themes, the default first, and the shipped font families (`themes::ThemeCatalog`). */
export interface ThemeCatalog {
  themes: CatalogTheme[];
  fonts: string[];
}

/** A file of the theme part that `setThemeFile` sets (`formwork_ops::ThemeSlot`). */
export type ThemeSlot = "logo" | "typst" | "css";

/** The built-in themes and the shipped font families. */
export const themeCatalog = () => invoke<ThemeCatalog>("theme_catalog");

/** The font families installed on this computer, sorted; read on each call. */
export const systemFonts = (refresh = false) => invoke<string[]>("system_fonts", { refresh });

/**
 * The thumbnails of the preview pages `files` (pages 2 and later, which a preview made
 * with only the first page's thumbnail), made on the host when a preview opens.
 */
export const pageThumbnails = (files: string[]) => invoke<string[]>("page_thumbnails", { files });

/** The family a new profile started from the built-in theme `base` would have, not installed. */
export const themeProfileDraft = (base: string, langs: string[]) =>
  invoke<ProfileFamily>("theme_profile_draft", { base, langs });

/** Installs a new profile started from a theme, as edited. An installed id is replaced only with `force`. */
export const saveThemeProfile = (family: ProfileFamily, force = false) =>
  invoke<Output<ProfileFamily>>("save_theme_profile", { family, force });

/** Adds a theme part started from the built-in theme `base`, or gives the theme part that base; saved at once. */
export const setTheme = (id: string, base: string) =>
  invoke<Output<ProfileFamily>>("set_theme", { id, base });

/** Removes the theme part; refused while a language has no Word template. Saved at once. */
export const removeTheme = (id: string) => invoke<Output<ProfileFamily>>("remove_theme", { id });

/** Puts a file into the theme part as its logo, custom Typst or CSS; `null` removes it. Saved at once. */
export const setThemeFile = (id: string, slot: ThemeSlot, file: string | null) =>
  invoke<Output<ProfileFamily>>("set_theme_file", { id, slot, file });

/** Writes the theme record, its files and starter custom files into `folder`; returns the paths written. */
export const exportTheme = (id: string, folder: string) => invoke<string[]>("export_theme", { id, folder });

/** A theme word with its text and where the text comes from (`formwork_docx::theme::words::WordRow`). */
export interface WordRow {
  /** The word key, e.g. `contents`. */
  key: string;
  text: string;
  /** `built-in`, or `english` for a language without built-in words (SMP-19). */
  source: "profile" | "built-in" | "english";
}

/** The built-in theme words of the language `lang`, in the order of the 26 keys. */
export const builtInWords = (lang: string) => invoke<WordRow[]>("built_in_words", { lang });

/** Adds a language without a Word template, a copy of the variant `copyFrom`; saved at once. */
export const addThemeVariant = (id: string, lang: string, copyFrom: string) =>
  invoke<Output<ProfileFamily>>("add_theme_variant", { id, lang, copyFrom });

/** The theme pages of the variant `lang` of the profile as edited, as PNG files; from the cache when unchanged. */
export const themePreview = (family: ProfileFamily, lang: string) =>
  invoke<Output<Preview>>("theme_preview", { family, lang });

/** The first theme page of each built-in theme in the language `lang`, by theme id. */
export const themeGallery = (lang: string) => invoke<[string, string][]>("theme_gallery", { lang });

/** The sample web page of the variant `lang` of the profile as edited: a file for the sandboxed frame. */
export const themePage = (family: ProfileFamily, lang: string) =>
  invoke<Output<string>>("theme_page", { family, lang });

/** The logo of an installed profile's theme as a file the window can show; `null` without one. */
export const themeLogo = (id: string) => invoke<string | null>("theme_logo", { id });
