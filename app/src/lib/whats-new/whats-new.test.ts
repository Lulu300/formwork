import { describe, expect, it } from "vitest";

import cargo from "../../../../Cargo.toml?raw";
import { type Language, messages } from "#lib/i18n/index.ts";
import { PLACEHOLDER, type Release, compareReleases, loadReleases, parseReleases, releasesSince } from "./index";

/** The app's version, from the workspace `Cargo.toml`, as the release package sets it. */
const appVersion = /^\[workspace\.package\][^[]*?^version = "([^"]+)"/m.exec(cargo)?.[1] ?? "";

/** The first version with a what's-new section. */
const FIRST = "4.8.0";

/** The app languages, and the languages of the what's-new files. */
const LANGUAGES = Object.keys(messages) as Language[];
const FILES = Object.keys(import.meta.glob("./*.md")).map((path) => path.slice(2, -3));

const release = (version: string): Release => ({ version, lines: [version] });

describe("the what's-new files", () => {
  it("exist for every app language and list the same versions, newest first", async () => {
    expect(FILES.sort()).toEqual([...LANGUAGES].sort());
    const english = (await loadReleases("en")).map((entry) => entry.version);
    expect(english).toContain(FIRST);
    expect([...english].sort(compareReleases).reverse()).toEqual(english);
    for (const language of LANGUAGES) {
      const releases = await loadReleases(language);
      expect(releases.map((entry) => entry.version), language).toEqual(english);
      for (const { version, lines } of releases) {
        expect(lines.length, `${language} ${version}`).toBeGreaterThan(0);
        expect(lines.length, `${language} ${version}`).toBeLessThanOrEqual(5);
      }
    }
  });

  // The release check: the release package writes its version's section in every language.
  it("have the app's version written in every language", async () => {
    expect(appVersion).toMatch(/^\d+\.\d+\.\d+/);
    for (const language of LANGUAGES) {
      const releases = await loadReleases(language);
      const shipped = releases.filter((entry) => compareReleases(entry.version, appVersion) <= 0);
      for (const { version, lines } of shipped) expect(lines, `${language} ${version}`).not.toContain(PLACEHOLDER);
      if (compareReleases(appVersion, FIRST) >= 0) {
        expect(shipped[0]?.version, `${language}: no section for ${appVersion}`).toBe(appVersion);
      }
    }
  });
});

describe("parseReleases", () => {
  it("reads each section's lines and leaves out the text above them", () => {
    const text = "# What's new\n\n- the format\n\n## 4.9.0\n\n- One.\n<!-- note -->\n- Two.\n\n## 4.8.0\n- Three.\n";
    expect(parseReleases(text)).toEqual([
      { version: "4.9.0", lines: ["One.", "Two."] },
      { version: "4.8.0", lines: ["Three."] },
    ]);
  });
});

describe("releasesSince", () => {
  const releases = ["4.10.0", "4.9.1", "4.9.0", "4.8.0"].map(release);
  const versions = (previous: string | null, current: string) =>
    releasesSince(releases, previous, current).map((entry) => entry.version);

  it("shows the releases after the previous version, up to this one", () => {
    expect(versions("4.8.0", "4.9.1")).toEqual(["4.9.1", "4.9.0"]);
    expect(versions("4.9.0", "4.10.0")).toEqual(["4.10.0", "4.9.1"]);
  });

  it("shows this version's own after 4.7.0 or between two pre-releases", () => {
    expect(versions(null, "4.9.0")).toEqual(["4.9.0"]);
    expect(versions("4.9.0-dev.1", "4.9.0-dev.2")).toEqual(["4.9.0"]);
    expect(versions("4.9.1", "4.9.2")).toEqual([]);
  });
});
