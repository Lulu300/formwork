import { describe, expect, it, vi } from "vitest";

import * as api from "$lib/api";
import { commandLine } from "./agents";
import { detectEngines, detectEnginesOnce, lookUpCommandLineOnce, lookups } from "./lookups.svelte";
import {
  bundleName,
  confirmationMatches,
  defaultProfileRow,
  recentCountChoices,
  sectionForKey,
  withFormat,
} from "./sections";

vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  detectPdfEngines: vi.fn(),
}));
vi.mock("./agents", async (original) => ({
  ...(await original<typeof import("./agents")>()),
  commandLine: vi.fn(),
}));

describe("sectionForKey", () => {
  it("steps through the sections with the arrows and wraps around", () => {
    expect(sectionForKey("appearance", "ArrowDown")).toBe("home");
    expect(sectionForKey("home", "ArrowRight")).toBe("conversion");
    expect(sectionForKey("advanced", "ArrowDown")).toBe("cli");
    expect(sectionForKey("cli", "ArrowDown")).toBe("fields");
    expect(sectionForKey("fields", "ArrowDown")).toBe("appearance");
    expect(sectionForKey("appearance", "ArrowUp")).toBe("fields");
    expect(sectionForKey("conversion", "ArrowLeft")).toBe("home");
  });

  it("goes to the ends with Home and End, and ignores other keys", () => {
    expect(sectionForKey("conversion", "Home")).toBe("appearance");
    expect(sectionForKey("home", "End")).toBe("fields");
    expect(sectionForKey("home", "Enter")).toBeNull();
    expect(sectionForKey("home", "a")).toBeNull();
  });
});

describe("withFormat", () => {
  it("checks and unchecks a format in the order of the chips", () => {
    expect(withFormat(["docx"], "pdf", true)).toEqual(["docx", "pdf"]);
    expect(withFormat(["pdf"], "docx", true)).toEqual(["docx", "pdf"]);
    expect(withFormat(["docx", "pdf"], "docx", false)).toEqual(["pdf"]);
    expect(withFormat(["pdf"], "html", true)).toEqual(["pdf", "html"]);
    expect(withFormat(["html", "docx"], "pdf", true)).toEqual(["docx", "pdf", "html"]);
  });

  it("keeps the last checked format", () => {
    expect(withFormat(["pdf"], "pdf", false)).toEqual(["pdf"]);
  });
});

describe("confirmationMatches", () => {
  it("accepts the word in any case, with outer spaces", () => {
    expect(confirmationMatches("supprimer", "supprimer")).toBe(true);
    expect(confirmationMatches("  SUPPRIMER ", "supprimer")).toBe(true);
    expect(confirmationMatches("Delete", "delete")).toBe(true);
  });

  it("refuses another word, a part of it or nothing", () => {
    expect(confirmationMatches("delete", "supprimer")).toBe(false);
    expect(confirmationMatches("supprim", "supprimer")).toBe(false);
    expect(confirmationMatches("", "supprimer")).toBe(false);
  });
});

describe("bundleName", () => {
  it("names the backup after the local day", () => {
    expect(bundleName("profiles", new Date(2026, 10, 6, 23, 30))).toBe(
      "profiles-2026-11-06.formwork-profiles",
    );
    expect(bundleName("profils", new Date(2027, 0, 15))).toBe("profils-2027-01-15.formwork-profiles");
  });
});

describe("defaultProfileRow", () => {
  const family = (id: string, langs: string[]) =>
    ({ id, name: id, default_lang: langs[0], variants: Object.fromEntries(langs.map((lang) => [lang, {}])) }) as api.ProfileFamily;
  const profiles = [family("default", ["en"]), family("acme-report", ["fr", "en"])];

  it("shows the built-in profile without a way back when none is chosen", () => {
    const row = defaultProfileRow(null, null, profiles);
    expect(row.profile?.id).toBe("default");
    expect(row.languages).toEqual(["en"]);
    expect(row.chosenOther).toBe(false);
    expect(row.gone).toBeNull();
  });

  it("shows the chosen profile with its languages and the way back", () => {
    const row = defaultProfileRow("acme-report", null, profiles);
    expect(row.profile?.id).toBe("acme-report");
    expect(row.languages).toEqual(["fr", "en"]);
    expect(row.chosenOther).toBe(true);
  });

  it("falls back to the built-in profile when the chosen one is gone", () => {
    const deleted = defaultProfileRow("old", null, profiles);
    expect(deleted.gone).toBe("old");
    expect(deleted.profile?.id).toBe("default");
    expect(deleted.chosenOther).toBe(true);
    const dropped = defaultProfileRow(null, "old", profiles);
    expect(dropped.gone).toBe("old");
    expect(dropped.chosenOther).toBe(false);
  });

  it("reports nothing gone before the profile list is read", () => {
    const row = defaultProfileRow("acme-report", null, []);
    expect(row.gone).toBeNull();
    expect(row.profile).toBeUndefined();
    expect(row.languages).toEqual([]);
  });
});

describe("recentCountChoices", () => {
  it("offers the usual numbers", () => {
    expect(recentCountChoices(5)).toEqual([3, 5, 10, 20]);
  });

  it("keeps a number from the settings file that the list lacks, in order", () => {
    expect(recentCountChoices(8)).toEqual([3, 5, 8, 10, 20]);
    expect(recentCountChoices(50)).toEqual([3, 5, 10, 20, 50]);
  });
});

// Only the section shown is mounted: what a section looks up on this computer is kept, so
// that a section shown again does not look again.
describe("the look-ups of the sections", () => {
  it("find the PDF engines once, and again on Redetect", async () => {
    vi.mocked(api.detectPdfEngines).mockResolvedValue({ found: [] } as unknown as api.PdfEngines);
    detectEnginesOnce();
    detectEnginesOnce();
    await vi.waitFor(() => expect(lookups.enginesAt).not.toBeNull());
    expect(api.detectPdfEngines).toHaveBeenCalledOnce();
    await detectEngines();
    detectEnginesOnce();
    expect(api.detectPdfEngines).toHaveBeenCalledTimes(2);
  });

  it("find the CLI once", async () => {
    vi.mocked(commandLine).mockRejectedValue(new Error("no answer"));
    lookUpCommandLineOnce();
    lookUpCommandLineOnce();
    await vi.waitFor(() => expect(lookups.cli).toBe("failed"));
    expect(commandLine).toHaveBeenCalledOnce();
  });
});
