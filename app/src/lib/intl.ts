// The `Intl` formatters the UI uses, made once per locale: building one is slow, and the
// lists call them for every row.

/** A function that makes `make(locale)` once per locale and gives the same object back. */
function perLocale<T>(make: (locale: string) => T): (locale: string) => T {
  const made = new Map<string, T>();
  return (locale) => {
    let formatter = made.get(locale);
    if (!formatter) made.set(locale, (formatter = make(locale)));
    return formatter;
  };
}

/** Plural categories of `locale`. */
export const pluralRules = perLocale((locale) => new Intl.PluralRules(locale));

/** "A, B and C" in `locale`. */
export const listFormat = perLocale((locale) => new Intl.ListFormat(locale, { type: "conjunction" }));

/** "5 min ago", "yesterday" in `locale`. */
export const relativeTime = perLocale((locale) => new Intl.RelativeTimeFormat(locale, { numeric: "auto", style: "short" }));

/** A decimal number with at most two decimals and no grouping, `1,25` in `locale`. */
export const decimalFormat = perLocale(
  (locale) => new Intl.NumberFormat(locale, { maximumFractionDigits: 2, useGrouping: false }),
);

/** A share from 0 to 1 as a whole percent, `45 %` in `locale`. */
export const percentFormat = perLocale((locale) => new Intl.NumberFormat(locale, { style: "percent" }));

/** `12 Nov` in `locale`. */
export const dayMonthShort = perLocale((locale) => new Intl.DateTimeFormat(locale, { day: "numeric", month: "short" }));

/** `12 Nov 2025` in `locale`. */
export const dayMonthYearShort = perLocale(
  (locale) => new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" }),
);

/** `12/11/2026` in `locale`. */
export const numericDate = perLocale(
  (locale) => new Intl.DateTimeFormat(locale, { day: "2-digit", month: "2-digit", year: "numeric" }),
);

/** `12/11` in `locale`. */
export const numericDayMonth = perLocale((locale) => new Intl.DateTimeFormat(locale, { day: "2-digit", month: "2-digit" }));

/** `14:32` in `locale`. */
export const clockTime = perLocale((locale) => new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" }));

/** `November 2026` of a UTC date in `locale`, the title of a calendar. */
export const monthYearUtc = perLocale(
  (locale) => new Intl.DateTimeFormat(locale, { month: "long", year: "numeric", timeZone: "UTC" }),
);

/** `Mon` of a UTC date in `locale`, the heading of a calendar column. */
export const weekdayUtc = perLocale((locale) => new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" }));
