// The confirmation dialogs shared by the screens.

import { ask } from "@tauri-apps/plugin-dialog";

import * as api from "./api";
import { fileName, folderOf } from "./convert";
import { t } from "./i18n/current.svelte";

/** Asks the user to confirm; `true` when they accept. `okLabel` names the action. */
export function confirm(question: string, title: string, okLabel: string): Promise<boolean> {
  return ask(question, { title, kind: "warning", okLabel, cancelLabel: t("overwrite.cancel") });
}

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
    const replace = await confirm(
      t("overwrite.question", { name: fileName(existing), folder: folderOf(existing) }),
      t("overwrite.title"),
      t("overwrite.confirm"),
    );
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
    const replace = await confirm(
      t("profile.replaceQuestion", { id: failure.subject ?? "" }),
      t("profile.replaceTitle"),
      t("overwrite.confirm"),
    );
    return replace ? install(true) : undefined;
  }
}
