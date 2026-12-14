import { describe, expect, it, vi } from "vitest";

import type * as api from "$lib/api";
import { debounced } from "$lib/ui/debounce";
import { type PreviewPart, type Section, pageDraft, previewRule, previewState } from "./preview-state";

const pages = (stale?: boolean): api.Preview => ({
  lang: "fr",
  pages: 2,
  engine: "libreoffice",
  date: "2026-11-26T10:00:00",
  files: ["/cache/1.png", "/cache/2.png"],
  stale,
});

describe("preview state", () => {
  it("offers an update for pages rendered before a change in the profile", () => {
    expect(previewState(pages(true), undefined)).toBe("stale");
    expect(previewState(pages(false), undefined)).toBe("ready");
    // A render just made says nothing: it is up to date.
    expect(previewState(pages(), undefined)).toBe("ready");
  });

  it("shows a running render first, and the pages left after a failed one", () => {
    expect(previewState(pages(true), { status: "running" })).toBe("running");
    expect(previewState(pages(true), { status: "failed", message: "LibreOffice failed" })).toBe("stale");
    expect(previewState(null, { status: "failed", message: "LibreOffice failed" })).toBe("failed");
  });

  it("tells pages not read yet from no pages", () => {
    expect(previewState(undefined, undefined)).toBe("loading");
    expect(previewState(null, undefined)).toBe("none");
    expect(previewState({ ...pages(true), files: [] }, undefined)).toBe("none");
  });
});

describe("preview rule", () => {
  const linked: { linked: boolean; part: PreviewPart } = { linked: true, part: "word" };
  const rule = (section: Section, typography = linked) => previewRule(section, "word+theme", "theme", typography);

  it("shows the only part of a profile without a switch", () => {
    for (const section of ["general", "fields", "typography"] as const) {
      expect(previewRule(section, "word", "theme", linked)).toEqual({ part: "word", switcher: false });
      expect(previewRule(section, "theme", "word", linked)).toEqual({ part: "theme", switcher: false });
    }
  });

  it("keeps the switch on Général, Champs and a linked Typographie", () => {
    expect(rule("general")).toEqual({ part: "theme", switcher: true });
    expect(rule("fields")).toEqual({ part: "theme", switcher: true });
    expect(rule("typography")).toEqual({ part: "theme", switcher: true });
  });

  it("shows Word on Mise en page and the theme on Apparence", () => {
    expect(rule("layout")).toEqual({ part: "word", switcher: false });
    expect(rule("appearance")).toEqual({ part: "theme", switcher: false });
  });

  it("follows the selected segment of an unlinked Typographie", () => {
    expect(rule("typography", { linked: false, part: "word" })).toEqual({ part: "word", switcher: false });
    expect(rule("typography", { linked: false, part: "theme" })).toEqual({ part: "theme", switcher: false });
  });
});

describe("the live theme preview", () => {
  it("serializes a draft once, after the last edit", () => {
    vi.useFakeTimers();
    const serialize = vi.fn((draft: object) => JSON.stringify(draft));
    const render = debounced((draft: object) => serialize(draft), 350);
    for (let n = 0; n < 5; n += 1) render({ n });
    expect(serialize).not.toHaveBeenCalled();
    vi.advanceTimersByTime(350);
    expect(serialize).toHaveBeenCalledTimes(1);
    expect(serialize).toHaveBeenCalledWith({ n: 4 });
    vi.useRealTimers();
  });

  it("makes the web page without embedding the fonts, and leaves the draft as it was", () => {
    const draft = { theme: { base: "report", html: { color_scheme: "dark", fonts: "embed" } } } as unknown as api.ProfileFamily;
    expect(pageDraft(draft).theme?.html).toEqual({ color_scheme: "dark", fonts: "system" });
    expect(draft.theme?.html?.fonts).toBe("embed");
  });
});
