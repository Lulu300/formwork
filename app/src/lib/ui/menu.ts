// Where a `Menu` opens: below its button, or above it when the area it shows in has no
// room below and more above, and no taller than the room it has, so it stays whole inside
// the window and any scrolling panel around it.

/** The space kept between the menu, its button and the edge of its area, in pixels. */
const GAP = 8;

/** A vertical span of the window, in pixels from its top. */
export interface Span {
  top: number;
  bottom: number;
}

/** How a menu of `height` pixels opens from a `button` in the visible `area` ([`visibleArea`]). */
export function menuPlacement(button: Span, height: number, area: Span): { up: boolean; maxHeight: number | null } {
  const below = area.bottom - button.bottom - GAP;
  const above = button.top - area.top - GAP;
  const up = height > below && above > below;
  const room = Math.max(up ? above : below, 0);
  return { up, maxHeight: height > room ? room : null };
}

/** The part of a window `viewport` pixels high that `element` can show in: inside each ancestor that clips it. */
export function visibleArea(element: HTMLElement, viewport: number): Span {
  const area = { top: 0, bottom: viewport };
  for (let parent = element.parentElement; parent; parent = parent.parentElement) {
    if (getComputedStyle(parent).overflowY === "visible") continue;
    const box = parent.getBoundingClientRect();
    area.top = Math.max(area.top, box.top);
    area.bottom = Math.min(area.bottom, box.bottom);
  }
  return area;
}
