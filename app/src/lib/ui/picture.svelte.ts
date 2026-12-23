// The memory of the preview pictures. WebKit keeps a picture decoded, 3.6 MB for an
// 800-pixel page, while its element holds the file: a hidden tab keeps every picture it
// shows, and a removed element holds its file until the garbage collector runs, which
// may be minutes later. So an image lets its file go when its tab is hidden and when it
// leaves the page, and shows it again when its tab is shown.

import type { Attachment } from "svelte/attachments";

import { nav } from "#lib/nav.svelte.ts";

/** The panel of the top bar tab an element sits in, if any (`+page.svelte`). */
const panelOf = (element: Element) => element.closest("[role=tabpanel][id^=panel-]");

/**
 * Shows `src` in an image while the tab it sits in is shown, e.g.
 * `<img {@attach picture(url)} alt="" />`. An image outside the tabs always shows it.
 */
export function picture(src: string): Attachment<HTMLImageElement> {
  return (img) => {
    const panel = panelOf(img);
    if (!panel || panel.id === `panel-${nav.tab}`) img.src = src;
    return () => img.removeAttribute("src");
  };
}
