import { describe, expect, it } from "vitest";

import { family } from "./fixtures";
import {
  filterProfiles,
  groupProfiles,
  languageCounts,
  languageName,
  profileDetails,
  profileTitle,
  usedValues,
} from "./list";

const PROFILES = [
  family("audit", "Rapport d'audit", { organization: "Acme", kind: "Rapport" }),
  family("annual", "Annual report", { organization: "acme", kind: "Rapport" }, ["en"]),
  family("note", "Note interne", { organization: "Interne", kind: "Note" }, ["fr", "en"]),
  family("default", "Default", {}, ["en"]),
  family("proc", "Procédure", { organization: "Acme", kind: "Procédure" }, ["fr", "en", "de"]),
];

describe("the profile list", () => {
  it("groups by organization, alphabetically, the profiles without one last", () => {
    const groups = groupProfiles(PROFILES, "organization");
    expect(groups.map((group) => group.name)).toEqual(["Acme", "Interne", null]);
    // `Acme` and `acme` are one group; profiles by name.
    expect(groups[0].profiles.map((p) => p.id)).toEqual(["annual", "proc", "audit"]);
    expect(groups[2].profiles.map((p) => p.id)).toEqual(["default"]);
  });

  it("groups by kind", () => {
    const groups = groupProfiles(PROFILES, "kind");
    expect(groups.map((group) => group.name)).toEqual(["Note", "Procédure", "Rapport", null]);
  });

  it("searches the name, organization and kind, ignoring case and accents", () => {
    const ids = (search: string, lang = "") =>
      filterProfiles(PROFILES, { search, lang }).map((p) => p.id);
    expect(ids("procedure")).toEqual(["proc"]);
    expect(ids("ACME rapport")).toEqual(["audit", "annual"]);
    expect(ids("interne")).toEqual(["note"]);
    expect(ids("")).toHaveLength(5);
    expect(ids("", "de")).toEqual(["proc"]);
    expect(ids("note", "de")).toEqual([]);
  });

  it("counts the profiles of each language, most used first", () => {
    expect(languageCounts(PROFILES)).toEqual([
      { lang: "en", count: 4 },
      { lang: "fr", count: 3 },
      { lang: "de", count: 1 },
    ]);
  });

  it("names languages in themselves for lists, and in the UI language for sentences", () => {
    expect(languageName("de")).toBe("Deutsch");
    expect(languageName("de", "fr")).toBe("allemand");
    expect(languageName("und")).toBe("UND");
  });

  it("suggests the organizations and kinds already used, once each", () => {
    expect(usedValues(PROFILES, "organization")).toEqual(["Acme", "Interne"]);
    expect(usedValues(PROFILES, "kind")).toEqual(["Note", "Procédure", "Rapport"]);
  });
});

describe("profile labels", () => {
  it("name a profile with its organization, and list its organization and kind", () => {
    const acme = { name: "Rapport technique", organization: "Acme", kind: "Rapport" };
    expect(profileTitle(acme)).toBe("Acme — Rapport technique");
    expect(profileTitle({ name: "Mémo" })).toBe("Mémo");
    expect(profileDetails(acme)).toBe("Acme · Rapport");
    expect(profileDetails({ kind: "Note" }, null, "memo")).toBe("Note · memo");
    expect(profileDetails({})).toBe("");
  });
});
