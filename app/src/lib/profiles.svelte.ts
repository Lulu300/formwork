// The profile data layer shared by the screens: the profile list, the preview images of
// each variant, and the previews rendered in the background. The Profiles tab
// changes the list; the Convert tab and the profile picker read it. Changes made outside
// the app (the CLI, the MCP server, another window) show live (`refreshProfiles`).

import { convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { SvelteMap } from "svelte/reactivity";

import type { PreviewsChanged } from "./api/events";
import type { ProfileFamily } from "./api/profile";
import type { Preview } from "./api/profiles";
import type { Warning } from "./api/results";
import * as eventsApi from "./api/events";
import * as profilesApi from "./api/profiles";
import * as resultsApi from "./api/results";
import * as themesApi from "./api/themes";
import { t } from "./i18n/current.svelte";
import { PROFILE_EXTENSIONS, type RenderFailure, renderFailure } from "./profiles/files";
import { languageName } from "./profiles/list";
import { clearCovers, forgetStaleCovers } from "./screens/profiles/theme-catalog.svelte";
import { appSettings, reloadDefaultProfile } from "./settings.svelte";

/** What the profile list holds. */
export interface ProfileList {
  /** The installed profiles and the built-in `default`, sorted by id. */
  profiles: ProfileFamily[];
  /** `default` is the built-in profile, not an installed one. */
  builtInDefault: boolean;
  /** One `ID: message` line per package warning (PRF-01, PRF-05), in the UI language. */
  notes: string[];
}

/**
 * The profile list. Read it anywhere; it reloads after every change made through this
 * module and after outside changes.
 */
export const profileList: ProfileList = new (class {
  // Each read replaces them whole: no deep proxy over the profiles.
  profiles = $state.raw<ProfileFamily[]>([]);
  builtInDefault = $state(true);
  notes = $state.raw<string[]>([]);
})();

/** A warning as one line of the UI: its ID, then its message. */
const warningLine = (warning: Warning) => `${warning.id}: ${warning.message}`;

/** The profile list as the host answers it, with whether the built-in `default` shows. */
async function fetchList() {
  const [listed, installed] = await Promise.all([profilesApi.listProfiles(), profilesApi.isInstalled("default")]);
  return { profiles: listed.value, builtInDefault: !installed, notes: listed.warnings.map(warningLine) };
}

/**
 * Puts a list read by `fetchList` in effect. Each part is assigned only when it differs, so
 * a read that found nothing new wakes no reactive view; `sameProfiles` says the profiles
 * did not change.
 */
function applyList(list: Awaited<ReturnType<typeof fetchList>>, sameProfiles = false): void {
  if (!sameProfiles) profileList.profiles = list.profiles;
  if (profileList.builtInDefault !== list.builtInDefault) profileList.builtInDefault = list.builtInDefault;
  if (profileList.notes.join("\n") !== list.notes.join("\n")) profileList.notes = list.notes;
}

/** Reads the profile list and puts it in effect; returns the profiles read. */
async function readList(): Promise<ProfileFamily[]> {
  const list = await fetchList();
  applyList(list);
  return list.profiles;
}

/** Forgets the failed renders of the profiles `keep` accepts; running ones go on. */
function forgetFailedRenders(keep: (id: string) => boolean): void {
  for (const [key, state] of renders) {
    if (state.status !== "running" && keep(splitKey(key).id)) renders.delete(key);
  }
}

/**
 * Reads the profile list again: after an import, an edit or a removal, or when the UI
 * language changes (the notes are in it). The preview images are read again when next
 * shown. On failure the list keeps its last value and the promise rejects with the
 * command error. The first call also starts following outside changes.
 */
export async function reloadProfiles(): Promise<void> {
  followOutsideChanges();
  await readList();
  previews.clear();
  clearCovers();
  forgetFailedRenders(() => true);
}

// eslint-disable-next-line svelte/prefer-svelte-reactivity -- never shown
const outsideListeners = new Set<(changed: Set<string>) => void>();

/**
 * Calls `listener` with the ids of the profiles that changed outside the app, once the list
 * is read again (`refreshProfiles`), e.g. for the open editor. Returns how to stop.
 */
export function onProfilesChangedOutside(listener: (changed: Set<string>) => void): () => void {
  outsideListeners.add(listener);
  return () => void outsideListeners.delete(listener);
}

/**
 * Reads the profile list again after a change made outside the app: the CLI, the MCP
 * server or another window (`watch:profiles`), or on window focus, for profile folders
 * that give no file events, such as network shares. The preview images already read are
 * read again, in place, for the profiles `ids` and every profile whose data changed; a
 * removed one loses them. The default profile of the settings falls back as at load when
 * it was removed, and comes back with it.
 */
export async function refreshProfiles(ids: string[] = []): Promise<void> {
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- local to this call
  const before = new Map(profileList.profiles.map((profile) => [profile.id, JSON.stringify(profile)]));
  const list = await fetchList();
  const after = list.profiles;
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- local to this call
  const changed = new Set(ids);
  for (const profile of after) {
    if (before.get(profile.id) !== JSON.stringify(profile)) changed.add(profile.id);
    before.delete(profile.id);
  }
  for (const removed of before.keys()) changed.add(removed);
  applyList(list, changed.size === 0);
  forgetStaleCovers(after);
  if (changed.size === 0) return;
  for (const listener of outsideListeners) listener(changed);
  forgetFailedRenders((id) => changed.has(id));
  const { default_profile } = appSettings.settings;
  const settingsNamed = [default_profile, appSettings.missing_profile];
  await Promise.all([
    rereadPreviews((id) => changed.has(id)),
    settingsNamed.some((id) => id !== null && changed.has(id)) ? reloadDefaultProfile() : undefined,
  ]);
}

/** Reads again the preview images that changed outside the app (`watch:previews`). */
export function refreshPreviews(change: PreviewsChanged): Promise<void> {
  const all = change.previews.length === 0;
  return rereadPreviews(
    (id, lang) => all || change.previews.some((shown) => shown.id === id && (shown.lang ?? lang) === lang),
  );
}

let following = false;

/**
 * Follows the profile folder and the preview cache while the app runs: their changes come
 * as events (`src-tauri/src/watch/`), and getting the focus back reads the list again. Once.
 */
function followOutsideChanges(): void {
  if (following) return;
  following = true;
  const ignore = () => undefined;
  void eventsApi.onProfilesChanged((change) => void refreshProfiles(change.ids).catch(ignore)).catch(ignore);
  void eventsApi.onPreviewsChanged((change) => void refreshPreviews(change).catch(ignore)).catch(ignore);
  void eventsApi.onFocusBack(() => void refreshProfiles().catch(ignore)).catch(ignore);
}

/** The name of a language as a sentence in the UI language writes it, e.g. `allemand`. */
export const languageInText = (lang: string) => languageName(lang, document.documentElement.lang || "en");

/** The listed profile `id`, if any. */
export function findProfile(id: string): ProfileFamily | undefined {
  return profileList.profiles.find((profile) => profile.id === id);
}

// Preview images

/** The preview images read so far, by `id/lang`; `null` for a variant without images. */
const previews = new SvelteMap<string, Preview | null>();
const previewKey = (id: string, lang: string) => `${id}/${lang}`;
/** The profile id and the language of a key of `previewKey`. */
function splitKey(key: string): { id: string; lang: string } {
  const slash = key.lastIndexOf("/");
  return { id: key.slice(0, slash), lang: key.slice(slash + 1) };
}

/**
 * Reads again, in place, the preview images read so far of the variants `match` accepts,
 * so the old ones stay on screen until the new ones are there. A variant of a profile no
 * longer listed is forgotten.
 */
async function rereadPreviews(match: (id: string, lang: string) => boolean): Promise<void> {
  const keys = [...previews.keys()].filter((key) => {
    const { id, lang } = splitKey(key);
    return match(id, lang);
  });
  await Promise.all(
    keys.map(async (key) => {
      const { id, lang } = splitKey(key);
      if (!findProfile(id)) {
        previews.delete(key);
        return;
      }
      try {
        const read = await profilesApi.profilePreviews(id, lang);
        previews.set(key, read.value);
        noteWarnings(read.warnings);
      } catch {
        previews.set(key, null);
      }
    }),
  );
}

/**
 * The preview images of a variant: `undefined` until `loadPreview` read them, `null` when
 * the variant has none. Reactive: it changes once they are read or rendered.
 */
export function previewOf(id: string, lang: string): Preview | null | undefined {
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
    pending = profilesApi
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
// eslint-disable-next-line svelte/prefer-svelte-reactivity -- never shown
const loading = new Map<string, Promise<void>>();

/** The URL the window shows a preview image file from (asset protocol). */
export const imageUrl = (file: string) => convertFileSrc(file);

/** The thumbnails of the pages after the first, made when a preview opened: file to thumbnail. */
const pageThumbs = new SvelteMap<string, string>();

/**
 * The thumbnail of page `index` of `preview` (from 0): the first page's comes with the
 * preview; the others are there once `loadPageThumbs` made them. `undefined` until then,
 * so a pager never loads a full-size page for a strip.
 */
export function thumbOf(preview: Preview | null | undefined, index: number): string | undefined {
  const file = preview?.files[index];
  return preview?.thumbs?.[index] ?? (file === undefined ? undefined : pageThumbs.get(file));
}

/** Makes the thumbnails of the pages of `preview` that lack one, when a pager shows it. */
export async function loadPageThumbs(preview: Preview | null | undefined): Promise<void> {
  const files = (preview?.files ?? []).filter((file, index) => !preview?.thumbs?.[index] && !pageThumbs.has(file));
  if (files.length === 0) return;
  const thumbs = await themesApi.pageThumbnails(files);
  files.forEach((file, index) => void pageThumbs.set(file, thumbs[index]));
}

/** Adds package warnings (PRF-05) to the list notes, once each. */
export function noteWarnings(warnings: Warning[]): void {
  const lines = warnings.map(warningLine).filter((line) => !profileList.notes.includes(line));
  if (lines.length > 0) profileList.notes = [...profileList.notes, ...lines];
}

// Previews rendered in the background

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
// eslint-disable-next-line svelte/prefer-svelte-reactivity -- never shown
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
      const rendered = await profilesApi.renderPreview(id, lang, appSettings.settings.pdf_engine);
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
      const failure = resultsApi.commandError(e);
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
export async function importProfileFile(): Promise<ProfileFamily[]> {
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
export function importProfiles(file: string): Promise<ProfileFamily[]> {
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
 * that use it, by name. `pinned.svelte.ts` sets `pinnedFolders`; until it is loaded, none.
 */
export const profileUsers: { pinnedFolders: (id: string) => Promise<string[]> } = {
  pinnedFolders: async () => [],
};
