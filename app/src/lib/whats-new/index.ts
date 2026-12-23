// The "what's new" of each release that the window after an update shows (SPEC §14,
// Updates): one Markdown file per app language in this folder, embedded at build and read
// only when the window shows. Their format is at the top of each file.

import type { Language } from "#lib/i18n/index.ts";

/** What one release brings, in a few lines for the people who use the app. */
export interface Release {
  /** The version, e.g. `4.8.0`. */
  version: string;
  lines: string[];
}

/** The line of a section the release package has not written yet. */
export const PLACEHOLDER = "TODO";

const FILES = import.meta.glob<string>("./*.md", { query: "?raw", import: "default" });

/**
 * The releases of a what's-new file, as written (newest first): each `## <version>` section
 * with its `- ` lines. The text above the first section, which tells the format, is left out.
 */
export function parseReleases(text: string): Release[] {
  const releases: Release[] = [];
  for (const line of text.split("\n")) {
    const heading = /^## +(\S+)/.exec(line);
    if (heading) releases.push({ version: heading[1], lines: [] });
    else if (line.startsWith("- ")) releases.at(-1)?.lines.push(line.slice(2).trim());
  }
  return releases;
}

/** The releases of the what's-new file in `language`, newest first. */
export async function loadReleases(language: Language): Promise<Release[]> {
  const load = FILES[`./${language}.md`];
  return load ? parseReleases(await load()) : [];
}

/**
 * Orders two versions by their release part, `4.8.0` for `4.8.0-dev.2`: negative when `a`
 * comes first.
 */
export function compareReleases(a: string, b: string): number {
  const numbers = (version: string) => version.split(/[-+]/)[0].split(".").map(Number);
  const [left, right] = [numbers(a), numbers(b)];
  for (let index = 0; index < 3; index++) {
    const difference = (left[index] ?? 0) - (right[index] ?? 0);
    if (difference !== 0) return difference;
  }
  return 0;
}

/**
 * What to show after an update from `previous` to `current`: the releases after `previous`
 * up to `current`, and always `current`'s own, which is all there is after 4.7.0
 * (`previous` unknown) or between two pre-releases of one version.
 */
export function releasesSince(releases: Release[], previous: string | null, current: string): Release[] {
  return releases.filter((release) => {
    const toCurrent = compareReleases(release.version, current);
    if (toCurrent > 0) return false;
    return toCurrent === 0 || (previous !== null && compareReleases(release.version, previous) > 0);
  });
}
