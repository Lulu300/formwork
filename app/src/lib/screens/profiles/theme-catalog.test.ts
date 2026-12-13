import { svelte } from "@sveltejs/vite-plugin-svelte";
import { build, type Rollup } from "vite";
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

  it("prefers the compact thumbnail over the full-resolution page when provided", async () => {
    vi.mocked(api.themePreview).mockResolvedValueOnce({
      value: { files: ["1.png"], thumbs: ["1-thumb.png"] },
    } as api.Output<api.Preview>);
    loadThemeCover(profile("thumb"), "fr");
    await vi.waitFor(() => expect(themeCover(profile("thumb"), "fr")).toBe("1-thumb.png"));
  });
});

/**
 * The harness built with this module for the browser, where effects run: its `$lib/api`
 * asks `systemFonts` for the fonts.
 */
async function buildHarness(
  systemFonts: () => Promise<string[]>,
): Promise<typeof import("./theme-catalog.harness.svelte")> {
  vi.stubGlobal("formworkSystemFonts", systemFonts);
  const built = await build({
    configFile: false,
    logLevel: "silent",
    plugins: [
      {
        name: "fake-api",
        enforce: "pre",
        resolveId: (id) => (id === "$lib/api" ? "\0api" : null),
        load: (id) => (id === "\0api" ? "export const systemFonts = () => formworkSystemFonts();" : null),
      },
      svelte({ configFile: false }),
    ],
    build: {
      write: false,
      minify: false,
      lib: { entry: "src/lib/screens/profiles/theme-catalog.harness.svelte.ts", formats: ["iife"], name: "harness" },
      // `api.themeCatalog` and the other calls the fake leaves out are never made.
      rolldownOptions: { onwarn: () => {} },
    },
  });
  const [{ output }] = built as Rollup.RollupOutput[];
  // Evaluated here rather than imported: Vitest would load it as a server module.
  return new Function(`${output[0].code}; return harness;`)();
}

describe("system fonts", () => {
  it("are asked once per mount, released on unmount, and stale answers are ignored", async () => {
    const answers: ((fonts: string[]) => void)[] = [];
    const systemFonts = vi.fn(() => new Promise<string[]>((resolve) => answers.push(resolve)));
    const { mount, flushSync, themes } = await buildHarness(systemFonts);
    const answer = async (n: number, fonts: string[]) => {
      answers[n](fonts);
      await new Promise((resolve) => setTimeout(resolve, 0));
      flushSync();
    };

    const unmount = mount();
    expect(systemFonts).toHaveBeenCalledTimes(1);
    await answer(0, ["Acme Sans"]);
    expect(themes.system).toEqual(["Acme Sans"]);
    expect(systemFonts).toHaveBeenCalledTimes(1);
    unmount();
    expect(themes.system).toBeNull();

    // Unmounted before its answer: the late list is dropped.
    mount()();
    await answer(1, ["Stale"]);
    expect(themes.system).toBeNull();

    const last = mount();
    await answer(2, ["Acme Serif"]);
    expect(themes.system).toEqual(["Acme Serif"]);
    expect(systemFonts).toHaveBeenCalledTimes(3);
    last();
    vi.unstubAllGlobals();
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
