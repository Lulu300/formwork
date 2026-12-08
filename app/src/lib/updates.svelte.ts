// Automatic updates (SPEC §14, Settings › Advanced › Formwork): one check a few seconds after
// start when the setting is on, one on "Check", and the banner they fill. The request itself,
// the one network call of the app, is the backend's (`updates.rs`). Nothing installs before
// the user clicks "Install and restart".

import * as api from "./api";

/** How long after start the app waits before it checks, so the start stays quick. */
export const START_DELAY_MS = 5000;

/** What the update banner shows. */
export const updates = $state<{
  /** The newer version, while the banner is shown. */
  offer: api.UpdateOffer | null;
  /** The update is downloading and installing. */
  installing: boolean;
  /** Why the last install failed. */
  failure: api.UpdateFailure | null;
}>({ offer: null, installing: false, failure: null });

/**
 * Schedules the check at start when `settings` allow it, and says whether it did. Offline or
 * failing, it stays silent: no message and no retry.
 */
export function checkAtStart(settings: api.Settings): boolean {
  if (!settings.check_updates) return false;
  setTimeout(() => void checkNow().catch(() => undefined), START_DELAY_MS);
  return true;
}

/**
 * Checks now: the newer version, which the banner then shows, or `null` when this one is the
 * latest. Throws when offline or when the answer cannot be read.
 */
export async function checkNow(): Promise<api.UpdateOffer | null> {
  const offer = await api.checkUpdate();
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
    await api.installUpdate();
  } catch (failure) {
    updates.failure = asFailure(failure);
  } finally {
    updates.installing = false;
  }
}

/** Hides the banner until the next check. */
export function dismissUpdate(): void {
  updates.offer = null;
  updates.failure = null;
}

function asFailure(failure: unknown): api.UpdateFailure {
  if (typeof failure === "object" && failure !== null && "kind" in failure) {
    return failure as api.UpdateFailure;
  }
  return { kind: "other", message: String(failure) };
}
