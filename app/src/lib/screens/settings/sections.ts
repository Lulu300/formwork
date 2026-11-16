// The pure rules of the Settings screen: its sections and the keys that move between
// them, the default formats, the typed confirmation and the backup file name.

import type { Format } from "$lib/convert";

/** The sections of the Settings rail, in order. */
export const SECTIONS = ["appearance", "home", "conversion", "advanced"] as const;

/** A section of the Settings screen. */
export type Section = (typeof SECTIONS)[number];

/** The numbers of recent files the home page may list. */
export const RECENT_COUNTS = [3, 5, 10, 20] as const;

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
