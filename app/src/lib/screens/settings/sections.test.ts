import { describe, expect, it } from "vitest";

import { bundleName, confirmationMatches, sectionForKey, withFormat } from "./sections";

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
