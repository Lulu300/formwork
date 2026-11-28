// The pure rules of the Settings screen: its sections and the keys that move between
// them, the default profile row, the default formats, the typed confirmation, the backup
// file name and the command that installs LibreOffice.

import type * as api from "$lib/api";
import type { Format } from "$lib/convert";

/** The sections of the Settings rail, in order. */
export const SECTIONS = ["appearance", "home", "conversion", "advanced"] as const;

/** A section of the Settings screen. */
export type Section = (typeof SECTIONS)[number];

/** The numbers of recent files the home page may list. */
const RECENT_COUNTS = [3, 5, 10, 20] as const;

/**
 * The numbers the recent-count list offers: `RECENT_COUNTS`, with `current` in its place
 * when the settings file holds another one, so the list never shows a blank choice.
 */
export function recentCountChoices(current: number): number[] {
  const counts: number[] = [...RECENT_COUNTS];
  if (!counts.includes(current)) counts.push(current);
  return counts.toSorted((a, b) => a - b);
}

/**
 * The section a key press on the rail moves to: the arrows step through the sections and
 * wrap around, Home and End go to the first and the last. `null` for any other key.
 */
export function sectionForKey(current: Section, key: string): Section | null {
  const index = SECTIONS.indexOf(current);
  const target: Record<string, number> = {
    ArrowDown: index + 1,
    ArrowRight: index + 1,
    ArrowUp: index - 1,
    ArrowLeft: index - 1,
    Home: 0,
    End: SECTIONS.length - 1,
  };
  if (!(key in target)) return null;
  return SECTIONS[(target[key] + SECTIONS.length) % SECTIONS.length];
}

/** What the default profile row of Settings › Conversion shows. */
export interface DefaultProfileRow {
  /** The profile in use; `undefined` until the profile list is read. */
  profile: api.ProfileFamily | undefined;
  /** Its languages, as pills. */
  languages: string[];
  /** The chosen profile when it is no longer installed: `default` is used instead. */
  gone: string | null;
  /** Another profile than the built-in one is chosen: "Back to the built-in profile" shows. */
  chosenOther: boolean;
}

/**
 * The default profile row: `chosen` is the `default_profile` setting (`null` for the
 * built-in `default`), `missing` the one the settings file named but is not installed,
 * and `profiles` every installed profile with `default`.
 */
export function defaultProfileRow(
  chosen: string | null,
  missing: string | null,
  profiles: api.ProfileFamily[],
): DefaultProfileRow {
  const find = (id: string) => profiles.find((profile) => profile.id === id);
  // An empty list is not read yet: nothing is gone before it is.
  const gone = missing ?? (chosen && profiles.length > 0 && !find(chosen) ? chosen : null);
  const profile = find(gone ? "default" : (chosen ?? "default"));
  return {
    profile,
    languages: profile ? Object.keys(profile.variants) : [],
    gone,
    chosenOther: chosen !== null && chosen !== "default",
  };
}

/** The default formats the Settings chips offer: the document, then PDF. */
export const DEFAULT_FORMAT_CHOICES = ["docx", "pdf"] as const;

/**
 * `formats` with `format` checked or not, in the order of the chips. The last checked
 * format stays: a conversion always writes something.
 */
export function withFormat(formats: Format[], format: Format, checked: boolean): Format[] {
  const next = DEFAULT_FORMAT_CHOICES.filter((choice) =>
    choice === format ? checked : formats.includes(choice),
  );
  return next.length > 0 ? next : formats;
}

/** Whether the typed text is the confirmation word, ignoring case and outer spaces. */
export function confirmationMatches(typed: string, word: string): boolean {
  return typed.trim().toLocaleLowerCase() === word.trim().toLocaleLowerCase();
}

/** The file name offered for a backup of every profile, e.g. `profiles-2026-11-16.formwork-profiles`. */
export function bundleName(base: string, date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  const day = `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
  return `${base}-${day}.formwork-profiles`;
}

/**
 * The command that installs LibreOffice on the OS of `userAgent`, the webview's user agent,
 * as the `pdf.no-engine` message of the engines gives it.
 */
export function libreofficeInstallCommand(userAgent: string): string {
  if (/Macintosh|Mac OS X/.test(userAgent)) return "brew install --cask libreoffice";
  if (/Windows/.test(userAgent)) return "winget install TheDocumentFoundation.LibreOffice";
  return "sudo apt install libreoffice-writer";
}
