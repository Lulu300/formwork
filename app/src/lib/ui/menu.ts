// Where a `Menu` opens: below its button, or above it when the window has no room below
// and more above, and no taller than the room it has, so it stays inside the window.

/** The space kept between the menu, its button and the window edge, in pixels. */
const GAP = 8;

/** How a menu of `height` pixels opens from a button at `top`..`bottom` in a window `viewport` pixels high. */
export function menuPlacement(
  button: { top: number; bottom: number },
  height: number,
  viewport: number,
): { up: boolean; maxHeight: number | null } {
  const below = viewport - button.bottom - GAP;
  const above = button.top - GAP;
  const up = height > below && above > below;
  const room = Math.max(up ? above : below, 0);
  return { up, maxHeight: height > room ? room : null };
}
