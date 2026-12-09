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
