// Live changes (src-tauri/src/watch/mod.rs): what the CLI, the MCP server or another window
// wrote while the app runs.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** The profiles whose package changed (`watch:profiles`); empty for all of them. */
export interface ProfilesChanged {
  ids: string[];
}

/** A variant whose cached preview images changed; `lang` is `null` for every language. */
interface PreviewChange {
  id: string;
  lang: string | null;
}

/** The variants whose cached preview images changed (`watch:previews`); empty for all of them. */
export interface PreviewsChanged {
  previews: PreviewChange[];
}

/** Calls `handler` on each change of the profile folder made outside the app. */
export const onProfilesChanged = (handler: (change: ProfilesChanged) => void): Promise<UnlistenFn> =>
  listen<ProfilesChanged>("watch:profiles", (event) => handler(event.payload));

/** Calls `handler` on each change of the preview cache made outside the app. */
export const onPreviewsChanged = (handler: (change: PreviewsChanged) => void): Promise<UnlistenFn> =>
  listen<PreviewsChanged>("watch:previews", (event) => handler(event.payload));

/** The open file changed on disk (`watch:file`). */
export interface FileChanged {
  path: string;
  /** It is still there: written or replaced, not removed. */
  exists: boolean;
}

/** Calls `handler` on each change of the pinned folders made outside the app. */
export const onPinnedChanged = (handler: () => void): Promise<UnlistenFn> =>
  listen("watch:pinned", () => handler());

/** Calls `handler` on each change of the file watched with `watchOpenFile`. */
export const onFileChanged = (handler: (change: FileChanged) => void): Promise<UnlistenFn> =>
  listen<FileChanged>("watch:file", (event) => handler(event.payload));

/** Watches the file open on the work screen, `null` when none is open. */
export const watchOpenFile = (path: string | null) => invoke<void>("watch_open_file", { path });

/** The handlers of `onFocusBack`, all served by one pair of listeners. */
const focusHandlers = new Set<() => void>();

/** The listeners behind `focusHandlers`, while any handler is registered. */
let focusListeners: Promise<UnlistenFn> | null = null;

/** Starts the one pair of listeners that calls every focus-back handler. */
async function listenForFocusBack(): Promise<UnlistenFn> {
  let blurred = false;
  const back = () => {
    if (!blurred) return;
    blurred = false;
    for (const handler of [...focusHandlers]) handler();
  };
  const stopFocus = await getCurrentWindow().onFocusChanged(({ payload: focus }) => {
    if (!focus) blurred = true;
    else back();
  });
  const stopResumed = await listen("watch:resumed", back);
  return () => {
    stopFocus();
    stopResumed();
  };
}

/**
 * Calls `handler` each time the window gets the focus back after losing it, or shows again
 * after the watch stopped (`watch:resumed`, Windows): once when both happen. Every handler
 * shares one pair of listeners, which stop with the last handler.
 */
export async function onFocusBack(handler: () => void): Promise<UnlistenFn> {
  focusHandlers.add(handler);
  focusListeners ??= listenForFocusBack();
  const listeners = focusListeners;
  try {
    await listeners;
  } catch (error) {
    focusHandlers.delete(handler);
    if (focusHandlers.size === 0 && focusListeners === listeners) focusListeners = null;
    throw error;
  }
  return () => {
    focusHandlers.delete(handler);
    if (focusHandlers.size > 0 || focusListeners !== listeners) return;
    focusListeners = null;
    void listeners.then((stop) => stop());
  };
}
