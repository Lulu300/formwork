// Keyboard rules shared by the custom lists (Select, Menu): moving between options,
// opening and closing, and typing the first letters of an option.

/** Options shown at once before the list scrolls; PageUp and PageDown move by this much. */
export const VISIBLE_OPTIONS = 6;

/**
 * The option `key` moves to from `index` (-1 for none), skipping the disabled ones; `null`
 * when the key does not move. Arrows stop at the ends.
 */
export function moveIndex(key: string, index: number, enabled: boolean[]): number | null {
  const count = enabled.length;
  const first = enabled.indexOf(true);
  const last = enabled.lastIndexOf(true);
  if (first === -1) return null;
  const forward = (from: number, steps: number) => {
    let at = from;
    for (let i = from + 1; i < count && steps > 0; i += 1) {
      if (enabled[i]) {
        at = i;
        steps -= 1;
      }
    }
    return at === -1 ? first : at;
  };
  const backward = (from: number, steps: number) => {
    let at = from;
    for (let i = from - 1; i >= 0 && steps > 0; i -= 1) {
      if (enabled[i]) {
        at = i;
        steps -= 1;
      }
    }
    return at === -1 ? last : at;
  };
  switch (key) {
    case "ArrowDown":
      return forward(index, 1);
    case "ArrowUp":
      return index === -1 ? last : backward(index, 1);
    case "PageDown":
      return forward(index, VISIBLE_OPTIONS);
    case "PageUp":
      return index === -1 ? first : backward(index, VISIBLE_OPTIONS);
    case "Home":
      return first;
    case "End":
      return last;
    default:
      return null;
  }
}

/** The state of a select-only list: open or closed, and the option the keyboard is on. */
export interface ListState {
  open: boolean;
  /** The option the keyboard is on; -1 for none. */
  active: number;
}

/** What a key press does to a select-only list. */
export interface ListKey extends ListState {
  /** The option to choose, when the key chooses one. */
  choose?: number;
  /** The key was used: the page must not act on it too. */
  handled: boolean;
}

/**
 * A key press on a select-only list (the combobox pattern of WAI-ARIA). `selected` is the
 * chosen option, where the keyboard starts when the list opens.
 * - Closed: arrows, Home, End, Enter and Space open it.
 * - Open: arrows, Home, End, PageUp and PageDown move; Enter and Space choose and close;
 *   Escape closes; Tab chooses and closes, and lets the focus move on.
 */
export function listKey(state: ListState, key: string, enabled: boolean[], selected: number): ListKey {
  const start = selected >= 0 && enabled[selected] ? selected : -1;
  if (!state.open) {
    switch (key) {
      case "Enter":
      case " ":
      case "ArrowDown":
        return { open: true, active: start === -1 ? enabled.indexOf(true) : start, handled: true };
      case "ArrowUp":
        return { open: true, active: start === -1 ? enabled.lastIndexOf(true) : start, handled: true };
      case "Home":
      case "End":
        return { open: true, active: moveIndex(key, start, enabled) ?? -1, handled: true };
      default:
        return { ...state, handled: false };
    }
  }
  switch (key) {
    case "Enter":
    case " ":
      return { open: false, active: state.active, choose: chosen(state.active, enabled), handled: true };
    case "Tab":
      return { open: false, active: state.active, choose: chosen(state.active, enabled), handled: false };
    case "Escape":
      return { open: false, active: state.active, handled: true };
    default: {
      const moved = moveIndex(key, state.active, enabled);
      return moved === null ? { ...state, handled: false } : { open: true, active: moved, handled: true };
    }
  }
}

function chosen(index: number, enabled: boolean[]): number | undefined {
  return index >= 0 && enabled[index] ? index : undefined;
}

/**
 * The option whose label starts with `typed`, looking from the one after `from` and
 * wrapping around; case and accents do not matter. `null` when none does.
 */
export function typeahead(labels: string[], typed: string, from: number, enabled: boolean[]): number | null {
  const wanted = fold(typed);
  if (!wanted) return null;
  // One letter, or the same letter again and again, moves on to the next option starting
  // with it; more letters refine the option the keyboard is on.
  const cycling = [...wanted].every((letter) => letter === wanted[0]);
  const prefix = cycling ? wanted[0] : wanted;
  const start = cycling ? from + 1 : Math.max(from, 0);
  for (let step = 0; step < labels.length; step += 1) {
    const index = (start + step) % labels.length;
    if (enabled[index] && fold(labels[index]).startsWith(prefix)) return index;
  }
  return null;
}

/** Lower case without accents, for matching typed letters. */
function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** A list with more options than this draws only the rows near the scroll position. */
export const WINDOW_AFTER = 50;

/** How many rows a windowed list draws at once. */
export const WINDOW_ROWS = 25;

/** The height of an option row of a windowed list, in pixels. */
export const ROW_HEIGHT = 34;

/**
 * The rows `[start, end)` of a list of `count` rows a windowed list draws when it is
 * scrolled to `scrollTop`: `WINDOW_ROWS` rows around the first one in view, so that
 * the keyboard and the pointer never reach the edge before the next scroll event. A list
 * of `WINDOW_AFTER` rows or fewer draws every row.
 */
export function windowRange(count: number, scrollTop: number): { start: number; end: number } {
  if (count <= WINDOW_AFTER) return { start: 0, end: count };
  const first = Math.floor(scrollTop / ROW_HEIGHT);
  const start = Math.min(Math.max(0, first - 8), count - WINDOW_ROWS);
  return { start, end: start + WINDOW_ROWS };
}
