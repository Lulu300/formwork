import { afterEach, describe, expect, it, vi } from "vitest";

import type * as api from "#lib/api/profile.ts";
import { ListView } from "./list-view.svelte";

function family(id: string, organization: string, langs: string[]): api.ProfileFamily {
  const variants = Object.fromEntries(langs.map((lang) => [lang, {} as api.Variant]));
  return { id, name: id, organization, default_lang: langs[0], variants };
}

const report = family("report", "Acme", ["fr", "en"]);
const memo = family("memo", "Acme", ["fr"]);
const letter = family("letter", "Globex", ["de"]);
const ids = (view: ListView, profiles: api.ProfileFamily[]) =>
  view.groups(profiles).flatMap((group) => group.profiles.map((profile) => profile.id));

describe("profile list state", () => {
  it("keeps the search, grouping and language filter, and shows profiles saved meanwhile", () => {
    const view = new ListView();
    view.search = "acme";
    view.groupBy = "kind";
    view.lang = "fr";
    expect(ids(view, [report, memo, letter])).toEqual(["memo", "report"]);
    // Back from the editor, where a profile was added and another removed.
    const added = family("minutes", "Acme", ["fr"]);
    expect(ids(view, [report, added, letter])).toEqual(["minutes", "report"]);
    expect(view.groupBy).toBe("kind");
  });

  it("drops the language filter while no profile has that language", () => {
    const view = new ListView();
    view.lang = "de";
    expect(view.languageIn([report, memo])).toBe("");
    expect(ids(view, [report, memo])).toEqual(["memo", "report"]);
    // The choice stays: the language is back once a profile has it again.
    expect(view.languageIn([report, letter])).toBe("de");
  });
});

describe("profile list scroll", () => {
  afterEach(() => vi.unstubAllGlobals());

  /** A list element inside a scrolling container, as the tab panel holds it. */
  function shown() {
    const scroller = Object.assign(new EventTarget(), { scrollTop: 0, overflowY: "auto", parentElement: null });
    const list = { parentElement: scroller } as unknown as HTMLElement;
    vi.stubGlobal("getComputedStyle", (element: { overflowY?: string }) => ({
      overflowY: element.overflowY ?? "visible",
    }));
    return { scroller, list };
  }

  it("scrolls the list back to where it was when it shows again", () => {
    const view = new ListView();
    const first = shown();
    const stop = view.keepScroll(first.list);
    first.scroller.scrollTop = 420;
    first.scroller.dispatchEvent(new Event("scroll"));
    stop?.();
    // The editor scrolls the same container: the list keeps its own position.
    first.scroller.scrollTop = 0;
    first.scroller.dispatchEvent(new Event("scroll"));

    const again = shown();
    view.keepScroll(again.list);
    expect(again.scroller.scrollTop).toBe(420);
  });
});
