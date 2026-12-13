// The values chosen in a multiple-choice list.

/**
 * `values` after the user ticks or unticks `option`: the options in their own order, then
 * the chosen values that are no option (kept, so that a value of the document is not lost).
 */
export function toggleChoice(options: string[], values: string[], option: string): string[] {
  const next = values.includes(option) ? values.filter((value) => value !== option) : [...values, option];
  return [...options.filter((choice) => next.includes(choice)), ...next.filter((value) => !options.includes(value))];
}
