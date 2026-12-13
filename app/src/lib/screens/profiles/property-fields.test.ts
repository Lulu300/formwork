import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import FieldsSection from "$lib/components/FieldsSection.svelte";
import type { FormField, ProfileField, ProfilePlace } from "$lib/api";
import { toRows } from "$lib/profiles";
import FieldEditor from "./FieldEditor.svelte";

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

/** The open editor of the row `key` of `fields`, in a template with `places`. */
function editor(fields: Record<string, ProfileField>, key: string, places: ProfilePlace[] = []): string {
  const row = toRows(fields).find((candidate) => candidate.key === key)!;
  const props = {
    row,
    places,
    taken: [],
    labels: {},
    lang: "en",
    word: true,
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
