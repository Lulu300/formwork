import { describe, expect, it } from "vitest";

import type { ProfileFamily, ProfileField, Variant } from "./api/profile";
import type { BundleEntry } from "./api/profiles";
import type { LinkBlock, ProfilePlace, PropertyLink } from "./api/templates";
import {
  aliasError,
  aliasOptions,
  associateRow,
  choosesKind,
  FREE_TEXT,
  changes,
  fieldAliases,
  filterProfiles,
  formatKind,
  fromLdml,
  groupProfiles,
  importChoices,
  importCount,
  isDropDown,
  kindChange,
  isOn,
  keptLinks,
  linkSwitch,
  listedProperties,
  languageCounts,
  languageName,
  multipleSwitch,
  newRow,
  patternKeys,
  propertyRow,
  profileDetails,
  profileTitle,
  rekeyedAliases,
  remarkedLanguages,
  renamedAliases,
  renderFailure,
  setOn,
  sourceChoices,
  sourceCycle,
  splitPlaces,
  splitRow,
  targetError,
  targetName,
  toField,
  toFields,
  toLdml,
  toRows,
  uniqueKey,
  usedValues,
  valueKind,
  yamlExample,
} from "./profiles";

const variant = (fields: Record<string, ProfileField> = {}): Variant => ({
  template: "templates/fr.docx",
  body: { start: "marker" },
  fields,
  options: {},
});

const family = (
  id: string,
  name: string,
  more: Partial<ProfileFamily> = {},
  langs = ["fr"],
): ProfileFamily => ({
  id,
  name,
  default_lang: langs[0],
  variants: Object.fromEntries(langs.map((lang) => [lang, variant()])),
  ...more,
});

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

describe("field rows", () => {
  const FIELDS: Record<string, ProfileField> = {
    title: { label: "Titre", target: "cc:Titre", required: true },
    date: { target: "text:JJ/MM/AAAA#1", format: "dd/MM/yyyy", default: { date: "conversion" } },
    issued: { source: "date", target: "text:XX juin 2026", format: "d MMMM yyyy", default: { date: "file" } },
    access: { target: "choice:Accès", options: ["Libre", "Limitée"], default: "Limitée" },
    client: { target: "cc:Client", disabled: true },
  };

  it("give back the fields they come from, date defaults included", () => {
    const rows = toRows(FIELDS);
    expect(rows.map((row) => [row.key, row.state, row.defaultKind])).toEqual([
      ["title", "required", "none"],
      ["date", "optional", "conversion"],
      ["issued", "optional", "file"],
      ["access", "optional", "fixed"],
      ["client", "disabled", "none"],
    ]);
    expect(toFields(rows)).toEqual({ fields: FIELDS });
  });

  it("write each default kind", () => {
    const [row] = toRows({ date: { target: "text:JJ/MM/AAAA" } });
    const defaultOf = (edit: Partial<typeof row>) => {
      const result = toFields([{ ...row, ...edit }]);
      return "fields" in result ? result.fields.date.default : "error";
    };
    expect(defaultOf({ defaultKind: "file" })).toEqual({ date: "file" });
    expect(defaultOf({ defaultKind: "fixed", defaultValue: " 2026-01-01 " })).toBe("2026-01-01");
    expect(defaultOf({ defaultKind: "fixed", defaultValue: " " })).toBeUndefined();
    expect(defaultOf({ defaultKind: "none", defaultValue: "kept aside" })).toBeUndefined();
  });

  it("save the options of any field, the drop-down list of a template included, and drop empty labels", () => {
    const [text] = toRows({ status: { target: "cc:formwork:status", label: "Statut" } });
    const added = toFields([{ ...text, label: " ", options: ["A", "B"] }]);
    expect(added).toEqual({ fields: { status: { target: "cc:formwork:status", options: ["A", "B"] } } });
    // A drop-down list as inspection gives it keeps its items through load and save.
    const loaded = { pays: { target: "cc:Pays", options: ["France", "Italie"], default: "France" } };
    expect(toFields(toRows(loaded))).toEqual({ fields: loaded });
  });

  it("save several values and how they are written, and see them as a change", () => {
    const fields = { scope: { target: "text:SCOPE", multiple: true, join: "comma" as const } };
    expect(toFields(toRows(fields))).toEqual({ fields });
    const [row] = toRows({ scope: { target: "text:SCOPE" } });
    // Several values on, one per line, the default: no `join` key.
    expect(toField({ ...row, multiple: true })).toEqual({ target: "text:SCOPE", multiple: true });
    // `join` means nothing for one value.
    expect(toField({ ...row, join: "comma" })).toEqual({ target: "text:SCOPE" });
    const saved = { variants: { en: { options: {}, fields: { scope: toField(row) } } } };
    const edited = { variants: { en: { options: {}, fields: { scope: toField({ ...row, multiple: true }) } } } };
    expect(changes(saved as never, edited as never)).toMatchObject([{ kind: "field", parts: ["options"] }]);
  });

  it("tpl_22 keeps the old text of a renamed option as an alias", () => {
    const [row] = toRows({ access: { target: "cc:Accès", options: ["Libre", "Limitée"] } });
    const renamed = { ...row, options: ["Libre", "Restreinte"] };
    expect(renamedAliases({}, [renamed])).toEqual({ access: { Limitée: "Restreinte" } });
    expect(renamedAliases({ access: { Limited: "Limitée" } }, [renamed])).toEqual({
      access: { Limited: "Restreinte", Limitée: "Restreinte" },
    });
    // Added, removed or unchanged: nothing to alias.
    expect(renamedAliases({}, [{ ...row, options: ["Libre"] }, row])).toEqual({});
  });

  /** A place of the template for `target`; `drop_down` for a Word drop-down list. */
  const control = (target: string, drop_down?: boolean): ProfilePlace => ({
    target,
    kind: "control",
    part: "cover",
    text: "",
    occurrence: 1,
    label: "",
    proposed: false,
    used_by: [],
    ...(drop_down ? { drop_down } : {}),
  });
  const places = [control("cc:Pays", true), control("cc:Audience"), control("cc:formwork:pays", true)];

  it("tpl_41 cannot hold several values in another tool's Word drop-down list", () => {
    expect(isDropDown({ target: "cc:Pays" }, places)).toBe(true);
    // A combo box takes any text, and Formwork chooses the kind of its own marks.
    expect(isDropDown({ target: "cc:Audience" }, places)).toBe(false);
    expect(isDropDown({ target: "cc:formwork:pays" }, places)).toBe(false);
    expect(isDropDown({ target: "text:PAYS" }, places)).toBe(false);
  });

  it("tpl_41 lets the user turn off an incompatible setting without changing it on load", () => {
    const fields = {
      due: { target: "text:DUE", source: "date", multiple: true, join: "comma" as const },
      country: { target: "cc:Pays", options: ["France"], multiple: true },
    };
    const [due, country] = toRows(fields);
    expect(multipleSwitch(due, places)).toEqual({ disabled: false, hint: "fields.multipleReserved" });
    expect(multipleSwitch(country, places)).toEqual({ disabled: false, hint: "fields.multipleDropdown" });
    expect(toFields([due, country])).toEqual({ fields });
    country.multiple = false;
    expect(multipleSwitch(country, places)).toEqual({ disabled: true, hint: "fields.multipleDropdown" });
    // Without values, the control is still a drop-down list.
    country.options = [];
    expect(multipleSwitch(country, places).disabled).toBe(true);
  });

  it("tpl_41 offers several values for a marked field with options", () => {
    const [scope] = toRows({ scope: { target: "cc:formwork:pays", options: ["Europe", "Asie"] } });
    expect(multipleSwitch(scope, places)).toEqual({ disabled: false, hint: "fields.multipleHint" });
  });

  it.each([
    ["date", "2026-12-13"],
    ["version", '"1.2"'],
    ["lang", "fr-FR"],
    ["profile", "acme-report"],
    ["toc", "true"],
    ["history", "[]"],
    ["formwork", "{}"],
  ])("tpl_41 blocks several values for %s and fields reading it", (key, example) => {
    for (const row of [newRow(` ${key} `, {}), newRow("alias", { source: key })]) {
      expect(multipleSwitch(row, [])).toEqual({ disabled: true, hint: "fields.multipleReserved" });
      expect(yamlExample({ ...row, multiple: true }, "Label", "2026-12-13")).toBe(`${key}: ${example}`);
    }
  });

  it.each(["title", "subtitle", "status"])("tpl_41 shows lines of one quoted string for %s", (source) => {
    const row = newRow("date", { source, options: ['A: "B"'], multiple: true, join: "comma" });
    expect(multipleSwitch(row, [])).toEqual({ disabled: false, hint: "fields.multipleHint" });
    expect(yamlExample(row, "Label", "")).toBe(`${source}: "A: \\"B\\"\\n…"`);
    expect(yamlExample({ ...row, multiple: false }, "Label", "")).toBe(`${source}: "A: \\"B\\""`);
  });

  it.each(["author", "scope"])("tpl_41 keeps a list for %s, quoting an item that contains a comma", (key) => {
    const row = newRow(key, { multiple: true });
    expect(multipleSwitch(row, []).disabled).toBe(false);
    expect(yamlExample(row, "Smith, Pat", "")).toBe(`${key}: ["Smith, Pat", …]`);
  });

  it("show the Markdown line a field reads", () => {
    const [title, date, version] = toRows({
      title: { target: "prop:Title", source: "heading" },
      date: { target: "text:DATE" },
      version: { target: "text:VERSION", format: "x.yz" },
    });
    expect(yamlExample(title, "Titre", "2026-12-13")).toBe("heading: Titre");
    expect(yamlExample(date, "Date", "2026-12-13")).toBe("date: 2026-12-13");
    expect(yamlExample(version, "Version", "2026-12-13")).toBe('version: "1.2"');
    expect(yamlExample({ ...title, options: ["A"], multiple: true }, "Titre", "")).toBe("heading: [A, …]");
  });

  it("need a unique key and a place unless disabled", () => {
    const [row] = toRows({ title: { target: "cc:Titre" } });
    expect(toFields([{ ...row, key: " " }])).toEqual({ key: "fields.errorEmptyKey", params: {} });
    expect(toFields([row, { ...row }])).toEqual({
      key: "fields.errorDuplicateKey",
      params: { key: "title" },
    });
    expect(toFields([{ ...row, target: "" }])).toEqual({
      key: "fields.errorNoPlace",
      params: { key: "title" },
    });
    expect(toFields([{ ...row, target: "", state: "disabled" }])).toEqual({
      fields: { title: { disabled: true } },
    });
  });

  it("start optional when added, even from a required suggestion", () => {
    const row = newRow("reference", { target: "cc:Reference", required: true });
    expect([row.origKey, row.state, row.target]).toEqual([null, "optional", "cc:Reference"]);
  });

  it("name what a target points at and tell dates from versions", () => {
    expect(targetName("text:JJ/MM/AAAA#2")).toBe("JJ/MM/AAAA");
    expect(targetName("cc:Titre#2")).toBe("Titre#2");
    const kind = (key: string, format = "") => formatKind({ key, format, source: null });
    expect([kind("x", "x.yz"), kind("x", "MM/yy"), kind("version"), kind("date"), kind("x")]).toEqual(
      ["version", "date", "version", "date", null],
    );
  });
});

describe("fields across languages", () => {
  const LIBRE = ["Libre", "Groupe", "Limitée"];
  const PUBLIC = ["Public", "Internal", "Restricted"];

  it("tpl_22 names the options of the other language by position", () => {
    const aliases = aliasOptions({}, "access", LIBRE, PUBLIC);
    expect(aliases).toEqual({ access: { Libre: "Public", Groupe: "Internal", Limitée: "Restricted" } });
    // A third language: the aliases follow the options, and a label that is its own option goes.
    const german = ["Frei", "Gruppe", "Begrenzt"];
    expect(aliasOptions(aliases, "access", PUBLIC, german).access).toEqual({
      Libre: "Frei",
      Groupe: "Gruppe",
      Limitée: "Begrenzt",
      Public: "Frei",
      Internal: "Gruppe",
      Restricted: "Begrenzt",
    });
    expect(aliasOptions(aliases, "access", PUBLIC, LIBRE)).toEqual({ access: { Public: "Libre", Internal: "Groupe", Restricted: "Limitée" } });
    expect(aliasOptions(aliases, "access", PUBLIC, ["A"])).toBe(aliases);
    // A label that is one of the new options, at another position, is no alias.
    expect(aliasOptions({}, "access", ["Libre", "Public"], ["Public", "Internal"])).toEqual({ access: { Libre: "Public" } });
  });

  it("tpl_22 associate a disabled field with a suggested place", () => {
    const [access, date] = toRows({
      access: { target: "choice:Accessibilité", options: LIBRE, default: "Limitée", required: true, disabled: true },
      date: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy" },
    });
    const moved = associateRow(access, { target: "choice:Access level", options: PUBLIC, default: "Public" });
    expect(moved.options).toBe("mapped");
    expect([moved.row.target, moved.row.state, moved.row.defaultValue, moved.row.options]).toEqual([
      "choice:Access level",
      "required",
      "Restricted",
      PUBLIC,
    ]);
    expect([moved.row.uid, moved.row.key]).toEqual([access.uid, "access"]);
    const fewer = associateRow(access, { target: "choice:Access level", options: ["Open", "Closed"] });
    expect([fewer.options, fewer.row.options, fewer.row.defaultValue]).toEqual(["differ", ["Open", "Closed"], "Limitée"]);
    const dated = associateRow(date, { target: "text:YYYY-MM-DD", format: "yyyy-MM-dd" });
    expect([dated.options, dated.row.target, dated.row.format, dated.row.state]).toEqual([
      null,
      "text:YYYY-MM-DD",
      "yyyy-MM-dd",
      "optional",
    ]);
  });

  it("keeps a date shown as free text when associated", () => {
    const [free] = toRows({ date: { target: "text:JJ/MM/AAAA", format: "" } });
    expect(associateRow(free, { target: "text:YYYY-MM-DD", format: "yyyy-MM-dd" }).row.format).toBe(FREE_TEXT);
  });
});

describe("free-text dates", () => {
  it("keep a free-text field a date row and store an empty format", () => {
    const [row] = toRows({ applicable: { target: "text:JJ/MM/AAAA", format: "" } });
    expect(row.format).toBe(FREE_TEXT);
    expect(formatKind(row)).toBe("date");
    expect(toFields([row])).toEqual({ fields: { applicable: { target: "text:JJ/MM/AAAA", format: "" } } });
    // Switching back to a date format, or to none, is an ordinary format.
    expect(toFields([{ ...row, format: "dd/MM/yyyy" }])).toEqual({
      fields: { applicable: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy" } },
    });
    expect(toFields([{ ...row, format: "" }])).toEqual({ fields: { applicable: { target: "text:JJ/MM/AAAA" } } });
  });

  it("have no date default: free text is not a date", () => {
    const [row] = toRows({ due: { target: "text:[DUE]", format: "", default: { date: "conversion" } } });
    expect(toFields([row])).toEqual({ fields: { due: { target: "text:[DUE]", format: "" } } });
  });
});

describe("keys from labels", () => {
  it("take the next free number when the key is taken", () => {
    expect(uniqueKey("date", ["title"])).toBe("date");
    expect(uniqueKey("date", ["date", "date-2"])).toBe("date-3");
  });

  it("list the keys of a file name pattern", () => {
    expect(patternKeys("{title}-V{version}")).toEqual(["title", "version"]);
    expect(patternKeys("report")).toEqual([]);
  });
});

describe("date format letters", () => {
  it("turn French letters into LDML and back", () => {
    const pairs = [
      ["JJ/MM/AAAA", "dd/MM/yyyy"],
      ["JJJJ J MMMM AAAA", "EEEE d MMMM yyyy"],
      ["J MMM AA", "d MMM yy"],
      ["AAAA-MM-JJ", "yyyy-MM-dd"],
      ["MM/AA", "MM/yy"],
    ];
    for (const [french, ldml] of pairs) {
      expect(toLdml(french)).toBe(ldml);
      expect(fromLdml(ldml)).toBe(french);
    }
  });

  it("copy other characters", () => {
    expect(toLdml("le J/MM, AAAA !")).toBe("le d/MM, yyyy !");
  });
});

describe("unsaved changes", () => {
  const saved = family("acme", "Rapport", { output_name: "{title}" }, ["fr", "en"]);
  saved.variants.fr.fields = {
    date: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy" },
    client: { label: "Client", target: "cc:Client" },
  };

  it("are none for the same profile", () => {
    expect(changes(saved, structuredClone(saved))).toEqual([]);
  });

  it("name the family data, each field and its parts, and the typography", () => {
    const edited = structuredClone(saved);
    edited.name = "Rapport technique";
    edited.organization = "Acme";
    edited.variants.en.options.clean_file_names = false;
    const fr = edited.variants.fr;
    fr.fields.date = { ...fr.fields.date, format: "d MMMM yyyy", default: { date: "file" } };
    delete fr.fields.client;
    fr.fields.ref = { target: "cc:Ref" };
    edited.variants.en.typography = { quotes: "german" };
    expect(changes(saved, edited)).toEqual([
      { kind: "name" },
      { kind: "organization" },
      { kind: "outputName" },
      { kind: "field", name: "date", lang: "fr", parts: ["format", "default"] },
      { kind: "fieldAdded", name: "ref", lang: "fr" },
      { kind: "fieldRemoved", name: "Client", lang: "fr" },
      { kind: "typography", lang: "en" },
    ]);
  });

  it.each(["math", "mermaid"] as const)("name the %s switch of a variant, which is on by default", (option) => {
    const edited = structuredClone(saved);
    expect(isOn(edited.variants.fr.options, option)).toBe(true);
    setOn(edited.variants.fr, option, false);
    expect(edited.variants.fr.options).toEqual({ [option]: false });
    expect(changes(saved, edited)).toEqual([{ kind: option, lang: "fr" }]);
    // Back on, the option goes: the profile is as saved.
    setOn(edited.variants.fr, option, true);
    expect(edited.variants.fr.options).toEqual({});
    expect(changes(saved, edited)).toEqual([]);
  });

  it("name the one proofing language of a variant, off when absent (TPL-14)", () => {
    const edited = structuredClone(saved);
    edited.variants.en.align_proofing = true;
    expect(changes(saved, edited)).toEqual([{ kind: "proofing", lang: "en" }]);
  });

  it("tpl_29 tell the languages whose marked template a save marks again", () => {
    const marked = structuredClone(saved);
    marked.variants.fr.template = "templates/fr.docx";
    marked.variants.fr.fields.client.target = "cc:formwork:client";
    marked.variants.en.template = "templates/en.docx";
    const edited = structuredClone(marked);
    expect(remarkedLanguages(marked, edited)).toEqual([]);
    edited.variants.fr.fields.client.label = "Customer";
    // English is not marked: its save changes no template.
    edited.variants.en.fields = { ref: { target: "text:REF" } };
    expect(remarkedLanguages(marked, edited)).toEqual(["fr"]);
    // A variant that keeps its original is marked, whatever its fields target.
    marked.variants.en.original = "originals/en.docx";
    edited.variants.en.original = "originals/en.docx";
    expect(remarkedLanguages(marked, edited)).toEqual(["fr", "en"]);
  });

  it("do not name the variant of a profile with one language", () => {
    const one = family("memo", "Memo");
    one.variants.fr.fields = { title: { target: "cc:Title" } };
    const edited = structuredClone(one);
    edited.variants.fr.fields.title.required = true;
    edited.default_lang = "fr";
    expect(changes(one, edited)).toEqual([{ kind: "field", name: "title", lang: null, parts: ["state"] }]);
  });
});

describe("import choices", () => {
  const entry = (id: string, status: BundleEntry["status"]): BundleEntry => ({
    id,
    name: id,
    languages: ["fr"],
    parts: "word",
    status,
  });
  const entries = [entry("rapport", "installed"), entry("note", "new"), entry("memo", "installed")];

  it("keep both by default for an installed profile, and nothing for a new one", () => {
    const choices = importChoices(entries, { memo: "replace" });
    expect(choices).toEqual({ rapport: "keep_both", memo: "replace" });
    expect(importCount(entries, choices)).toBe(3);
  });

  it("count the profiles that are not skipped", () => {
    const choices = importChoices(entries, { rapport: "skip" });
    expect(importCount(entries, choices)).toBe(2);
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

describe("render failure", () => {
  it("says a retry failed again only when the error is the same", () => {
    const first = renderFailure("No table of contents", "after-toc");
    expect(first.again).toBe(false);
    expect(renderFailure("No table of contents", "after-toc", first).again).toBe(true);
    expect(renderFailure("No table of contents", "other detail", first).again).toBe(false);
    expect(renderFailure("LibreOffice timed out", undefined, first).again).toBe(false);
  });
});

describe("splitting a field over its places (TPL-29)", () => {
  const place = (occurrence: number, used_by: string[]): ProfilePlace => ({
    target: occurrence === 1 ? "text:Prénom NOM et rôle" : `text:Prénom NOM et rôle#${occurrence}`,
    kind: "text",
    part: "cover",
    text: "Prénom NOM et rôle",
    occurrence,
    label: "",
    proposed: false,
    used_by,
  });
  const signature = () => toRows({ signature: { label: "Signature", target: "text:Prénom NOM et rôle", required: true } })[0];

  it("is offered for a text target that reaches several places, in document order", () => {
    const row = signature();
    expect(splitPlaces(row, [place(2, ["signature"]), place(1, ["signature"])]).map((p) => p.occurrence)).toEqual([1, 2]);
  });

  it("is offered for a mark on several controls, which the split addresses by `#n`", () => {
    const control = (occurrence: number): ProfilePlace => ({
      ...place(occurrence, ["signature"]),
      target: `cc:formwork:signature#${occurrence}`,
      kind: "control",
    });
    const row = { ...signature(), target: "cc:formwork:signature" };
    const parts = splitPlaces(row, [control(2), control(1)]);
    expect(parts.map((p) => p.occurrence)).toEqual([1, 2]);
    expect(splitRow(row, parts, [], "Signature").map((r) => [r.key, r.target])).toEqual([
      ["signature", "cc:formwork:signature#1"],
      ["signature-2", "cc:formwork:signature#2"],
    ]);
    expect(splitPlaces(row, [control(1)])).toEqual([]);
    expect(splitPlaces({ ...row, target: "cc:Client" }, [control(1), control(2)])).toEqual([]);
  });

  it("is not offered for one place, an occurrence already given, a control of another tool or a check box group", () => {
    const row = signature();
    expect(splitPlaces(row, [place(1, ["signature"]), place(2, ["other"])])).toEqual([]);
    const both = [place(1, ["signature"]), place(2, ["signature"])];
    expect(splitPlaces({ ...row, target: "text:Prénom NOM et rôle#1" }, both)).toEqual([]);
    expect(splitPlaces({ ...row, target: "cc:formwork:signature#1" }, both)).toEqual([]);
    expect(splitPlaces({ ...row, target: "choice:Accessibilité" }, both)).toEqual([]);
  });

  it("keeps the field on the first place and gives each other place a new field of its own", () => {
    const row = { ...signature(), format: "dd/MM/yyyy" };
    const parts = [place(1, ["signature"]), place(2, ["signature"]), place(3, ["signature"])];
    const rows = splitRow(row, parts, ["title", "signature-2"], "Signature");
    expect(rows.map((r) => [r.key, r.label, r.target, r.origKey])).toEqual([
      ["signature", "Signature", "text:Prénom NOM et rôle#1", "signature"],
      ["signature-3", "Signature 3", "text:Prénom NOM et rôle#2", null],
      ["signature-4", "Signature 4", "text:Prénom NOM et rôle#3", null],
    ]);
    expect(rows.map((r) => [r.state, r.format])).toEqual(Array(3).fill(["required", "dd/MM/yyyy"]));
    expect(new Set(rows.map((r) => r.uid)).size).toBe(3);
  });
});

describe("linking a property field (TPL-40)", () => {
  const rows = (fields: Record<string, ProfileField>) => toRows(fields);
  const FIELDS: Record<string, ProfileField> = {
    title: { target: "cc:formwork:title" },
    "title-2": { source: "title", target: "prop:Title" },
    company: { target: "prop:Company" },
    mood: { target: "prop:Mood" },
    keywords: { target: "prop:Keywords", disabled: true },
  };
  const all = rows(FIELDS);

  const state = (property: string, blocked: LinkBlock | null = null): PropertyLink => ({
    property,
    linked: false,
    blocked,
  });
  const reasonOf = (name: string, blocked: LinkBlock, rows = all) =>
    linkSwitch(name, state(name, blocked), ["Title"], rows).reason;

  it("lists the properties every conversion writes, those a field writes and those linked", () => {
    expect(listedProperties(all, [])).toEqual(["Title", "Subject", "Author", "Keywords", "Company"]);
    // A profile made before 4.10 has no property field: the author is listed all the same.
    expect(listedProperties(rows({ owner: { target: "cc:formwork:owner" } }), ["creator", "Mood"])).toEqual([
      "Title",
      "Subject",
      "Author",
      "Mood",
    ]);
  });

  it("shows a property on only when it is linked and the engine can make the link", () => {
    expect(linkSwitch("Title", state("Title"), ["title"], all)).toEqual({ checked: true, disabled: false, reason: null });
    expect(linkSwitch("Title", state("Title"), [], all)).toEqual({ checked: false, disabled: false, reason: null });
    // Saved as linked, but the link cannot be made: off and disabled, never on.
    const blocked = linkSwitch("Company", state("Company", { reason: "no_control", key: "company" }), ["Company"], all);
    expect(blocked).toMatchObject({ checked: false, disabled: true });
    // A control the rows alone cannot judge (a date picker): the engine's answer decides.
    const control = linkSwitch("Title", state("Title", { reason: "control", control: "Date" }), ["Title"], all);
    expect(control).toMatchObject({ checked: false, disabled: true });
    // Until the engine answers, the switch stays off.
    expect(linkSwitch("Title", undefined, ["Title"], all)).toEqual({ checked: false, disabled: true, reason: null });
  });

  it("says in plain words why each TPL-40 case cannot be linked, and what to do", () => {
    expect(reasonOf("Mood", { reason: "custom" })).toEqual({ key: "fields.linkCustom", params: { name: "Mood" }, add: false });
    expect(reasonOf("Author", { reason: "no_field" })).toEqual({
      key: "fields.linkNoField",
      params: { name: "Author" },
      add: true,
    });
    expect(reasonOf("Keywords", { reason: "no_field" })).toEqual({
      key: "fields.linkDisabled",
      params: { name: "Keywords" },
      add: false,
    });
    expect(reasonOf("Company", { reason: "no_control", key: "company" })).toEqual({
      key: "fields.linkNoControl",
      params: { name: "Company", key: "company" },
      add: false,
    });
    expect(reasonOf("Title", { reason: "control", control: "Date" })).toEqual({
      key: "fields.linkControl",
      params: { name: "Title", control: "Date" },
      add: false,
    });
  });

  it("adds the field of a property as a new profile gets it", () => {
    const fields = (key: string, taken: string[]) => {
      const row = propertyRow(key, taken, (usual) => `Label of ${usual}`);
      return [row.key, toField(row)];
    };
    // Under another key the field shows the property's name, and reads its key.
    expect(fields("Title", ["title"])).toEqual([
      "title-2",
      { source: "title", label: "Label of title", target: "prop:Title" },
    ]);
    expect(fields("Subject", [])).toEqual([
      "subject",
      { source: "subtitle", label: "Label of subject", target: "prop:Subject" },
    ]);
    expect(fields("Author", [])).toEqual(["author", { target: "prop:Author" }]);
  });

  it("keeps only the links of enabled standard property fields", () => {
    expect(keptLinks(["title", "Company", "Keywords", "Mood"], all)).toEqual([
      "title",
      "Company",
    ]);
    expect(keptLinks(["creator"], rows({ author: { target: "prop:Author" } }))).toEqual(["creator"]);
  });

  it("lists a changed link as an unsaved change", () => {
    const saved = {
      variants: { fr: { fields: {}, options: {} } },
    } as unknown as ProfileFamily;
    const edited = structuredClone(saved);
    edited.variants.fr.linked_properties = ["Title"];
    expect(changes(saved, edited)).toEqual([{ kind: "links", lang: "fr" }]);
  });
});

describe("every field attribute in the editor", () => {
  const FIELDS: Record<string, ProfileField> = {
    title: { label: "Titre", target: "cc:formwork:title" },
    "title-2": { source: "title", target: "prop:Title" },
    issued: { source: "date", target: "text:XX juin 2026", format: "d MMMM yyyy" },
    scope: { label: "Périmètre", target: "text:Groupe XXX" },
  };
  const nameOf = (row: { key: string; label: string }) => row.label || row.key;

  it("reads another field's key, picked by name, once per key and never its own", () => {
    const rows = toRows(FIELDS);
    const [title, twin, issued, scope] = rows;
    expect(sourceChoices(scope, rows, nameOf)).toEqual([
      { key: "title", names: ["Titre", "title-2"] },
      { key: "date", names: ["issued"] },
    ]);
    // The key the field reads already is its own choice, not another field's.
    expect(sourceChoices(title, rows, nameOf)).toEqual([
      { key: "date", names: ["issued"] },
      { key: "scope", names: ["Périmètre"] },
    ]);
    // The twin reads the title: that choice is the one the picker shows chosen.
    expect(sourceChoices(twin, rows, nameOf)).toContainEqual({ key: "title", names: ["Titre"] });
    expect(sourceChoices(issued, rows, nameOf).map((choice) => choice.key)).toEqual(["title", "scope"]);
  });

  it("writes source when it is another key and removes it when it is the key", () => {
    const [, twin, , scope] = toRows(FIELDS);
    expect(toField({ ...scope, source: "title" }).source).toBe("title");
    expect(toField({ ...scope, source: " scope " })).not.toHaveProperty("source");
    expect(toField({ ...scope, source: null })).not.toHaveProperty("source");
    expect(toField({ ...twin, source: null })).toEqual({ target: "prop:Title" });
  });

  it("tpl_40 gives a property field the same profile as the YAML route", () => {
    // A property field reading its own key, then pointed at the cover title from the picker.
    const rows = toRows({ title: FIELDS.title, "title-2": { target: "prop:Title" } });
    const [{ key }] = sourceChoices(rows[1], rows, nameOf);
    rows[1].source = key;
    expect(toFields(rows)).toEqual({ fields: { title: FIELDS.title, "title-2": FIELDS["title-2"] } });
    expect(toField(propertyRow("Title", ["title"], () => "Titre"))).toMatchObject({ source: "title" });
    const saved = { variants: { fr: { options: {}, fields: { "title-2": { target: "prop:Title" } } } } };
    const edited = { variants: { fr: { options: {}, fields: { "title-2": FIELDS["title-2"] } } } };
    expect(changes(saved as never, edited as never)).toEqual([
      { kind: "field", name: "title-2", lang: null, parts: ["source"] },
    ]);
    // A source equal to the key reads the same key: no change.
    const same = { variants: { fr: { options: {}, fields: { "title-2": { source: "title-2", target: "prop:Title" } } } } };
    expect(changes(saved as never, same as never)).toEqual([]);
  });

  it("refuses a key still to type and fields that read each other's key", () => {
    const rows = toRows(FIELDS);
    expect(toFields([{ ...rows[3], source: " " }])).toEqual({ key: "fields.errorEmptySource", params: { key: "scope" } });
    const loop = [
      { ...rows[0], source: "scope" },
      { ...rows[3], source: "title" },
    ];
    expect(sourceCycle(loop)).toEqual(["title", "scope", "title"]);
    expect(toFields(loop)).toEqual({ key: "fields.errorSourceCycle", params: { keys: "title → scope → title" } });
    // A chain that ends at a key no field renames is no loop.
    expect(sourceCycle([{ key: "a", source: "b" }, { key: "b", source: "c" }, { key: "c", source: "c" }])).toBeNull();
    expect(sourceCycle([{ key: "a", source: "b" }, { key: "b", source: "c" }, { key: "c", source: "b" }])).toEqual([
      "b",
      "c",
      "b",
    ]);
  });

  it("gives any field a date, a version or text, a field reading date or version keeping its kind", () => {
    const [, , issued, scope] = toRows(FIELDS);
    expect([choosesKind(scope), choosesKind(issued), choosesKind(newRow("version", {}))]).toEqual([true, false, false]);
    expect(valueKind(scope)).toBe("text");
    const date = { ...scope, ...kindChange(scope, "date") };
    expect(toField(date).format).toBe("dd/MM/yyyy");
    expect(valueKind(date)).toBe("date");
    const version = { ...date, ...kindChange(date, "version") };
    expect(toField(version).format).toBe("x.yz");
    // Back to text: no format, and a date default, which would show as ISO, goes.
    const dated = { ...date, defaultKind: "conversion" as const };
    const text = { ...dated, ...kindChange(dated, "text") };
    expect(toField(text)).toEqual({ label: "Périmètre", target: "text:Groupe XXX" });
    // The same kind keeps a custom format; a free-text format on a custom key is text, kept as loaded.
    expect(kindChange({ ...date, format: "MMMM yyyy" }, "date").format).toBe("MMMM yyyy");
    const [free] = toRows({ ref: { target: "text:REF", format: "" } });
    expect([free.format, valueKind(free)]).toEqual([FREE_TEXT, "text"]);
    expect(toField(free).format).toBe("");
  });

  it("checks a typed target as the profile reader does", () => {
    for (const target of ["cc:doc-title", "prop:Mood", "text:x.yz", "text:Name#2", "text:Name#+2", "choice:Accès"]) {
      expect(targetError(target), target).toBeNull();
    }
    const bad: [string, string][] = [
      ["", "place.errorKind"],
      ["title", "place.errorKind"],
      ["foo:bar", "place.errorKind"],
      ["cc:", "place.errorEmpty"],
      ["text:", "place.errorEmpty"],
      ["text:#1", "place.errorEmpty"],
      ["text:a#", "place.errorOccurrence"],
      ["text:a#0", "place.errorOccurrence"],
      ["text:a#x", "place.errorOccurrence"],
      ["text:a#-1", "place.errorOccurrence"],
    ];
    for (const [target, error] of bad) expect(targetError(target), target).toBe(error);
    // A `#` names an occurrence only in a text; a control's tag may hold one.
    expect(targetError("cc:formwork:signature#2")).toBeNull();
    const [scope] = toRows({ scope: FIELDS.scope });
    expect(toFields([{ ...scope, target: "text:Groupe#x" }])).toEqual({
      key: "fields.errorBadTarget",
      params: { key: "scope", target: "text:Groupe#x" },
    });
  });

  it("saves the fields in the order of the rows and names a new order as a change", () => {
    const rows = toRows(FIELDS);
    const result = toFields([rows[3], rows[0], rows[1], rows[2]]);
    expect("fields" in result && Object.keys(result.fields)).toEqual(["scope", "title", "title-2", "issued"]);
    const saved = { variants: { fr: { options: {}, fields: FIELDS } } };
    const moved = { variants: { fr: { options: {}, fields: "fields" in result ? result.fields : {} } } };
    expect(changes(saved as never, moved as never)).toEqual([{ kind: "order", lang: "fr" }]);
  });

  it("tpl_22 shows the aliases of each option, an option renamed in place keeping those of its old text", () => {
    const [row] = toRows({ access: { target: "choice:Accès", options: ["Libre", "Limitée"] } });
    const aliases = { Public: "Libre", Restricted: "Limitée", Limited: "Limitée", Old: "Gone" };
    expect(fieldAliases(aliases, row)).toEqual({ byOption: [["Public"], ["Restricted", "Limited"]], strays: ["Old"] });
    const renamed = { ...row, options: ["Libre", "Restreinte"] };
    expect(fieldAliases(aliases, renamed).byOption).toEqual([["Public"], ["Restricted", "Limited"]]);
    // Without the same count, an option is no rename: its aliases name no option.
    expect(fieldAliases(aliases, { ...row, options: ["Libre"] })).toEqual({
      byOption: [["Public"]],
      strays: ["Restricted", "Limited", "Old"],
    });
    expect(aliasError(aliases, row, " libre ")).toBe("fields.aliasIsOption");
    expect(aliasError(aliases, row, "public")).toBe("fields.aliasTaken");
    expect(aliasError(aliases, row, "Groupe")).toBeNull();
  });

  it("tpl_22 keeps the aliases of a field whose key is renamed", () => {
    const rows = toRows({ access: { target: "choice:Accès" }, scope: { target: "text:S" } });
    const aliases = { access: { Public: "Libre" }, scope: { Wide: "Large" } };
    expect(rekeyedAliases(aliases, rows)).toEqual(aliases);
    rows[0].key = "level";
    expect(rekeyedAliases(aliases, rows)).toEqual({ level: { Public: "Libre" }, scope: { Wide: "Large" } });
    // Two keys swapped keep their own aliases.
    rows[1].key = "access";
    expect(rekeyedAliases(aliases, rows)).toEqual({ level: { Public: "Libre" }, access: { Wide: "Large" } });
  });

  it("tpl_22 names an alias edit as a change of its field", () => {
    const fields = { access: { target: "choice:Accès", options: ["Libre"] } };
    const saved = { variants: { fr: { options: {}, fields, option_aliases: { access: { Public: "Libre" } } } } };
    const edited = { variants: { fr: { options: {}, fields, option_aliases: { access: { Public: "Libre", Free: "Libre" } } } } };
    expect(changes(saved as never, edited as never)).toEqual([
      { kind: "field", name: "access", lang: null, parts: ["aliases"] },
    ]);
  });
});
