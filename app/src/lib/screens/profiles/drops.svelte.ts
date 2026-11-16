// Files dropped on the Profiles tab: the screen listens to the window's drop events while
// the tab is shown, and the view on screen says what it does with the files.

/** Whether files are dragged over the tab, and what the view on screen does with dropped files. */
export const drops = $state<{
  dragging: boolean;
  handler: ((paths: string[]) => void) | null;
}>({ dragging: false, handler: null });

/**
 * Makes `handler` take the files dropped while the calling view is on screen. Call it from
 * an effect: the returned function ends it.
 */
export function takeDrops(handler: (paths: string[]) => void): () => void {
  drops.handler = handler;
  return () => {
    if (drops.handler === handler) drops.handler = null;
  };
}
