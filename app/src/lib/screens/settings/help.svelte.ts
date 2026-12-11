// Links from other screens to a place of the Settings help, e.g. from the profile pages to
// Settings › Profiles and fields › "Mark a field in Word". A link asks for the place here,
// and the Settings screen shows that section and scrolls to it.

import { nav } from "$lib/nav.svelte";
import type { Section } from "./sections";

/**
 * A place of Settings › Profiles and fields that other screens link to: what Formwork does
 * by itself, and how to mark a field in Word or in LibreOffice.
 */
export type FieldsAnchor = "auto" | "mark-word" | "mark-libreoffice";

/** A place of Settings a link asked for: a section, and an anchor in it. */
export interface HelpPlace {
  section: Section;
  anchor: string | null;
}

/** The place asked for and not shown yet. */
class HelpRequest {
  place = $state.raw<HelpPlace | null>(null);
}

/** The place of Settings a link asked for; the Settings screen shows it, then clears it. */
export const helpRequest = new HelpRequest();

/** The Settings section shown last, remembered across tab unmounts. */
export const settingsView = $state<{ section: Section }>({ section: "appearance" });

/**
 * Shows the Settings tab at `section`, scrolled to `anchor` when one is given. A link `from`
 * an in-app window closes the window first: left open, it would cover the Settings tab.
 */
export function openSettingsAt(section: Section, anchor: string | null = null, from?: Element): void {
  from?.closest("dialog")?.close();
  helpRequest.place = { section, anchor };
  nav.showTab("settings");
}

/** The id of the element an anchor of a section scrolls to, e.g. `fields-mark-word`. */
export function anchorId(section: Section, anchor: string): string {
  return `${section}-${anchor}`;
}
