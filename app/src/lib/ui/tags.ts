// The editing rules of a tag list (TagInput), apart from the UI. Values may repeat, e.g.
// a profile written by hand: each stays a tag of its own.

/** The tags after typing `draft` and pressing Enter: a new value is added at the end. */
export function addTag(values: string[], draft: string): string[] {
  const value = draft.trim();
  return value && !values.includes(value) ? [...values, value] : values;
}

/** The tags without the one at `index`. */
export function removeTag(values: string[], index: number): string[] {
  return values.filter((_, at) => at !== index);
}

/** The tags with the one at `from` moved to `to`; unchanged when `to` is out of range. */
export function moveTag(values: string[], from: number, to: number): string[] {
  if (from === to || to < 0 || to >= values.length) return values;
  const next = [...values];
  const [value] = next.splice(from, 1);
  next.splice(to, 0, value);
  return next;
}

/**
 * Where the keyboard goes after the tag at `index` is removed: the tag now at its place,
 * else the last one; `null` for the text input when no tag is left.
 */
export function focusAfterRemoval(index: number, remaining: number): number | null {
  return remaining === 0 ? null : Math.min(index, remaining - 1);
}
