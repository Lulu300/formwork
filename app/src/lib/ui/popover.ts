// Places a popup against the window under its trigger, so that no scrolling card or dialog
// clips it: the shared positioning of `Select`, `MultiSelect` and `DatePicker`. The popup's
// CSS reads the custom properties this sets: `position: fixed`, `top` (or `bottom` when it
// opens upwards), `left`, `min-width` and `max-height`.

/** Space between the popup and its trigger. */
const GAP = 5;
/** Space kept between the popup and the window edges. */
const EDGE = 8;

/**
 * Puts `popup` under `trigger`, or above it when there is more room there, aligned with the
 * trigger's start (or end) edge and moved inside the window. Returns whether it opens upwards.
 */
export function placePopup(trigger: HTMLElement, popup: HTMLElement, align: "start" | "end" = "start"): boolean {
  const box = trigger.getBoundingClientRect();
  const below = window.innerHeight - box.bottom - GAP - EDGE;
  const above = box.top - GAP - EDGE;
  const upwards = below < 240 && above > below;
  const set = (name: string, px: number) => popup.style.setProperty(name, `${Math.round(px)}px`);
  set("--list-min-width", box.width);
  set("--list-room", upwards ? above : below);
  set("--list-top", box.bottom + GAP);
  set("--list-bottom", window.innerHeight - box.top + GAP);
  const left = align === "end" ? box.right - popup.offsetWidth : box.left;
  set("--list-left", Math.max(EDGE, Math.min(left, window.innerWidth - popup.offsetWidth - EDGE)));
  return upwards;
}

/**
 * While a popup is open: `close` runs when the page or a dialog under it scrolls (except
 * `ignore`, the popup's own list), like a macOS menu, and `place` runs when the window is
 * resized. Returns the function that stops watching.
 */
export function watchPopup(close: () => void, place: () => void, ignore?: () => EventTarget | undefined): () => void {
  const onscroll = (event: Event) => {
    if (event.target !== ignore?.()) close();
  };
  window.addEventListener("scroll", onscroll, true);
  window.addEventListener("resize", place);
  return () => {
    window.removeEventListener("scroll", onscroll, true);
    window.removeEventListener("resize", place);
  };
}
