import { describe, expect, it } from "vitest";

import type { ProfileFamily } from "$lib/api/profile";
import { MOST_USED_MAX, pickerGroups, pickerThemes, preselect, variantFor } from "./picker";

function family(id: string, extra: Partial<ProfileFamily> = {}, languages = ["fr"]): ProfileFamily {
  const variant = { template: "t.docx", body: null, fields: {}, options: {} };
  return {
    id,
    name: id,
    default_lang: languages[0],
    variants: Object.fromEntries(languages.map((lang) => [lang, variant])),
    ...extra,
  };
}

describe("preselection (D19)", () => {
  const available = ["default", "corp", "memo", "lyon"];
  const base = { named: null, defaultProfile: null, available };

  it("takes the profile the file names first, in the file's language", () => {
    expect(
      preselect({ ...base, named: "corp", namedLang: "en", folder: { id: "lyon" }, defaultProfile: "memo" }),
    ).toEqual({ id: "corp", lang: "en", reason: "file" });
  });

  it("then the folder's profile, then the Settings default, then default", () => {
    expect(preselect({ ...base, folder: { id: "lyon", lang: "fr" }, defaultProfile: "memo" })).toEqual({
      id: "lyon",
      lang: "fr",
      reason: "folder",
    });
    expect(preselect({ ...base, defaultProfile: "memo" })).toEqual({ id: "memo", reason: "default" });
    expect(preselect(base)).toEqual({ id: "default", reason: "default" });
  });

  it("takes the built-in theme a Markdown file names first", () => {
    const named = { ...base, named: "corp", namedTheme: "report", themes: ["report"] };
    expect(preselect({ ...named, markdown: true })).toEqual({ id: "report", reason: "file", theme: true });
    expect(preselect({ ...named, markdown: false })).toEqual({ id: "corp", reason: "file" });
    expect(preselect({ ...named, namedTheme: "gone", markdown: true })).toEqual({ id: "corp", reason: "file" });
  });

  it("takes a pinned folder's built-in theme for Markdown only, else the default", () => {
    const folder = { id: "report", theme: true };
    expect(preselect({ ...base, folder, themes: ["report"], markdown: false })).toEqual({ id: "default", reason: "default" });
    expect(preselect({ ...base, folder, themes: ["paper", "report"], markdown: true })).toEqual({
      id: "report",
      reason: "folder",
      theme: true,
    });
    // Not a profile of the same id, and not before the themes are known.
    expect(preselect({ ...base, folder: { id: "corp", theme: true }, themes: ["report"], markdown: true })).toEqual({
      id: "default",
      reason: "default",
    });
    expect(preselect({ ...base, folder, markdown: true })).toEqual({ id: "default", reason: "default" });
  });

  it("skips a profile that cannot be picked", () => {
    expect(preselect({ ...base, named: "gone", folder: { id: "gone too" }, defaultProfile: "gone" })).toEqual({
      id: "default",
      reason: "default",
    });
    expect(preselect({ ...base, available: [] })).toBeNull();
  });
});

describe("variant a click picks", () => {
  const report = family("report", { default_lang: "en" }, ["en", "fr", "de"]);

  it("is the language asked for, else the detected one, else the default", () => {
    expect(variantFor(report, "fr", "de")).toBe("de");
    expect(variantFor(report, "fr-FR")).toBe("fr");
    expect(variantFor(report, "FR")).toBe("fr");
    expect(variantFor(report, "es")).toBe("en");
    expect(variantFor(report, null, "it")).toBe("en");
  });
});

describe("picker groups", () => {
  const profiles = [
    family("audit", { name: "Audit", organization: "Acme", kind: "Report" }),
    family("note", { name: "Note", organization: "Interne", kind: "Note" }),
    family("tech", { name: "Rapport technique", organization: "ACME", kind: "Report" }),
    family("default", { name: "Default" }),
  ];

  it("group by organization or kind, the profiles without one last", () => {
    const names = (by: "organization" | "kind") =>
      pickerGroups(profiles, { by, search: "" }).map((group) => [group.name, group.profiles.map((p) => p.id)]);
    expect(names("organization")).toEqual([
      ["Acme", ["audit", "tech"]],
      ["Interne", ["note"]],
      [null, ["default"]],
    ]);
    expect(names("kind")).toEqual([
      ["Note", ["note"]],
      ["Report", ["audit", "tech"]],
      [null, ["default"]],
    ]);
  });

  it("put the most used first when the history gives counts, and hide the group without", () => {
    const groups = pickerGroups(profiles, {
      by: "organization",
      search: "",
      mostUsed: [
        { id: "note", count: 2 },
        { id: "tech", count: 9 },
        { id: "gone", count: 5 },
        { id: "audit", count: 0 },
      ],
    });
    expect(groups[0]).toMatchObject({ kind: "most-used", key: "most-used" });
    expect(groups[0].profiles.map((p) => p.id)).toEqual(["tech", "note"]);
    expect(pickerGroups(profiles, { by: "organization", search: "" })[0].kind).toBe("group");
    expect(pickerGroups(profiles, { by: "organization", search: "", mostUsed: [] })[0].kind).toBe("group");
  });

  it("keep at most a few most used, and the search narrows every group", () => {
    const many = Array.from({ length: MOST_USED_MAX + 3 }, (_, n) => family(`p${n}`));
    const used = many.map((p, n) => ({ id: p.id, count: n + 1 }));
    expect(pickerGroups(many, { by: "kind", search: "", mostUsed: used })[0].profiles).toHaveLength(MOST_USED_MAX);

    const found = pickerGroups(profiles, { by: "organization", search: "rapport", mostUsed: [{ id: "note", count: 1 }] });
    expect(found.map((group) => group.profiles.map((p) => p.id))).toEqual([["tech"]]);
  });
});

describe("outputs filter and built-in themes (V4-D12)", () => {
  const theme = { body: null, fields: {}, options: {} };
  const profiles = [
    family("default", { name: "Default" }),
    family("memo", { name: "Memo", organization: "Acme" }),
    { ...family("notes", { name: "Notes", organization: "Acme" }), variants: { en: theme }, theme: {} },
  ];
  const names = (groups: ReturnType<typeof pickerGroups>) => groups.flatMap((group) => group.profiles.map((p) => p.id));

  it("narrows the groups by part, keeping default and the profile the file names", () => {
    expect(names(pickerGroups(profiles, { by: "organization", search: "", parts: "theme" }))).toEqual([
      "notes",
      "default",
    ]);
    expect(names(pickerGroups(profiles, { by: "organization", search: "", parts: "word", keep: ["notes"] }))).toEqual([
      "memo",
      "notes",
      "default",
    ]);
  });

  it("lists the built-in themes the search matches, none in the Word view", () => {
    const themes = [
      { id: "paper", name: "Papier", purpose: "README, notes" },
      { id: "report", name: "Rapport", purpose: "Rapports techniques" },
    ];
    expect(pickerThemes(themes, "", "all")).toEqual(themes);
    expect(pickerThemes(themes, "rapport", "theme").map((theme) => theme.id)).toEqual(["report"]);
    expect(pickerThemes(themes, "notes", "all").map((theme) => theme.id)).toEqual(["paper"]);
    expect(pickerThemes(themes, "", "word")).toEqual([]);
  });
});
