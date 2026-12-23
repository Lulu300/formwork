// What the home page shows: the place chosen in the folder column, whether the column is
// shown (the simplified view hides it), whether the home page is on screen, which the
// column button of the top bar needs, and when its lists must be read again.

import { appSettings } from "#lib/settings.svelte.ts";

/** The state of the home page. */
export const homeView = $state<{
  /** The home page is on screen, on the Convert tab without an open file. */
  shown: boolean;
  /** The pinned folder shown; `null` for Home (drop zone and recent files). */
  place: string | null;
  /** The column as the top bar button left it; `null` until used: the start view decides. */
  column: boolean | null;
  /** The pinned folders section of the column is open. */
  pinnedOpen: boolean;
  /** Goes up each time the lists must be read again, e.g. when the window gets the focus. */
  reads: number;
}>({ shown: false, place: null, column: null, pinnedOpen: true, reads: 0 });

/** Whether the folder column shows: as toggled, else as the start view setting says. */
export function columnShown(): boolean {
  return homeView.column ?? appSettings.settings.start_view === "advanced";
}

/** Shows or hides the folder column (the simplified view). */
export function toggleColumn(): void {
  homeView.column = !columnShown();
}

/**
 * Asks the home page to read its lists again (recent files, pinned folders, the open
 * tree): at once when it is on screen, else when the Convert tab shows it again.
 */
export function readAgain(): void {
  homeView.reads += 1;
}
