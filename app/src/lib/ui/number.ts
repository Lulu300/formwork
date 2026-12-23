// Decimal numbers as a person types and reads them: with the decimal sign of the UI
// language (`1,25` in French), for the number fields.

import { decimalFormat } from "#lib/intl.ts";

/** `value` with at most two decimals and the decimal sign of `locale`, without grouping. */
export const formatNumber = (value: number, locale: string) => decimalFormat(locale).format(value);

/**
 * The number `text` holds, typed with a comma or a point as the decimal sign, spaces
 * ignored; `null` when it is not a plain decimal number.
 */
export function parseNumber(text: string): number | null {
  const plain = text.replace(/\s/g, "").replace(",", ".");
  return /^-?(\d+\.?\d*|\.\d+)$/.test(plain) ? Number(plain) : null;
}

/** `value` rounded to `decimals` decimals, without floating-point noise (`1.15`, not `1.1500000000000001`). */
export const rounded = (value: number, decimals = 2) => Number(value.toFixed(decimals));

/** `value` moved by `steps` times `step`, kept between `min` and `max` and rounded to the step's decimals. */
export function stepped(value: number, steps: number, step: number, min: number, max: number): number {
  const decimals = (String(step).split(".")[1] ?? "").length;
  return Math.min(max, Math.max(min, rounded(value + steps * step, decimals)));
}
