// Calendar logic for the date picker: ISO days (`2026-12-13`) in, ISO days out, no time zone.

const ISO_DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** The ISO day of a calendar date; `month` counts from 0 and may overflow into the next year. */
export function isoDay(year: number, month: number, day: number): string {
  const date = new Date(Date.UTC(year, month, day));
  return date.toISOString().slice(0, 10);
}

/** The year, month (from 0) and day of an ISO day, or `null` for any other text or a date that does not exist. */
export function parseDay(text: string): { year: number; month: number; day: number } | null {
  const match = ISO_DAY.exec(text.trim());
  if (!match) return null;
  const [year, month, day] = [Number(match[1]), Number(match[2]) - 1, Number(match[3])];
  return isoDay(year, month, day) === text.trim() ? { year, month, day } : null;
}

/** The ISO day `days` after `day` (before when negative). */
export function shiftDay(day: string, days: number): string {
  const at = parseDay(day);
  return at ? isoDay(at.year, at.month, at.day + days) : day;
}

/**
 * The weeks of a month, each of 7 ISO days starting on `weekStart` (0 Sunday, 1 Monday);
 * the days of the neighbouring months fill the first and last weeks.
 */
export function monthWeeks(year: number, month: number, weekStart: 0 | 1): string[][] {
  const lead = (new Date(Date.UTC(year, month, 1)).getUTCDay() - weekStart + 7) % 7;
  const length = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
  const weeks: string[][] = [];
  for (let first = 1 - lead; first <= length; first += 7) {
    weeks.push(Array.from({ length: 7 }, (_, offset) => isoDay(year, month, first + offset)));
  }
  return weeks;
}

/** The first day of the week in the language `lang`: Sunday in English, Monday elsewhere. */
export function weekStartOf(lang: string): 0 | 1 {
  return lang.toLowerCase().startsWith("en") ? 0 : 1;
}
