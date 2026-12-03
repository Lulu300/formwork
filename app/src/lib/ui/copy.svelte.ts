// Copying a text to the clipboard from a button that says "Copied" for a moment.

/** How long a button says "Copied". */
const SHOWN_MS = 2000;

/** The "Copied" state of one copy button. */
export class CopyFeedback {
  /** The last copy worked and was made less than `SHOWN_MS` ago. */
  copied = $state(false);
  #timer: ReturnType<typeof setTimeout> | undefined;

  /**
   * Copies `text` to the clipboard, and says "Copied" for `SHOWN_MS` from this click, a
   * second click starting the time again. Returns whether the copy worked.
   */
  async copyText(text: string): Promise<boolean> {
    const done = await navigator.clipboard.writeText(text).then(
      () => true,
      () => false,
    );
    clearTimeout(this.#timer);
    this.copied = done;
    if (done) this.#timer = setTimeout(() => (this.copied = false), SHOWN_MS);
    return done;
  }
}
