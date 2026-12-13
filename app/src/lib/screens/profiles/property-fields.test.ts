import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import FieldsSection from "$lib/components/FieldsSection.svelte";
import type { FormField, ProfileField } from "$lib/api";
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

/** The open editor of the row `key` of `fields`, among all of them. */
function editor(
  fields: Record<string, ProfileField>,
  key: string,
  linked = false,
): string {
  const rows = toRows(fields);
  const row = rows.find((candidate) => candidate.key === key)!;
  const props = {
    row,
    rows,
    linked,
    onlink: () => {},
    places: [],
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

describe("linking a property in the profile editor (TPL-40)", () => {
  const fields: Record<string, ProfileField> = {
    title: { target: "cc:formwork:title" },
    "title-2": { source: "title", target: "prop:Title" },
    company: { target: "prop:Company" },
    mood: { target: "prop:Mood" },
  };

  it("offers the switch with its explanation for a property that can be linked", () => {
    const body = editor(fields, "title-2");
    expect(body).toContain('role="switch"');
    expect(body).toContain("Word updates the document property");
    expect(body).toContain("shows the Markdown key title");
  });

  it("says why instead of a switch for a property that cannot be linked", () => {
    expect(editor(fields, "mood")).not.toContain('role="switch"');
    expect(editor(fields, "mood")).toContain("custom property");
    expect(editor(fields, "company")).not.toContain('role="switch"');
    expect(editor(fields, "company")).toContain(
      "No enabled field with a Word input box",
    );
  });

  it("disables a property field instead of deleting it", () => {
    expect(editor(fields, "company")).toContain("cannot be deleted, only disabled");
    expect(editor(fields, "company")).not.toContain("Delete the field");
    expect(editor(fields, "title")).toContain("Delete the field");
  });
});
