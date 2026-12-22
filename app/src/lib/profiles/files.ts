// The files of the Profiles tab: import choices, templates, profile files and render failures.

import type { BundleEntry, ImportChoice } from "../api/profiles";
import { fileName } from "../convert";

/**
 * The choice for each installed profile of a bundle: the user's, else "keep both", which
 * loses nothing (08-06). New profiles need none.
 */
export function importChoices(
  entries: BundleEntry[],
  picked: Record<string, ImportChoice>,
): Record<string, ImportChoice> {
  const choices: Record<string, ImportChoice> = {};
  for (const entry of entries) {
    if (entry.status === "installed") choices[entry.id] = picked[entry.id] ?? "keep_both";
  }
  return choices;
}

/** How many profiles of a bundle the choices import: all but the skipped ones. */
export function importCount(entries: BundleEntry[], choices: Record<string, ImportChoice>): number {
  return entries.filter((entry) => choices[entry.id] !== "skip").length;
}

/** The file name without its extension: the text a profile id and name are proposed from. */
export function fileStem(path: string): string {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

/** The extensions of the files that can be a template. */
export const TEMPLATE_EXTENSIONS = ["docx", "dotx"];

/** The extensions of profile files: one profile, or a bundle of several (D13). */
export const PROFILE_EXTENSIONS = ["formwork-profile", "formwork-profiles"];

/** The keys a file name pattern uses, in order: `{title}-V{version}` → `title`, `version`. */
export function patternKeys(pattern: string): string[] {
  return [...pattern.matchAll(/\{([^{}]+)\}/g)].map((match) => match[1]);
}

/**
 * A failed preview render (D11): the engine's message, its technical detail apart, and
 * whether it made a failed preview again and failed the same way.
 */
export interface RenderFailure {
  status: "failed";
  message: string;
  detail?: string;
  again?: boolean;
}

/**
 * The failure of a render with the engine's `message` and `detail`. When the render made
 * the failed preview `before` again, `again` says whether it failed the same way, so the
 * failure window can say that retrying will not help.
 */
export function renderFailure(message: string, detail: string | undefined, before?: RenderFailure): RenderFailure {
  const again = before !== undefined && before.message === message && before.detail === detail;
  return { status: "failed", message, detail, again };
}
