// The profile data layer shared by the screens: the profile list, the preview images of
// each variant, and the previews rendered in the background (D11). The Profiles tab
// changes the list; the Convert tab and the profile picker read it.

import { convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { SvelteMap } from "svelte/reactivity";

import * as api from "./api";
import { t } from "./i18n/current.svelte";
import { languageName, PROFILE_EXTENSIONS, type RenderFailure, renderFailure } from "./profiles";
import { clearCovers } from "./screens/profiles/theme-catalog.svelte";
import { appSettings } from "./settings.svelte";

/** What the profile list holds. */
export interface ProfileList {
  /** The installed profiles and the built-in `default`, sorted by id. */
  profiles: api.ProfileFamily[];
  /** `default` is the built-in profile, not an installed one. */
  builtInDefault: boolean;
  /** One `ID: message` line per package warning (PRF-01, PRF-05), in the UI language. */
  notes: string[];
}

/** The profile list. Read it anywhere; it reloads after every change made through this module. */
export const profileList = $state<ProfileList>({ profiles: [], builtInDefault: true, notes: [] });

/** A warning as one line of the UI: its ID, then its message. */
const warningLine = (warning: api.Warning) => `${warning.id}: ${warning.message}`;

/**
 * Reads the profile list again: after an import, an edit or a removal, or when the UI
 * language changes (the notes are in it). The preview images are read again when next
 * shown. On failure the list keeps its last value and the promise rejects with the
 * command error.
 */
export async function reloadProfiles(): Promise<void> {
  const [listed, installed] = await Promise.all([api.listProfiles(), api.isInstalled("default")]);
  profileList.profiles = listed.value;
  profileList.builtInDefault = !installed;
  profileList.notes = listed.warnings.map(warningLine);
  previews.clear();
  clearCovers();
  for (const [key, state] of renders) {
    if (state.status !== "running") renders.delete(key);
  }
}

/** The name of a language as a sentence in the UI language writes it, e.g. `allemand`. */
export const languageInText = (lang: string) => languageName(lang, document.documentElement.lang || "en");

/** The listed profile `id`, if any. */
export function findProfile(id: string): api.ProfileFamily | undefined {
  return profileList.profiles.find((profile) => profile.id === id);
}

// Preview images

/** The preview images read so far, by `id/lang`; `null` for a variant without images. */
const previews = new SvelteMap<string, api.Preview | null>();
const previewKey = (id: string, lang: string) => `${id}/${lang}`;

/**
 * The preview images of a variant: `undefined` until `loadPreview` read them, `null` when
 * the variant has none. Reactive: it changes once they are read or rendered.
 */
export function previewOf(id: string, lang: string): api.Preview | null | undefined {
  return previews.get(previewKey(id, lang));
}

/**
 * Reads the preview images of a variant unless they were read since the list last
 * reloaded. Their PRF-05 warnings join the list notes. A failure counts as no images.
 */
export function loadPreview(id: string, lang: string): Promise<void> {
  const key = previewKey(id, lang);
  if (previews.has(key)) return Promise.resolve();
  let pending = loading.get(key);
  if (!pending) {
    pending = api
      .profilePreviews(id, lang)
      .then((read) => {
        previews.set(key, read.value);
        noteWarnings(read.warnings);
      })
      .catch(() => {
        previews.set(key, null);
      })
      .finally(() => loading.delete(key));
    loading.set(key, pending);
  }
  return pending;
}

/** The previews being read, by `id/lang`, so a variant is read once at a time. */
const loading = new Map<string, Promise<void>>();

/** The URL the window shows a preview image file from (asset protocol). */
export const imageUrl = (file: string) => convertFileSrc(file);

/** Adds package warnings (PRF-05) to the list notes, once each. */
export function noteWarnings(warnings: api.Warning[]): void {
  const lines = warnings.map(warningLine).filter((line) => !profileList.notes.includes(line));
  if (lines.length > 0) profileList.notes = [...profileList.notes, ...lines];
}

// Previews rendered in the background (D11)

/** A preview render: running, with the failure it makes again if any, or failed. */
export type RenderState = { status: "running"; retrying?: RenderFailure } | RenderFailure;

/** The renders running or failed, by `id/lang`. A render that succeeds leaves the map. */
export const renders = new SvelteMap<string, RenderState>();

/** The render state of a variant, if a render runs or failed. */
export function renderOf(id: string, lang: string): RenderState | undefined {
  return renders.get(previewKey(id, lang));
}

/** Renders queue one after the other: Word and LibreOffice export one file at a time. */
let queue: Promise<void> = Promise.resolve();
/** Variants saved while their render ran: the render fails, so it runs again. */
const savedDuring = new Set<string>();

/**
 * Renders the preview images of a variant in the background through the PDF engine of
 * the settings, after the renders already queued. Editing stays possible meanwhile; the
 * variant shows as running, then gets its images, or shows as failed until retried.
 */
export function renderInBackground(id: string, lang: string): void {
  startRender(id, lang, false);
}

/**
 * Renders again the preview of a variant whose render failed, as {@link renderInBackground}
 * does, but keeps the failure while it runs and says when it fails the same way.
 */
export function retryRender(id: string, lang: string): void {
  startRender(id, lang, true);
}

/** Queues a render of the variant; a `retry` keeps the failure it may make again. */
function startRender(id: string, lang: string, retry: boolean): void {
  const key = previewKey(id, lang);
  const before = renders.get(key);
  if (before?.status === "running") return;
  // Any other render, e.g. after a template replace, starts afresh.
  const retrying = retry ? before : undefined;
  renders.set(key, { status: "running", retrying });
  queue = queue.then(async () => {
    try {
      const rendered = await api.renderPreview(id, lang, appSettings.settings.pdf_engine);
      previews.set(key, rendered.value);
      noteWarnings(rendered.warnings);
      renders.delete(key);
    } catch (e) {
      if (savedDuring.delete(key)) {
        if (retrying) renders.set(key, retrying);
        else renders.delete(key);
        startRender(id, lang, retry);
        return;
      }
      const failure = api.commandError(e);
      renders.set(key, renderFailure(failure.summary ?? failure.message, failure.detail, retrying));
    }
  });
}

/** Says that a profile was saved, so its running renders start again once they fail. */
export function profileSaved(id: string): void {
  for (const [key, state] of renders) {
    if (key.startsWith(`${id}/`) && state.status === "running") savedDuring.add(key);
  }
}

/**
 * Renders in the background the previews of each variant of the profile `id` that has a
 * Word template and no preview: a language with the theme only has no Word preview.
 */
export async function renderMissingPreviews(id: string): Promise<void> {
  const profile = findProfile(id);
  for (const [lang, variant] of Object.entries(profile?.variants ?? {})) {
    if (!variant.template) continue;
    await loadPreview(id, lang);
    if (previewOf(id, lang) === null) renderInBackground(id, lang);
  }
}

// Files and hooks shared with other screens

/**
 * Asks for a profile file, one profile or a bundle, and imports it through the import
 * window (`importProfiles`). Resolves with the profiles installed: none when the user
 * cancels.
 */
export async function importProfileFile(): Promise<api.ProfileFamily[]> {
  const file = await open({
    multiple: false,
    directory: false,
    filters: [{ name: t("profile.filter"), extensions: PROFILE_EXTENSIONS }],
  });
  return file ? importProfiles(file) : [];
}

/** The profile file whose import window is open, if any; the `ImportHost` shows it. */
export const importing = $state<{ file: string | null }>({ file: null });
let imported: ((ids: string[]) => void) | null = null;

/**
 * Opens the import window (08-06) for a `.formwork-profile` or `.formwork-profiles` file,
 * where each profile is new or replaced, kept both or skipped. Resolves with the profiles
 * installed once the window closes: none when the user cancels.
 */
export function importProfiles(file: string): Promise<api.ProfileFamily[]> {
  imported?.([]);
  importing.file = file;
  return new Promise((resolve) => {
    imported = (ids) => resolve(ids.flatMap((id) => findProfile(id) ?? []));
  });
}

/** Closes the import window, which installed the profiles `ids`. */
export function importClosed(ids: string[]): void {
  importing.file = null;
  imported?.(ids);
  imported = null;
}

/**
 * What else uses a profile, for the window that confirms deleting it: the pinned folders
 * that use it, by name. The home page (WP-38) sets `pinnedFolders`; until then none.
 */
export const profileUsers: { pinnedFolders: (id: string) => Promise<string[]> } = {
  pinnedFolders: async () => [],
};
