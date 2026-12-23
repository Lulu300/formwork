import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import FieldsSection from "#lib/components/FieldsSection.svelte";
import type { FormField } from "#lib/api/documents.ts";
import type { ProfileField } from "#lib/api/profile.ts";
import type { ProfilePlace } from "#lib/api/templates.ts";
import { toRows } from "#lib/profiles/rows.ts";
import FieldEditor from "./FieldEditor.svelte";
import PlacePicker from "./PlacePicker.svelte";

vi.stubGlobal("document", { documentElement: { lang: "en" } });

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

/** The conversion form for a title and the property fields `properties`. */
function section(properties: FormField[], missing: string[] = []): string {
  const labels = Object.fromEntries(
    [form("title"), ...properties].map((field) => [field.key, field.key]),
  );
  const values = {};
  return render(FieldsSection, {
    props: {
      input: "/x/a.md",
      fields: [form("title")],
      properties,
      labels,
      values,
      missing,
      writeBack: true,
    },
  }).body;
}

/**
 * The open editor of the row `key` of `fields`, in a template with `places`; `aliases`
 * are the option aliases of the field.
 */
function editor(
  fields: Record<string, ProfileField>,
  key: string,
  places: ProfilePlace[] = [],
  aliases?: Record<string, string>,
): string {
  const rows = toRows(fields);
  const row = rows.find((candidate) => candidate.key === key)!;
  const props = {
    row,
    rows,
    places,
    taken: [],
    labels: Object.fromEntries(rows.map((other) => [other.key, other.label || other.key])),
    lang: "en",
    word: true,
    aliases,
    onalias: () => {},
    onunalias: () => {},
    onremove: () => {},
  };
  return render(FieldEditor, { props }).body;
}

describe("document properties in the conversion form", () => {
  it("shows the group closed, with how many of its fields are filled", () => {
    const body = section([
      form("company", { default: "ACME" }),
      form("manager"),
    ]);
    expect(body).toContain("Document properties");
    expect(body).toContain("1 of 2 filled");
    expect(body).toContain('aria-expanded="false"');
    expect(body).not.toContain('id="field-company"');
  });

  it("opens the group while a required property field is empty", () => {
    const body = section([form("company", { required: true })], ["company"]);
    expect(body).toContain('id="field-company"');
  });

  it("shows no group without property fields", () => {
    expect(section([])).not.toContain("Document properties");
  });
});

describe("a property field in the profile editor", () => {
  const fields: Record<string, ProfileField> = {
    title: { target: "cc:formwork:title" },
    company: { target: "prop:Company" },
  };

  it("leaves the link to the list of document properties (TPL-40)", () => {
    expect(editor(fields, "company")).not.toContain("in sync");
  });

  it("disables a property field instead of deleting it", () => {
    expect(editor(fields, "company")).toContain("cannot be deleted, only disabled");
    expect(editor(fields, "company")).not.toContain("Delete the field");
    expect(editor(fields, "title")).toContain("Delete the field");
  });
});

describe("values of a field in the profile editor", () => {
  it("lists the options of a text field and offers several values", () => {
    const body = editor({ scope: { target: "text:SCOPE", options: ["Alpha", "Beta"] } }, "scope");
    expect(body).toContain('value="Alpha"');
    expect(body).toContain('value="Beta"');
    expect(body).toContain("Several values");
    expect(body).not.toContain("In the document");
  });

  it("asks how several values are written once they are on", () => {
    const body = editor({ scope: { target: "text:SCOPE", multiple: true, join: "comma" } }, "scope");
    expect(body).toContain("One per line");
    expect(body).toContain("On one line, separated by commas");
  });

  /** A content control of the template, a Word drop-down list. */
  const dropDown = (target: string): ProfilePlace => ({
    target,
    kind: "control",
    part: "cover",
    text: "France",
    occurrence: 1,
    label: "",
    proposed: true,
    drop_down: true,
    used_by: [],
  });

  it("tpl_41 turns off several values for a Word drop-down list, and says why", () => {
    const fields = { pays: { target: "cc:Pays", options: ["France", "Italie"] } };
    const body = editor(fields, "pays", [dropDown("cc:Pays")]);
    expect(body).toContain("holds one value");
    expect(body).toMatch(/<button[^>]*role="switch"[^>]*disabled/);
  });

  it("tpl_41 offers several values for a marked field with options, and warns about commas", () => {
    const scope = { target: "cc:formwork:scope", options: ["Europe", "Asie"] };
    const body = editor({ scope }, "scope", [dropDown("cc:formwork:scope")]);
    expect(body).toContain("The form lets you pick or write more than one.");
    expect(body).not.toMatch(/<button[^>]*role="switch"[^>]*disabled/);
    const comma = editor({ scope: { ...scope, multiple: true, join: "comma" } }, "scope");
    expect(comma).toContain("comes back as two values");
    expect(editor({ scope: { ...scope, multiple: true } }, "scope")).not.toContain("comes back as two values");
  });
});

describe("every field attribute in the profile editor", () => {
  const fields: Record<string, ProfileField> = {
    title: { label: "Title", target: "cc:formwork:title" },
    "title-2": { source: "title", target: "prop:Title" },
    scope: { target: "text:SCOPE" },
    access: { target: "choice:Access", options: ["Public", "Restricted"] },
  };

  it("shows the key a field reads as a choice, another field's by its name", () => {
    expect(editor(fields, "title-2")).toContain("Same value as Title");
    expect(editor(fields, "title-2")).toContain("This field shows the value of the Markdown key title");
    expect(editor(fields, "scope")).toContain("Its own key");
    // A free key shows its box; an empty one says what to do.
    const free = editor({ ...fields, scope: { target: "text:SCOPE", source: "perimeter" } }, "scope");
    expect(free).toContain("Another key…");
    expect(free).toContain('value="perimeter"');
    const loop = editor({ ...fields, title: { target: "cc:T", source: "scope" }, scope: { source: "title", target: "text:S" } }, "scope");
    expect(loop).toContain("read each other’s key in a loop (title → scope → title)");
  });

  it("offers a kind of value for any key but date and version", () => {
    expect(editor(fields, "scope")).toContain("Kind of value");
    expect(editor({ scope: { target: "text:SCOPE", format: "x.yz" } }, "scope")).toContain(
      "Only the field that reads the key version",
    );
    expect(editor({ date: { target: "text:DATE" } }, "date")).not.toContain("Kind of value");
    expect(editor({ version: { target: "text:V" } }, "version")).not.toContain("Kind of value");
  });

  it("tpl_22 shows the other names of each value, and those of no value", () => {
    const body = editor(fields, "access", [], { Libre: "Public", Limitée: "Restricted", Vieux: "Gone" });
    expect(body).toContain("Other names of the values");
    expect(body).toMatch(/Public<\/span>[\s\S]*Libre[\s\S]*Restricted<\/span>[\s\S]*Limitée/);
    expect(body).toContain("Names of values no longer offered");
    expect(body).toContain('aria-label="Remove “Vieux”"');
    expect(editor(fields, "scope")).not.toContain("Other names of the values");
  });
});

describe("the place of a field", () => {
  /** The place picker of the field `target`, in a template with `places`. */
  const picker = (target: string, places: ProfilePlace[] = []) =>
    render(PlacePicker, { props: { places, target, self: "x", labels: {}, lang: "en", onchange: () => {} } }).body;
  const text: ProfilePlace = {
    target: "text:Name",
    kind: "text",
    part: "cover",
    text: "Name",
    occurrence: 1,
    label: "",
    proposed: false,
    used_by: [],
  };

  it("takes a typed name even when the template lists places of that kind", () => {
    expect(picker("text:Name", [text])).toContain("Or a name not in the list");
    expect(picker("text:Name#2", [text])).toContain('value="Name#2"');
    expect(picker("prop:Mood", [])).toContain('value="Mood"');
  });

  it("says why a typed target cannot be read", () => {
    expect(picker("text:Name#x", [text])).toContain("give the occurrence as a number from 1");
    expect(picker("text:Name#2", [text])).not.toContain('role="alert"');
  });
});
