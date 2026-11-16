// Messages (toasts): one at a time, at the bottom right, gone after a few seconds. A new
// message replaces the one shown.

/** A button of a message, such as "Open" or "Undo". */
export interface ToastAction {
  label: string;
  run: () => void;
}

/** A message, with an optional second line and actions. */
export interface Toast {
  message: string;
  /** A second line, e.g. the files written. */
  detail?: string;
  /** `done` for a success (the default), `error` for a failure. */
  tone?: "done" | "error";
  actions?: ToastAction[];
}

/** How long a message stays, in milliseconds; one with actions stays longer. */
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
    toast.actions?.length ? TOAST_ACTION_DURATION : TOAST_DURATION,
  );
}

/** Hides the message shown. */
export function dismissToast(): void {
  clearTimeout(timer);
  toasts.current = null;
}
