// What the preview of a variant shows, for the editor's preview column and the preview
// window: its pages, up to date or stale, a render, a failure, or nothing yet; and which
// part the editor's column shows on each section.

import type * as api from "$lib/api";
import type { Parts } from "$lib/parts";
import type { RenderState } from "$lib/profiles.svelte";

/**
 * The state of a variant's preview:
 * - `loading` until its images are read;
 * - `running` while a render runs;
 * - `stale` for pages rendered before a change in the profile, which offer an update;
 * - `ready` for pages that show the profile;
 * - `failed` when a render failed and no pages are left to show;
 * - `none` without pages.
 */
export type PreviewState = "loading" | "running" | "stale" | "ready" | "failed" | "none";

/** The state of a preview read as `preview` (`undefined` until read) with the render `render`. */
export function previewState(preview: api.Preview | null | undefined, render: RenderState | undefined): PreviewState {
  if (render?.status === "running") return "running";
  if (preview?.files.length) return preview.stale ? "stale" : "ready";
  if (render?.status === "failed") return "failed";
  return preview === undefined ? "loading" : "none";
}

/** The part a preview shows: the Word template or the theme. */
export type PreviewPart = "word" | "theme";

/** A section of the profile editor. */
export type Section = "general" | "fields" | "typography" | "layout" | "appearance";

/**
 * What the editor's preview column shows on `section` of a profile with `parts`, and
 * whether it offers the Word | Thème switch, which chose `chosen`. Mise en page shows
 * the Word preview and Apparence the theme's. Typographie, while the language's Word and
 * theme rules are unlinked, shows the part its own control selects (`typography`); linked,
 * it keeps the switch, as Général and Champs do.
 */
export function previewRule(
  section: Section,
  parts: Parts,
  chosen: PreviewPart,
  typography: { linked: boolean; part: PreviewPart },
): { part: PreviewPart; switcher: boolean } {
  if (parts !== "word+theme") return { part: parts === "word" ? "word" : "theme", switcher: false };
  if (section === "layout") return { part: "word", switcher: false };
  if (section === "appearance") return { part: "theme", switcher: false };
  if (section === "typography" && !typography.linked) return { part: typography.part, switcher: false };
  return { part: chosen, switcher: true };
}

/**
 * What the theme preview column keeps while the editor is open, so that switching sections
 * (which swaps the column for the Word preview and back) does not start it again.
 */
export interface ThemeView {
  mode: "pdf" | "page";
  page: number;
  preview: api.Preview | null;
  /** The web page file and when it was written, which makes the frame load it again. */
  web: { file: string; at: number } | null;
  warnings: api.Warning[];
  /** What `preview` or `web` was rendered from (draft, language, mode); nothing is rendered again for the same. */
  rendered: string;
}

/** A theme preview column that has rendered nothing yet. */
export const newThemeView = (): ThemeView => ({
  mode: "pdf",
  page: 0,
  preview: null,
  web: null,
  warnings: [],
  rendered: "",
});

/**
 * The draft as the live web page is made from it: its fonts are the reader's, not embedded
 * again on each edit (the WOFF2 data of every render fills the caches of the web view).
 */
export function pageDraft(family: api.ProfileFamily): api.ProfileFamily {
  return { ...family, theme: { ...family.theme, html: { ...family.theme?.html, fonts: "system" } } };
}
