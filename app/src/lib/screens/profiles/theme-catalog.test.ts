import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "$lib/api";
import {
  MAX_COVERS,
  clearCovers,
  loadGallery,
  loadThemeCover,
  themeCover,
  themes,
  useSystemFonts,
} from "./theme-catalog.svelte";

vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  themePreview: vi.fn(),
  themeGallery: vi.fn(),
  systemFonts: vi.fn(),
}));

/** A profile family named `id`; Acme is made up. */
const profile = (id: string) => ({ id, name: id, default_lang: "fr", variants: {} }) as api.ProfileFamily;

/** The renders asked for and not answered yet, each with the way to answer it. */
let pending: (() => void)[] = [];

beforeEach(() => {
  clearCovers();
  pending = [];
  vi.mocked(api.themePreview).mockReset();
  vi.mocked(api.themePreview).mockImplementation(
    () => new Promise((resolve) => pending.push(() => resolve({ value: { files: ["a.png"] } } as api.Output<api.Preview>))),
  );
});

describe("theme covers", () => {
  it("are made at most MAX_COVERS at a time", async () => {
    for (let n = 0; n < 5; n++) loadThemeCover(profile(`p${n}`), "fr");
    expect(api.themePreview).toHaveBeenCalledTimes(MAX_COVERS);
    pending.shift()!();
    await vi.waitFor(() => expect(api.themePreview).toHaveBeenCalledTimes(MAX_COVERS + 1));
    // Answer the rest, so that no render stays pending for the next test.
    for (let round = 0; round < 3; round++) {
      while (pending.length > 0) pending.shift()!();
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
  });

  it("are forgotten when the profile list is read again", async () => {
    loadThemeCover(profile("p"), "fr");
    pending.shift()!();
    await vi.waitFor(() => expect(themeCover(profile("p"), "fr")).toBe("a.png"));
    clearCovers();
    expect(themeCover(profile("p"), "fr")).toBeUndefined();
  });
});

describe("the gallery", () => {
  it("is read once per language, when asked for", () => {
    vi.mocked(api.themeGallery).mockResolvedValue([]);
    expect(themes.galleryLanguage).toBeNull();
    loadGallery("fr");
    loadGallery("fr");
    expect(api.themeGallery).toHaveBeenCalledOnce();
  });
});

describe("the fonts of this computer", () => {
  it("are dropped when the view that shows them goes, and read again when one comes back", async () => {
    vi.mocked(api.systemFonts).mockResolvedValue(["Acme Sans"]);
    const release = useSystemFonts();
    await vi.waitFor(() => expect(themes.system).toEqual(["Acme Sans"]));
    release();
    expect(themes.system).toBeNull();
    const again = useSystemFonts();
    await vi.waitFor(() => expect(themes.system).toEqual(["Acme Sans"]));
    expect(api.systemFonts).toHaveBeenCalledTimes(2);
    again();
  });

  it("stay dropped when the list arrives after the view went", async () => {
    let answer: (families: string[]) => void = () => {};
    vi.mocked(api.systemFonts).mockReturnValue(new Promise((resolve) => (answer = resolve)));
    useSystemFonts()();
    answer(["Acme Sans"]);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(themes.system).toBeNull();
  });
});
