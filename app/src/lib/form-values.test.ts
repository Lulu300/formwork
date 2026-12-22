import { describe, expect, it } from "vitest";

import type { FormField } from "./api/documents";
import type { ProfileFamily, ProfileField, Variant } from "./api/profile";
import { profileStamp } from "./convert";
import { field } from "./convert-fixtures";
import {
  copiesOf,
  filledCount,
  formValues,
  isDefaultShown,
  loadedValues,
  missingFields,
  prefill,
  reloadValues,
  splitProperties,
  switchValues,
  valueLines,
} from "./form-values";
import { toggleChoice } from "./ui/choices";

describe("required fields", () => {
  const fields = [
    field("title", { required: true }),
    field("access", { required: true, default: "Internal" }),
    field("client"),
  ];

  it("lists the required fields without a value or a default", () => {
    expect(missingFields(fields, {})).toEqual(["title"]);
    expect(missingFields(fields, { title: "  " })).toEqual(["title"]);
    expect(missingFields(fields, { title: "Spec" })).toEqual([]);
  });

  it("prefills from the document and keeps what the user typed", () => {
    const withValues = [field("title", { value: "From file" }), field("version", { value: "1.2" })];
    expect(prefill(withValues)).toEqual({ title: "From file", version: "1.2" });
    expect(prefill(withValues, { title: "Typed", version: "", client: "ACME" })).toEqual({
      title: "Typed",
      version: "1.2",
    });
  });

  it("prefills the title the leading heading gives, which fills a required title", () => {
    // `form` gives the title of a document whose front matter has none from its `# Heading` (HDG-05).
    const fromHeading = [field("title", { required: true, value: "Mon rapport" }), field("version")];
    const values = prefill(fromHeading);
    expect(values).toEqual({ title: "Mon rapport", version: "" });
    expect(missingFields(fromHeading, values)).toEqual([]);
    // Left as shown, it is not sent and stays in the heading; a typed title is sent.
    expect(formValues(fromHeading, values)).toEqual({});
    expect(prefill(fromHeading, { title: "Typed" }).title).toBe("Typed");
    expect(formValues(fromHeading, { ...values, title: "Typed" })).toEqual({ title: "Typed" });
  });

  it("shows the profile default as the value, and does not write it back unless edited", () => {
    const owner = [field("owner", { default: "Acme" }), field("client", { value: "Beta", default: "Acme" })];
    const values = prefill(owner);
    expect(values).toEqual({ owner: "Acme", client: "Beta" });
    expect(isDefaultShown(owner[0], values.owner)).toBe(true);
    expect(isDefaultShown(owner[1], values.client)).toBe(false);
    expect(formValues(owner, values)).toEqual({});
    expect(isDefaultShown(owner[0], "Other")).toBe(false);
    expect(formValues(owner, { ...values, owner: "Other" })).toEqual({ owner: "Other" });
    // Emptied, the field falls back to the default in the engine: nothing to send.
    expect(formValues(owner, { ...values, owner: "" })).toEqual({});
    // A required field with a default is never missing.
    expect(missingFields([field("owner", { required: true, default: "Acme" })], { owner: "" })).toEqual([]);
  });

  it("shows the day of a date default as an ISO day and sends a picked one", () => {
    const deadline = [field("deadline", { format: "d MMMM yyyy", default: "2026-12-13" })];
    const values = prefill(deadline);
    expect(values.deadline).toBe("2026-12-13");
    expect(formValues(deadline, values)).toEqual({});
    expect(formValues(deadline, { deadline: "20 décembre 2026" })).toEqual({ deadline: "20 décembre 2026" });
  });

  it("gives the new variant's default to an unedited default, and keeps an edited value", () => {
    const french = [field("owner", { default: "Direction" }), field("client", { default: "Acme" })];
    const english = [field("owner", { default: "Operations" }), field("client", { default: "Beta" })];
    const values = { ...prefill(french), client: "Typed" };
    expect(switchValues(english, values, french)).toEqual({ owner: "Operations", client: "Typed" });
    expect(loadedValues(null, english, values, french).owner).toBe("Operations");
  });

  it("keeps what the user edited over a default when the document reloads", () => {
    const before = [field("owner", { default: "Acme" })];
    const after = [field("owner", { value: "Beta", default: "Acme" })];
    expect(reloadValues(before, after, { owner: "Acme" })).toEqual({ owner: "Beta" });
    expect(reloadValues(before, after, { owner: "Typed" })).toEqual({ owner: "Typed" });
  });

  it("sends the values of a field with several values one per line", () => {
    const scope = [field("scope", { multiple: true, options: ["Europe", "Asie"], value: "Europe" })];
    expect(valueLines("Europe\n\nAsie\n")).toEqual(["Europe", "Asie"]);
    expect(formValues(scope, { scope: toggleChoice(scope[0].options, valueLines("Europe"), "Asie").join("\n") })).toEqual({
      scope: "Europe\nAsie",
    });
    // An option of another variant gives way; lines that are all options stay.
    expect(prefill(scope, { scope: "Europe\nAsie" }).scope).toBe("Europe\nAsie");
    expect(prefill(scope, { scope: "Europe\nMars" }).scope).toBe("Europe");
    // Without options, the lines are free text.
    const documents = [field("related", { multiple: true })];
    expect(prefill(documents, { related: "Spec A\nSpec B" }).related).toBe("Spec A\nSpec B");
    expect(formValues(documents, { related: "Spec A\nSpec B" })).toEqual({ related: "Spec A\nSpec B" });
  });

  it("sends the version the cover shows only when the user changes it", () => {
    // `form` gives the higher of `version` and the history (FMT-10).
    const shown = [field("version", { value: "1.01" })];
    expect(formValues(shown, prefill(shown))).toEqual({});
    expect(formValues(shown, { version: "1.02" })).toEqual({ version: "1.02" });
  });
});

describe("variant switch", () => {
  const french = [field("titre", { value: "Rapport" }), field("auteur")];
  const english = [field("title", { value: "Report" }), field("titre", { value: "Rapport" })];

  it("keeps what the user typed, also for fields the other variant lacks", () => {
    let values = switchValues(french, {});
    expect(values).toEqual({ titre: "Rapport", auteur: "" });
    values = { ...values, titre: "Typed", auteur: "Lulu" };

    values = switchValues(english, values);
    expect(values).toEqual({ titre: "Typed", auteur: "Lulu", title: "Report" });
    // The conversion sends the changed fields of the variant shown only.
    expect(formValues(english, values)).toEqual({ titre: "Typed" });

    values = switchValues(french, values);
    expect(formValues(french, values)).toEqual({ titre: "Typed", auteur: "Lulu" });
  });

  it("shows a choice in the options of the variant shown", () => {
    // `form` gives the document's `Limitée` as the English option at its place (TPL-22).
    const fr = [field("access", { value: "Limitée", options: ["Libre", "Limitée"] })];
    const en = [field("access", { value: "Restricted", options: ["Public", "Restricted"] })];
    const values = switchValues(en, switchValues(fr, {}));
    expect(values.access).toBe("Restricted");
    expect(formValues(en, values)).toEqual({});
    expect(switchValues(en, { access: "Public" }).access).toBe("Public");
  });

  it("reloads when the profile in use is saved meanwhile, not when the list is only read again", () => {
    const variant = (required: boolean) => ({ fields: { titre: { required } } }) as unknown as Variant;
    const corp = (change: Partial<ProfileFamily> = {}): ProfileFamily => ({
      id: "corp",
      name: "Corp",
      default_lang: "fr",
      modified: "2026-11-18T10:00:00Z",
      variants: { fr: variant(false), en: variant(false) },
      ...change,
    });
    const shown = profileStamp(corp(), "fr");
    expect(profileStamp(corp(), "fr")).toBe(shown);
    expect(profileStamp(corp({ modified: "2026-11-18T10:05:00Z" }), "fr")).not.toBe(shown);
    expect(profileStamp(corp({ variants: { fr: variant(true), en: variant(false) } }), "fr")).not.toBe(shown);
    expect(profileStamp(corp({ output_name: "{title}" }), "fr")).not.toBe(shown);
    expect(profileStamp(undefined, "fr")).toBe("");
  });

  it("counts the fields filled, a profile default included", () => {
    const fields = [field("title"), field("access", { default: "Internal" }), field("client")];
    expect(filledCount(fields, { title: "Spec", client: " " })).toBe(2);
  });
});

describe("the document properties group (4.10)", () => {
  const form = (key: string, extra: Partial<FormField> = {}): FormField => ({
    key,
    required: false,
    value: null,
    format: null,
    default: null,
    options: [],
    multiple: false,
    join: "line",
    word: true,
    ...extra,
  });
  const profileFields: Record<string, ProfileField> = {
    title: { target: "cc:formwork:title" },
    subtitle: { target: "cc:formwork:subtitle" },
    "title-2": { source: "title", target: "prop:Title" },
    company: { target: "prop:Company", default: "ACME" },
    subject: { source: "subtitle", target: "prop:Subject" },
    summary: { target: "cc:formwork:summary" },
  };
  const fields = Object.keys(profileFields).map((key) => form(key));

  it("puts the property fields in a group, apart from the main ones", () => {
    const { main, properties } = splitProperties(fields, profileFields);
    expect(main.map((field) => field.key)).toEqual([
      "title",
      "subtitle",
      "summary",
    ]);
    expect(properties.map((field) => field.key)).toEqual(["title-2", "company", "subject"]);
  });

  it("lists a property field that copies another field in the group, no longer hides it", () => {
    const { properties } = splitProperties(fields, profileFields);
    expect(properties.map((field) => field.key)).toEqual(["title-2", "company", "subject"]);
  });

  it("names the field each copy takes its value from", () => {
    expect(copiesOf(fields, profileFields)).toEqual({ "title-2": "title", subject: "subtitle" });
  });

  it("makes the second of two plain fields reading one key a copy of the first", () => {
    const twins = {
      date: { target: "cc:formwork:date" },
      issued: { source: "date", target: "cc:formwork:issued" },
    } as Record<string, ProfileField>;
    expect(copiesOf([form("issued"), form("date")], twins)).toEqual({ issued: "date" });
    const lone = { a: { source: "foo", target: "cc:a" }, b: { source: "foo", target: "cc:b" } } as Record<string, ProfileField>;
    expect(copiesOf([form("a"), form("b")], lone)).toEqual({ b: "a" });
  });

  it("types in a plain field rather than in a property one that reads the same key", () => {
    const both = {
      a: { source: "x", target: "prop:Subject" },
      b: { source: "x", target: "cc:b" },
    } as Record<string, ProfileField>;
    expect(copiesOf([form("a"), form("b")], both)).toEqual({ a: "b" });
  });

  it("sends nothing for a copy", () => {
    const copies = copiesOf(fields, profileFields);
    const typed = fields.filter((field) => !(field.key in copies));
    const values = { title: "New", "title-2": "New", company: "ACME", subject: "S" };
    expect(Object.keys(formValues(typed, values))).not.toContain("title-2");
    expect(formValues(typed, values).title).toBe("New");
  });

  it("a file changed on disk updates untouched property fields and keeps typed ones", () => {
    const before = [form("company", { value: "ACME" }), form("manager", { value: "Ann" }), form("title-2", { value: "T" })];
    const after = [form("company", { value: "Beta" }), form("manager", { value: "Bob" }), form("title-2", { value: "U" })];
    const values = { company: "ACME", manager: "Me", "title-2": "T" };
    expect(loadedValues(before, after, values)).toEqual({ company: "Beta", manager: "Me", "title-2": "U" });
  });

  it("shows everything in the main part without a variant", () => {
    expect(splitProperties(fields, undefined).main).toHaveLength(fields.length);
  });
});

describe("a file changed on disk", () => {
  it("takes the new document values except in the fields the user typed", () => {
    const before = [field("title", { value: "Old" }), field("version", { value: "1" }), field("author")];
    const after = [field("title", { value: "New" }), field("version", { value: "2" }), field("client", { value: "ACME" })];
    // The user typed a version; the title still shows the document's.
    const values = { title: "Old", version: "9", author: "Lulu" };
    expect(reloadValues(before, after, values)).toEqual({
      title: "New",
      version: "9",
      author: "Lulu",
      client: "ACME",
    });
  });
});

describe("the values after a form is loaded", () => {
  it("updates an untouched field from the changed file, as the work screen does", () => {
    const shown = [field("title", { value: "Old" }), field("version", { value: "1" })];
    const values = { ...switchValues(shown, {}), version: "9" };
    const changed = [field("title", { value: "New" }), field("version", { value: "2" })];
    expect(loadedValues(shown, changed, values)).toEqual({ title: "New", version: "9" });
    // A new profile or variant, not a changed file, keeps all the values.
    expect(loadedValues(null, changed, values)).toEqual({ title: "Old", version: "9" });
  });
});
