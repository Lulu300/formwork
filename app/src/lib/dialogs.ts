// The confirmations shared by the screens: replacing an existing file or profile.

import * as api from "./api";
import { fileName, folderOf } from "./convert";
import { t } from "./i18n/current.svelte";
import { confirm } from "./ui/alerts.svelte";

/**
 * Runs `write` without `force`. When the file exists, replaces it only after the user
 * confirms, by running `write` again with `force`. Returns what `write` returned, or `null`
 * when the user declines.
 */
export async function writeOrAsk<T>(
  write: (force: boolean) => Promise<T>,
): Promise<{ value: T } | null> {
  try {
    return { value: await write(false) };
  } catch (e) {
    const failure = api.commandError(e);
    if (failure.kind !== "output_exists" || !failure.subject) throw e;
    const existing = failure.subject;
    const replace = await confirm({
      title: t("overwrite.title"),
      message: t("overwrite.question", { name: fileName(existing), folder: folderOf(existing) }),
      confirmLabel: t("overwrite.confirm"),
    });
    return replace ? { value: await write(true) } : null;
  }
}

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
