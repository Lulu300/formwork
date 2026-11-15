// In-app confirmations (alerts), in place of the native dialogs: `confirm` asks, and the
// `AlertHost` in the shell shows the questions one after the other.

/** A question with two answers. */
export interface AlertRequest {
  title: string;
  /** The text; blank lines separate paragraphs. */
  message: string;
  /** Names the action, e.g. "Replace". */
  confirmLabel: string;
  /** Names the way out; "Cancel" in the UI language when absent. */
  cancelLabel?: string;
  /** `danger` for an action that deletes or replaces something (the default), `neutral` otherwise. */
  tone?: "danger" | "neutral";
}

interface Pending extends AlertRequest {
  answer: (confirmed: boolean) => void;
}

/** The question shown, if any, and the ones waiting for it to be answered. */
export const alerts = $state<{ current: Pending | null; waiting: Pending[] }>({
  current: null,
  waiting: [],
});

/** Asks the user; resolves `true` when they confirm, `false` when they cancel or press Escape. */
export function confirm(request: AlertRequest): Promise<boolean> {
  return new Promise((resolve) => {
    const pending = { ...request, answer: resolve };
    if (alerts.current) alerts.waiting.push(pending);
    else alerts.current = pending;
  });
}

/** Answers the question shown, then shows the next one. */
export function answer(confirmed: boolean): void {
  const current = alerts.current;
  if (!current) return;
  alerts.current = alerts.waiting.shift() ?? null;
  current.answer(confirmed);
}
