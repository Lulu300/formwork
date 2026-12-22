// The answers of the engine that do not change during a session (the app version, the OS
// language, the default font folders, the CLI found with the app, the PDF engines until
// "Redetect"), kept as a few bytes so that a Settings section shown again does not ask the
// engine again, e.g. to start `formwork --version` or to look for each PDF engine.

import * as appApi from "./api/app";
import * as settingsApi from "./api/settings";
import { commandLine } from "./screens/settings/agents";

/** A probe that asks once: `reset` makes the next call ask again. A failed answer is not kept. */
export type Probe<T> = (() => Promise<T>) & { reset: () => void };

/** `load`, asked on the first call and answered from memory after it. */
export function once<T>(load: () => Promise<T>): Probe<T> {
  let answer: Promise<T> | undefined;
  const probe = () => {
    answer ??= load().catch((error: unknown) => {
      answer = undefined;
      throw error;
    });
    return answer;
  };
  probe.reset = () => {
    answer = undefined;
  };
  return probe;
}

export const appVersion = once(appApi.appVersion);
export const locale = once(appApi.locale);
export const defaultFontFolders = once(settingsApi.defaultFontFolders);
export const cliLookup = once(commandLine);

/** The PDF engines found and when they were looked up; again after `pdfEngines.reset()`. */
export const pdfEngines = once(async () => ({ engines: await settingsApi.detectPdfEngines(), at: new Date() }));
