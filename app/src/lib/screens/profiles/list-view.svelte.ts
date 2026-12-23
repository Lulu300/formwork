// What the profile list shows (SPEC §14): its search, grouping, language filter, folded
// groups and scroll position. They live here rather than in the list, which makes way for
// the editor, so that they stay for the session. The "Outputs" filter is the
// session's one, shared with the picker and the pin window (`outputsFilter`).

import type * as api from "#lib/api/profile.ts";
import { filterByParts } from "#lib/parts.ts";
import { outputsFilter } from "#lib/parts.svelte.ts";
import { type GroupBy, type ProfileGroup, filterProfiles, groupProfiles, languageCounts } from "#lib/profiles/list.ts";

/** The state of the profile list, kept while the list is not on screen. */
export class ListView {
  /** The search text. */
  search = $state("");
  /** What the profiles are grouped by. */
  groupBy = $state<GroupBy>("organization");
  /** The language filter; `""` for every language. */
  lang = $state("");
  /** Groups folded by the user, by name. */
  folded = $state<Record<string, boolean>>({});
  /** How far the list was scrolled, in pixels. */
  scroll = 0;

  /**
   * The profiles of `profiles` that have the part the "Outputs" filter asks for, with the
   * built-in `default`, which stays listed whatever the filter.
   */
  withOutputs(profiles: api.ProfileFamily[]): api.ProfileFamily[] {
    return filterByParts(profiles, outputsFilter.value);
  }

  /** The language filter that applies to `profiles`: none once no profile has its language. */
  languageIn(profiles: api.ProfileFamily[]): string {
    return languageCounts(profiles).some(({ lang }) => lang === this.lang) ? this.lang : "";
  }

  /** The groups of `profiles` the list shows, narrowed by the search and the language filter. */
  groups(profiles: api.ProfileFamily[]): ProfileGroup[] {
    const lang = this.languageIn(profiles);
    return groupProfiles(filterProfiles(profiles, { search: this.search, lang }), this.groupBy);
  }

  /**
   * An attachment for an element of the list: it scrolls the list's scrolling container back
   * to where it was and records where the user scrolls it.
   */
  keepScroll = (element: HTMLElement) => {
    const scroller = scrollingParent(element);
    if (!scroller) return;
    scroller.scrollTop = this.scroll;
    const record = () => (this.scroll = scroller.scrollTop);
    scroller.addEventListener("scroll", record, { passive: true });
    return () => scroller.removeEventListener("scroll", record);
  };
}

/** The nearest ancestor of `element` that scrolls its content. */
function scrollingParent(element: HTMLElement): HTMLElement | null {
  for (let parent = element.parentElement; parent; parent = parent.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(parent).overflowY)) return parent;
  }
  return null;
}

/** The state of the profile list of the window. */
export const listView = new ListView();
