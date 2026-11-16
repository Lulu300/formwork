// Saving from the Settings screen: each change is saved at once, and a failure shows a
// message and draws the controls again from the settings in effect.

import * as api from "$lib/api";
import { t } from "$lib/i18n/current.svelte";
import { changeSettings } from "$lib/settings.svelte";
import { showToast } from "$lib/ui/toasts.svelte";

/** Changes after a failed save, so the sections draw their controls again (`{#key}`). */
export const drawn = $state({ revision: 0 });

/** Saves a change; on failure, says why and puts the controls back. */
export async function save(change: Partial<api.Settings>): Promise<void> {
  try {
    await changeSettings(change);
  } catch (failure) {
    showFailure(failure);
    drawn.revision += 1;
  }
}

/** Shows a failed command in a message. */
export function showFailure(failure: unknown): void {
  showToast({
    message: t("error.prefix", { message: api.commandError(failure).message }),
    tone: "error",
  });
}
