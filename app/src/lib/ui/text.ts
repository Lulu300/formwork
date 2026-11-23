// Text shortened for the UI, where CSS can only cut the end of a line.

/**
 * `text` cut in the middle to at most `max` characters, e.g. a file name in a title: its
 * start and its end stay, so the extension and a final number remain visible. Unchanged
 * when it fits.
 */
export function middleEllipsis(text: string, max: number): string {
  const chars = Array.from(text);
  if (chars.length <= max) return text;
  const kept = max - 1;
  const head = Math.ceil(kept * 0.6);
  return `${chars.slice(0, head).join("").trimEnd()}…${chars.slice(chars.length - (kept - head)).join("").trimStart()}`;
}
