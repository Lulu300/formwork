import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import {
  bundleName,
  confirmationMatches,
  defaultProfileRow,
  libreofficeInstallCommand,
  recentCountChoices,
  sectionForKey,
  withFormat,
} from "./sections";

describe("sectionForKey", () => {
  it("steps through the sections with the arrows and wraps around", () => {
    expect(sectionForKey("appearance", "ArrowDown")).toBe("home");
    expect(sectionForKey("home", "ArrowRight")).toBe("conversion");
    expect(sectionForKey("advanced", "ArrowDown")).toBe("appearance");
    expect(sectionForKey("appearance", "ArrowUp")).toBe("advanced");
    expect(sectionForKey("conversion", "ArrowLeft")).toBe("home");
  });

  it("goes to the ends with Home and End, and ignores other keys", () => {
    expect(sectionForKey("conversion", "Home")).toBe("appearance");
    expect(sectionForKey("home", "End")).toBe("advanced");
    expect(sectionForKey("home", "Enter")).toBeNull();
    expect(sectionForKey("home", "a")).toBeNull();
  });
});

describe("withFormat", () => {
  it("checks and unchecks a format in the order of the chips", () => {
    expect(withFormat(["docx"], "pdf", true)).toEqual(["docx", "pdf"]);
    expect(withFormat(["pdf"], "docx", true)).toEqual(["docx", "pdf"]);
    expect(withFormat(["docx", "pdf"], "docx", false)).toEqual(["pdf"]);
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

describe("libreofficeInstallCommand", () => {
  it("gives the install command of the OS the window runs on", () => {
    const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15";
    const windows = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Edg/131.0";
    const linux = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15";
    expect(libreofficeInstallCommand(mac)).toBe("brew install --cask libreoffice");
    expect(libreofficeInstallCommand(windows)).toBe("winget install TheDocumentFoundation.LibreOffice");
    expect(libreofficeInstallCommand(linux)).toBe("sudo apt install libreoffice-writer");
  });
});
