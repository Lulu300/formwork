// The date fields of the conversion form: which fields are dates, and a picked or default
// day written in the field's format, as the engine writes it (FMT-07).

import type { FormField } from "./api/documents";
import * as profilesApi from "./api/profiles";
import { parseDay } from "./ui/calendar";

/** The format a day is written in when the field has none: the ISO day, which the engine reads and shows in the profile's format. */
const ISO_FORMAT = "yyyy-MM-dd";

/**
 * The format of a date field of the form, or `null` for any other field. The `date` field
 * without a format of its own takes the profile's, which the engine applies, so it is
 * written as an ISO day.
 */
export function dateFormatOf(field: FormField): string | null {
  if (field.multiple || field.options.length > 0) return null;
  if (field.format) return field.format.includes("d") || field.format.includes("M") ? field.format : null;
  return field.key === "date" ? ISO_FORMAT : null;
}

/** The ISO day of a form value, when the value is one; any other text (a day written in the field's format) gives `null`. */
export function isoOf(value: string): string | null {
  return parseDay(value) ? value.trim() : null;
}

/** The ISO day `day` written with `format` in the language `lang`; the day itself when the engine cannot write it. */
export async function writeDay(day: string, format: string, lang: string): Promise<string> {
  if (format === ISO_FORMAT) return day;
  const written = await profilesApi.dateExample(day, format, lang).catch(() => null);
  return written?.value || day;
}
