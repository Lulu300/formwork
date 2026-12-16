// The editing rules of a tag list (OptionList), apart from the UI. Values may repeat, e.g.
// a profile written by hand: each stays a tag of its own.

/** The tags after typing `draft` and pressing Enter: a new value is added at the end. */
export function addTag(values: string[], draft: string): string[] {
  const value = draft.trim();
  return value && !values.includes(value) ? [...values, value] : values;
}

/** The tags (or any list, such as history rows) without the one at `index`. */
export function removeTag<T>(values: T[], index: number): T[] {
  return values.filter((_, at) => at !== index);
}

/** The tags (or any list, such as field rows) with the one at `from` moved to `to`; unchanged when `to` is out of range. */
export function moveTag<T>(values: T[], from: number, to: number): T[] {
  if (from === to || to < 0 || to >= values.length) return values;
  const next = [...values];
  const [value] = next.splice(from, 1);
  next.splice(to, 0, value);
  return next;
}
