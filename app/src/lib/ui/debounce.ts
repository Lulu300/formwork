// Running a call once the user stops, e.g. a command per keystroke becomes one command.

/** A debounced function: `cancel` drops a call that has not run yet. */
export type Debounced<A extends unknown[]> = ((...args: A) => void) & { cancel: () => void };

/**
 * `run`, called `ms` milliseconds after the last call; a call within that time replaces
 * the one waiting.
 */
export function debounced<A extends unknown[]>(run: (...args: A) => void, ms: number): Debounced<A> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const call = (...args: A) => {
    clearTimeout(timer);
    timer = setTimeout(() => run(...args), ms);
  };
  call.cancel = () => clearTimeout(timer);
  return call;
}
