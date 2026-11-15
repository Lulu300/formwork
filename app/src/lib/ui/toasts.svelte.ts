// Messages (toasts): one at a time, at the bottom right, gone after a few seconds. A new
// message replaces the one shown.

/** A message, with an optional action such as "Undo". */
export interface Toast {
  message: string;
  /** `done` for a success (the default), `error` for a failure. */
  tone?: "done" | "error";
  action?: { label: string; run: () => void };
}

/** How long a message stays, in milliseconds; one with an action stays longer. */
export const TOAST_DURATION = 5000;
export const TOAST_ACTION_DURATION = 8000;

/** The message shown, if any; `id` changes with each new message. */
export const toasts = $state<{ current: (Toast & { id: number }) | null }>({ current: null });

let next = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

/** Shows a message in place of the one shown. */
export function showToast(toast: Toast): void {
  clearTimeout(timer);
  next += 1;
  const id = next;
  toasts.current = { ...toast, id };
  timer = setTimeout(
    () => {
      if (toasts.current?.id === id) toasts.current = null;
    },
    toast.action ? TOAST_ACTION_DURATION : TOAST_DURATION,
  );
}

/** Hides the message shown. */
export function dismissToast(): void {
  clearTimeout(timer);
  toasts.current = null;
}
