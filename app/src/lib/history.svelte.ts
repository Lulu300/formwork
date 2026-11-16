// The conversion history of the app (D20), shared by the home page, the pinned folders
// and the profile picker: the recent files with their status and the "most used"
// profiles. Converting again goes through the work screen (`reconvertFile`).

import * as api from "./api";
import { pickerHooks } from "./work.svelte";

/** The most recent files a list may show (Settings › Home). */
const MOST_RECENTS = 20;

/**
 * The recent files, newest first, with their status, and how many conversions used each
 * profile, most used first. Read again with `reloadHistory`.
 */
export const history = $state<{ recents: api.Conversion[]; uses: api.ProfileUse[] }>({
  recents: [],
  uses: [],
});

/** Reads the recent files, their status and the profile counts again. */
export async function reloadHistory(): Promise<void> {
  const [recents, uses] = await Promise.all([api.recentFiles(MOST_RECENTS), api.mostUsedProfiles()]);
  history.recents = recents;
  history.uses = uses;
}

/** The "Les plus utilisés" group of the profile picker; empty before the first conversion. */
export const mostUsed = (uses: api.ProfileUse[]) => uses.map((use) => ({ id: use.profile, count: use.count }));

pickerHooks.mostUsed = () => mostUsed(history.uses);

/** Removes a file from the recent files ("Remove from list"). */
export async function forgetFile(input: string): Promise<void> {
  await api.forgetFile(input);
  await reloadHistory();
}

/** Says where a missing file went ("Locate…"): its conversions follow it. */
export async function relocateFile(from: string, to: string): Promise<void> {
  await api.relocateFile(from, to);
  await reloadHistory();
}

/** Empties the history; the files stay on disk. */
export async function clearHistory(): Promise<void> {
  await api.clearHistory();
  history.recents = [];
  history.uses = [];
}
