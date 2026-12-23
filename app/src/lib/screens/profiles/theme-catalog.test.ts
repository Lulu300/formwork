import { svelte } from "@sveltejs/vite-plugin-svelte";
import { build, type Rollup } from "vite";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ProfileFamily } from "#lib/api/profile.ts";
import type { Preview } from "#lib/api/profiles.ts";
import type { Output } from "#lib/api/results.ts";
import * as themesApi from "#lib/api/themes.ts";
import { MAX_COVERS, clearCovers, loadGallery, loadThemeCover, themeCover, themes } from "./theme-catalog.svelte";

vi.mock("#lib/api/themes.ts", async (original) => ({
  ...(await original<typeof import("#lib/api/themes.ts")>()),
  themePreview: vi.fn(),
  themeGallery: vi.fn(),
}));

/** A profile family named `id`; Acme is made up. */
const profile = (id: string) => ({ id, name: id, default_lang: "fr", variants: {} }) as ProfileFamily;

/** The renders asked for and not answered yet, each with the way to answer it. */
let pending: (() => void)[] = [];

beforeEach(() => {
  clearCovers();
  pending = [];
  vi.mocked(themesApi.themePreview).mockReset();
  vi.mocked(themesApi.themePreview).mockImplementation(
    () => new Promise((resolve) => pending.push(() => resolve({ value: { files: ["a.png"] } } as Output<Preview>))),
  );
});

describe("theme covers", () => {
  it("are made at most MAX_COVERS at a time", async () => {
    for (let n = 0; n < 5; n++) loadThemeCover(profile(`p${n}`), "fr");
    expect(themesApi.themePreview).toHaveBeenCalledTimes(MAX_COVERS);
    pending.shift()!();
    await vi.waitFor(() => expect(themesApi.themePreview).toHaveBeenCalledTimes(MAX_COVERS + 1));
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

  it("prefers the compact thumbnail over the full-resolution page when provided", async () => {
    vi.mocked(themesApi.themePreview).mockResolvedValueOnce({
      value: { files: ["1.png"], thumbs: ["1-thumb.png"] },
    } as Output<Preview>);
    loadThemeCover(profile("thumb"), "fr");
    await vi.waitFor(() => expect(themeCover(profile("thumb"), "fr")).toBe("1-thumb.png"));
  });
});

/**
 * The harness built with this module for the browser, where effects run: its `#lib/api/themes.ts`
 * asks `systemFonts` for the fonts.
 */
async function buildHarness(
  systemFonts: (refresh?: boolean) => Promise<string[]>,
): Promise<typeof import("./theme-catalog.harness.svelte")> {
  vi.stubGlobal("formworkSystemFonts", systemFonts);
  const built = await build({
    configFile: false,
    logLevel: "silent",
    plugins: [
      {
        name: "fake-api",
        enforce: "pre",
        resolveId: (id) => (id === "#lib/api/themes.ts" ? "\0api" : null),
        load: (id) => (id === "\0api" ? "export const systemFonts = (refresh = false) => formworkSystemFonts(refresh);" : null),
      },
      svelte({ configFile: false }),
    ],
    build: {
      write: false,
      minify: false,
      lib: { entry: "src/lib/screens/profiles/theme-catalog.harness.svelte.ts", formats: ["iife"], name: "harness" },
      // `themesApi.themeCatalog` and the other calls the fake leaves out are never made.
      rolldownOptions: { onwarn: () => {} },
    },
  });
  const [{ output }] = built as Rollup.RollupOutput[];
  // Evaluated here rather than imported: Vitest would load it as a server module.
  return new Function(`${output[0].code}; return harness;`)();
}

describe("system fonts", () => {
  it("are asked when a font menu opens, once, released on unmount, and stale answers are ignored", async () => {
    const answers: ((fonts: string[]) => void)[] = [];
    const systemFonts = vi.fn((_refresh?: boolean) => new Promise<string[]>((resolve) => answers.push(resolve)));
    const { mount, flushSync, themes, staleSystemFonts } = await buildHarness(systemFonts);
    const answer = async (n: number, fonts: string[]) => {
      answers[n](fonts);
      await new Promise((resolve) => setTimeout(resolve, 0));
      flushSync();
    };

    const first = mount();
    expect(systemFonts).not.toHaveBeenCalled();
    first.open();
    first.open();
    expect(systemFonts).toHaveBeenCalledTimes(1);
    expect(systemFonts).toHaveBeenLastCalledWith(false);
    await answer(0, ["Acme Sans"]);
    expect(themes.system).toEqual(["Acme Sans"]);
    first.open();
    expect(systemFonts).toHaveBeenCalledTimes(1);

    // The window was away: the next opening asks for a new scan, keeping the list meanwhile.
    staleSystemFonts();
    first.open();
    expect(systemFonts).toHaveBeenCalledTimes(2);
    expect(systemFonts).toHaveBeenLastCalledWith(true);
    expect(themes.system).toEqual(["Acme Sans"]);
    await answer(1, ["Acme Sans", "Acme Mono"]);
    expect(themes.system).toEqual(["Acme Sans", "Acme Mono"]);
    first.unmount();
    expect(themes.system).toBeNull();

    // Unmounted before its answer: the late list is dropped.
    const second = mount();
    second.open();
    second.unmount();
    await answer(2, ["Stale"]);
    expect(themes.system).toBeNull();
    vi.unstubAllGlobals();
  });
});

describe("the gallery", () => {
  it("is read once per language, when asked for", () => {
    vi.mocked(themesApi.themeGallery).mockResolvedValue([]);
    expect(themes.galleryLanguage).toBeNull();
    loadGallery("fr");
    loadGallery("fr");
    expect(themesApi.themeGallery).toHaveBeenCalledOnce();
  });
});
