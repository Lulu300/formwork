import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "$lib/api";
import { MAX_COVERS, clearCovers, loadGallery, loadThemeCover, themeCover, themes } from "./theme-catalog.svelte";

vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  themePreview: vi.fn(),
  themeGallery: vi.fn(),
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
