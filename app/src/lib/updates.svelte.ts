// Automatic updates (SPEC §14, Settings › Advanced › Formwork): one check a few seconds after
// start when the setting is on, one on "Check", the banner they fill and its progress bar,
// and the note at the first start after an update. The request itself, the one network call
// of the app, is the backend's (`updates.rs`). Nothing installs before the user clicks
// "Install and restart".

import type { InstallStep, UpdateFailure, UpdateNote, UpdateOffer } from "./api/app";
import type { Settings } from "./api/settings";
import * as appApi from "./api/app";

/** How long after start the app waits before it checks, so the start stays quick. */
export const START_DELAY_MS = 5000;

/** What the update banner shows. */
export const updates = $state<{
  /** The newer version, while the banner is shown. */
  offer: UpdateOffer | null;
  /** The update is downloading and installing. */
  installing: boolean;
  /** Where the install is, once the download started. */
  step: InstallStep | null;
  /** Why the last install failed. */
  failure: UpdateFailure | null;
  /** This start follows an update: the window says so until the user closes it. */
  note: UpdateNote | null;
}>({ offer: null, installing: false, step: null, failure: null, note: null });

/**
 * Schedules the check at start when `settings` allow it, and says whether it did. Offline or
 * failing, it stays silent: no message and no retry.
 */
export function checkAtStart(settings: Settings): boolean {
  if (!settings.check_updates) return false;
  setTimeout(() => void checkNow().catch(() => undefined), START_DELAY_MS);
  return true;
}

/**
 * Checks now: the newer version, which the banner then shows, or `null` when this one is the
 * latest. Throws when offline or when the answer cannot be read.
 */
export async function checkNow(): Promise<UpdateOffer | null> {
  const offer = await appApi.checkUpdate();
  if (offer) {
    updates.offer = offer;
    updates.failure = null;
  }
  return offer;
}

/** Installs the offered version and restarts the app; a failure stays in the banner. */
export async function installUpdate(): Promise<void> {
  updates.installing = true;
  updates.failure = null;
  try {
    await appApi.installUpdate((step) => (updates.step = step));
  } catch (failure) {
    updates.failure = asFailure(failure);
  } finally {
    updates.installing = false;
    updates.step = null;
  }
}

/**
 * The share of the download done, from 0 to 1, for the progress bar; `null` when the bar
 * cannot tell: before the first bytes, for a download of unknown size, or once installing.
 */
export function downloadedShare(step: InstallStep | null): number | null {
  if (step?.step !== "download" || !step.total) return null;
  return Math.min(step.received / step.total, 1);
}

/** Asks at start whether this start follows an update, for the window that says so. */
export async function noteAtStart(): Promise<void> {
  updates.note = await appApi.updateNote().catch(() => null);
}

/** Hides the banner until the next check. */
export function dismissUpdate(): void {
  updates.offer = null;
  updates.failure = null;
}

function asFailure(failure: unknown): UpdateFailure {
  if (typeof failure === "object" && failure !== null && "kind" in failure) {
    return failure as UpdateFailure;
  }
  return { kind: "other", message: String(failure) };
}
