// The confirmations shared by the screens: replacing an installed profile.

import * as api from "./api/results";
import { t } from "./i18n/current.svelte";
import { confirm } from "./ui/alerts.svelte";

/**
 * Runs `install` without `force`. When a profile with the same id is installed, replaces it
 * only after the user confirms. `undefined` when the user declines.
 */
export async function installOrAsk<T>(
  install: (force: boolean) => Promise<T>,
): Promise<T | undefined> {
  try {
    return await install(false);
  } catch (e) {
    const failure = api.commandError(e);
    if (failure.kind !== "profile_exists") throw e;
    const replace = await confirm({
      title: t("profile.replaceTitle"),
      message: t("profile.replaceQuestion", { id: failure.subject ?? "" }),
      confirmLabel: t("overwrite.confirm"),
    });
    return replace ? install(true) : undefined;
  }
}
